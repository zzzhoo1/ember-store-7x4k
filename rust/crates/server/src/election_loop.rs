//! Background election + heartbeat loop
//! Follower: checks election timeout; if expired, calls start_election
//! Candidate: contacts peers for votes
//! Leader: sends heartbeat AppendEntries every 100ms

use std::sync::Arc;
use tokio::time::{sleep, Duration};
use tracing::{info, warn};
use vaults3_cluster::{
    RaftNode,
    raft::{RaftRole, AppendEntries, RaftCommand, LogEntry},
    peer::PeerClient,
};

pub async fn run(raft: Arc<RaftNode>, peers: Vec<(String, String)>) {
    loop {
        let role = raft.role();
        match role {
            RaftRole::Leader    => leader_tick(&raft, &peers).await,
            RaftRole::Follower  => follower_tick(&raft, &peers).await,
            RaftRole::Candidate => candidate_tick(&raft, &peers).await,
        }
    }
}

async fn leader_tick(raft: &Arc<RaftNode>, peers: &[(String, String)]) {
    sleep(Duration::from_millis(100)).await;
    let (term, leader_id, commit_index, prev_log_index, prev_log_term) = {
        let s = raft.state.lock().unwrap();
        (s.current_term, s.id.clone(), s.commit_index, s.last_log_index(), s.last_log_term())
    };
    let req = AppendEntries {
        term, leader_id, prev_log_index, prev_log_term,
        entries: vec![], leader_commit: commit_index,
    };
    for (_, addr) in peers {
        let client = PeerClient::new(addr);
        let r = req.clone();
        tokio::spawn(async move {
            if let Err(e) = client.append_entries(&r).await {
                warn!("heartbeat failed: {e}");
            }
        });
    }
}

async fn follower_tick(raft: &Arc<RaftNode>, peers: &[(String, String)]) {
    sleep(Duration::from_millis(50)).await;
    if raft.election_timeout_elapsed() {
        candidate_tick(raft, peers).await;
    }
}

async fn candidate_tick(raft: &Arc<RaftNode>, peers: &[(String, String)]) {
    let (term, req) = raft.start_election();
    // Vote for self already counted
    let mut votes = 1usize;
    for (_, addr) in peers {
        let client = PeerClient::new(addr);
        let r = req.clone();
        if let Ok(resp) = client.request_vote(&r).await {
            if resp.vote_granted { votes += 1; }
            if resp.term > term {
                // Higher term found — revert to follower
                raft.state.lock().unwrap().become_follower(resp.term, None);
                sleep(Duration::from_millis(150)).await;
                return;
            }
        }
    }
    raft.tally_votes(term, votes);
    if raft.role() != RaftRole::Leader {
        // Election failed; back-off before retry
        let backoff = 150 + (rand_u64() % 150);
        sleep(Duration::from_millis(backoff)).await;
    }
}

fn rand_u64() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().subsec_nanos() as u64
}
