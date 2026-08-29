//! Consistent-hash ring using xxhash64 + virtual nodes
//! Each physical node gets `vnodes` virtual slots on the ring.
//! Key routing: hash(key) → walk clockwise → first node >= hash.

use std::collections::BTreeMap;
use xxhash_rust::xxh64::xxh64;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Node {
    pub id:      String,   // e.g. "node-1"
    pub addr:    String,   // e.g. "http://10.0.0.1:9000"
}

#[derive(Debug, Clone)]
pub struct ConsistentHashRing {
    ring:   BTreeMap<u64, Node>,
    vnodes: usize,
}

impl ConsistentHashRing {
    pub fn new(vnodes: usize) -> Self {
        Self { ring: BTreeMap::new(), vnodes }
    }

    pub fn add_node(&mut self, node: Node) {
        for v in 0..self.vnodes {
            let vkey = format!("{}#{v}", node.id);
            let hash = xxh64(vkey.as_bytes(), 0);
            self.ring.insert(hash, node.clone());
        }
    }

    pub fn remove_node(&mut self, node_id: &str) {
        for v in 0..self.vnodes {
            let vkey = format!("{node_id}#{v}");
            let hash = xxh64(vkey.as_bytes(), 0);
            self.ring.remove(&hash);
        }
    }

    /// Return the responsible node for `key` (clockwise lookup)
    pub fn get_node(&self, key: &str) -> Option<&Node> {
        if self.ring.is_empty() { return None; }
        let hash = xxh64(key.as_bytes(), 0);
        // first node with hash >= key hash, wrap around if none
        self.ring.range(hash..)
            .next()
            .or_else(|| self.ring.iter().next())
            .map(|(_, n)| n)
    }

    /// Return `count` distinct nodes (for replication)
    pub fn get_nodes(&self, key: &str, count: usize) -> Vec<&Node> {
        if self.ring.is_empty() { return vec![]; }
        let hash = xxh64(key.as_bytes(), 0);
        let mut seen  = std::collections::HashSet::new();
        let mut result = Vec::new();

        let iter_after  = self.ring.range(hash..);
        let iter_wrap   = self.ring.iter();
        for (_, node) in iter_after.chain(iter_wrap) {
            if seen.insert(&node.id) {
                result.push(node);
                if result.len() == count { break; }
            }
        }
        result
    }

    pub fn len(&self) -> usize {
        // distinct physical nodes
        let ids: std::collections::HashSet<_> = self.ring.values().map(|n| &n.id).collect();
        ids.len()
    }

    pub fn is_empty(&self) -> bool { self.ring.is_empty() }

    pub fn nodes(&self) -> Vec<Node> {
        let mut seen = std::collections::HashSet::new();
        let mut out  = Vec::new();
        for n in self.ring.values() {
            if seen.insert(n.id.clone()) { out.push(n.clone()); }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ring() -> ConsistentHashRing {
        let mut r = ConsistentHashRing::new(150);
        for i in 1..=5 {
            r.add_node(Node { id: format!("node-{i}"), addr: format!("http://10.0.0.{i}:9000") });
        }
        r
    }

    #[test]
    fn test_routes_consistently() {
        let r = make_ring();
        let n1 = r.get_node("bucket/my-object").unwrap().id.clone();
        let n2 = r.get_node("bucket/my-object").unwrap().id.clone();
        assert_eq!(n1, n2);
    }

    #[test]
    fn test_replication_distinct_nodes() {
        let r = make_ring();
        let nodes = r.get_nodes("bucket/my-object", 3);
        assert_eq!(nodes.len(), 3);
        let ids: std::collections::HashSet<_> = nodes.iter().map(|n| &n.id).collect();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn test_remove_redistributes() {
        let mut r = make_ring();
        let before = r.get_node("some-key").unwrap().id.clone();
        r.remove_node(&before);
        let after = r.get_node("some-key").unwrap().id.clone();
        // After removal it still resolves (to a different or same node)
        assert_ne!(after, before);
    }
}
