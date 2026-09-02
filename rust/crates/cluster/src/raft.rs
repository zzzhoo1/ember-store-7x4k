//! Minimal Raft implementation
//! Leader election + log replication + heartbeats
//! Single-decree log entries carry S3 metadata mutations.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use uuid::Uuid;
use tracing::{debug, info, warn};

// ── Types ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RaftRole { Follower, Candidate, Leader }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub term:    u64,
    pub index:   u64,
    pub command: RaftCommand,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum RaftCommand {
    PutObject   { bucket: String, key: String, meta_json: String },
    DeleteObject { bucket: String, key: String },
    CreateBucket { name: String },
    DeleteBucket { name: String },
    NoOp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoteRequest {
    pub term:           u64,
    pub candidate_id:   String,
    pub last_log_index: u64,
    pub last_log_term:  u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoteResponse {
    pub term:         u64,
    pub vote_granted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppendEntries {
    pub term:          u64,
    pub leader_id:     String,
    pub prev_log_index: u64,
    pub prev_log_term:  u64,
    pub entries:       Vec<LogEntry>,
    pub leader_commit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppendResponse {
    pub term:    u64,
    pub success: bool,
}

// ── RaftState (shared, lock-protected) ─────────────────────────────────────────

#[derive(Debug)]
pub struct RaftState {
    pub id:           String,
    pub role:         RaftRole,
    pub current_term: u64,
    pub voted_for:    Option<String>,
    pub log:          Vec<LogEntry>,
    pub commit_index: u64,
    pub last_applied: u64,
    pub leader_id:    Option<String>,
    pub next_index:   HashMap<String, u64>,   // leader only
    pub match_index:  HashMap<String, u64>,   // leader only
    pub last_heartbeat: Instant,
    pub peers:        Vec<String>,            // peer node IDs
}

impl RaftState {
    pub fn new(id: String, peers: Vec<String>) -> Self {
        Self {
            id, role: RaftRole::Follower,
            current_term: 0, voted_for: None,
            log: vec![LogEntry { term: 0, index: 0, command: RaftCommand::NoOp }],
            commit_index: 0, last_applied: 0,
            leader_id: None,
            next_index: HashMap::new(),
            match_index: HashMap::new(),
            last_heartbeat: Instant::now(),
            peers,
        }
    }

    pub fn last_log_index(&self) -> u64 { self.log.last().map(|e| e.index).unwrap_or(0) }
    pub fn last_log_term(&self)  -> u64 { self.log.last().map(|e| e.term ).unwrap_or(0) }

    pub fn become_follower(&mut self, term: u64, leader: Option<String>) {
        self.role         = RaftRole::Follower;
        self.current_term = term;
        self.voted_for    = None;
        self.leader_id    = leader;
        self.last_heartbeat = Instant::now();
    }

    pub fn become_leader(&mut self) {
        self.role      = RaftRole::Leader;
        self.leader_id = Some(self.id.clone());
        let next = self.last_log_index() + 1;
        for peer in &self.peers.clone() {
            self.next_index.insert(peer.clone(), next);
            self.match_index.insert(peer.clone(), 0);
        }
        info!(id = self.id, term = self.current_term, "Became LEADER");
    }
}

// ── RaftNode ────────────────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct RaftNode {
    pub state: Arc<Mutex<RaftState>>,
    pub commit_tx: broadcast::Sender<LogEntry>,
}

impl RaftNode {
    pub fn new(id: String, peers: Vec<String>) -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            state:     Arc::new(Mutex::new(RaftState::new(id, peers))),
            commit_tx: tx,
        }
    }

    // ── RequestVote RPC ────────────────────────────────────────────────────────

    pub fn handle_vote_request(&self, req: &VoteRequest) -> VoteResponse {
        let mut s = self.state.lock().unwrap();

        if req.term < s.current_term {
            return VoteResponse { term: s.current_term, vote_granted: false };
        }
        if req.term > s.current_term {
            s.become_follower(req.term, None);
        }
        let up_to_date = req.last_log_term > s.last_log_term()
            || (req.last_log_term == s.last_log_term() && req.last_log_index >= s.last_log_index());
        let can_vote = s.voted_for.is_none() || s.voted_for.as_deref() == Some(&req.candidate_id);

        if can_vote && up_to_date {
            s.voted_for = Some(req.candidate_id.clone());
            debug!(id = s.id, "Granted vote to {}", req.candidate_id);
            VoteResponse { term: s.current_term, vote_granted: true }
        } else {
            VoteResponse { term: s.current_term, vote_granted: false }
        }
    }

    // ── AppendEntries RPC ─────────────────────────────────────────────────────

    pub fn handle_append_entries(&self, req: &AppendEntries) -> AppendResponse {
        let mut s = self.state.lock().unwrap();

        if req.term < s.current_term {
            return AppendResponse { term: s.current_term, success: false };
        }
        if req.term > s.current_term {
            s.become_follower(req.term, Some(req.leader_id.clone()));
        }
        s.last_heartbeat = Instant::now();
        s.leader_id = Some(req.leader_id.clone());

        // Consistency check
        if req.prev_log_index > 0 {
            match s.log.get(req.prev_log_index as usize) {
                Some(e) if e.term == req.prev_log_term => {}
                _ => return AppendResponse { term: s.current_term, success: false },
            }
        }

        // Append new entries
        for entry in &req.entries {
            let idx = entry.index as usize;
            if idx < s.log.len() {
                if s.log[idx].term != entry.term { s.log.truncate(idx); }
                else { continue; }
            }
            s.log.push(entry.clone());
        }

        // Advance commit index
        if req.leader_commit > s.commit_index {
            let new_commit = req.leader_commit.min(s.last_log_index());
            for i in (s.commit_index + 1)..=new_commit {
                if let Some(e) = s.log.get(i as usize) {
                    let _ = self.commit_tx.send(e.clone());
                }
            }
            s.commit_index = new_commit;
        }

        AppendResponse { term: s.current_term, success: true }
    }

    // ── Propose (leader only) ─────────────────────────────────────────────────────

    /// Append a command to the local log (leader only; actual replication async)
    pub fn propose(&self, cmd: RaftCommand) -> anyhow::Result<u64> {
        let mut s = self.state.lock().unwrap();
        if s.role != RaftRole::Leader {
            anyhow::bail!("not leader; redirect to {:?}", s.leader_id);
        }
        let index = s.last_log_index() + 1;
        let entry = LogEntry { term: s.current_term, index, command: cmd };
        s.log.push(entry);
        Ok(index)
    }

    // ── Election timer ────────────────────────────────────────────────────────────

    pub fn election_timeout_elapsed(&self) -> bool {
        let s = self.state.lock().unwrap();
        s.role != RaftRole::Leader
            && s.last_heartbeat.elapsed() > Duration::from_millis(300)
    }

    /// Start candidate election; returns (term, collected votes needed)
    pub fn start_election(&self) -> (u64, VoteRequest) {
        let mut s = self.state.lock().unwrap();
        s.current_term += 1;
        s.role          = RaftRole::Candidate;
        s.voted_for     = Some(s.id.clone());
        s.last_heartbeat = Instant::now();
        info!(id = s.id, term = s.current_term, "Starting election");
        let req = VoteRequest {
            term:           s.current_term,
            candidate_id:   s.id.clone(),
            last_log_index: s.last_log_index(),
            last_log_term:  s.last_log_term(),
        };
        (s.current_term, req)
    }

    pub fn tally_votes(&self, term: u64, votes: usize) {
        let mut s = self.state.lock().unwrap();
        let quorum = (s.peers.len() + 1) / 2 + 1; // majority
        if s.current_term == term && s.role == RaftRole::Candidate && votes >= quorum {
            s.become_leader();
        }
    }

    pub fn role(&self) -> RaftRole {
        self.state.lock().unwrap().role
    }

    pub fn leader_id(&self) -> Option<String> {
        self.state.lock().unwrap().leader_id.clone()
    }
}
