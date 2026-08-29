//! xxhash64-based consistent-hash ring with virtual nodes
use xxhash_rust::xxh64::xxh64;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct HashRing {
    ring:         BTreeMap<u64, String>,
    virtual_nodes: u32,
}

impl HashRing {
    pub fn new(virtual_nodes: u32) -> Self {
        Self { ring: BTreeMap::new(), virtual_nodes }
    }

    pub fn add_node(&mut self, node: &str) {
        for i in 0..self.virtual_nodes {
            let key = format!("{node}:{i}");
            let hash = xxh64(key.as_bytes(), 0);
            self.ring.insert(hash, node.to_string());
        }
    }

    pub fn remove_node(&mut self, node: &str) {
        for i in 0..self.virtual_nodes {
            let key = format!("{node}:{i}");
            let hash = xxh64(key.as_bytes(), 0);
            self.ring.remove(&hash);
        }
    }

    pub fn get_node(&self, key: &str) -> Option<&str> {
        if self.ring.is_empty() { return None; }
        let hash = xxh64(key.as_bytes(), 0);
        self.ring
            .range(hash..)
            .next()
            .or_else(|| self.ring.iter().next())
            .map(|(_, v)| v.as_str())
    }
}
