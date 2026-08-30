use serde::{Deserialize, Serialize};

/// Metadata for one shard stored on a node
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shard {
    pub object_id:    String,   // original object ID
    pub shard_index:  usize,    // 0..data_shards+parity_shards
    pub total_shards: usize,
    pub data_shards:  usize,
    pub shard_size:   usize,    // bytes per shard (padded)
    pub original_len: usize,    // original object byte length
    pub node_id:      String,   // which node holds this shard
    pub data:         Vec<u8>,  // shard payload
}

/// A complete set of shards for one object
#[derive(Debug, Clone)]
pub struct ShardSet {
    pub object_id:    String,
    pub data_shards:  usize,
    pub parity_shards: usize,
    pub original_len: usize,
    pub shards:       Vec<Option<Shard>>,  // indexed by shard_index
}

impl ShardSet {
    pub fn new(
        object_id: String,
        data_shards: usize,
        parity_shards: usize,
        original_len: usize,
    ) -> Self {
        let total = data_shards + parity_shards;
        Self {
            object_id,
            data_shards,
            parity_shards,
            original_len,
            shards: vec![None; total],
        }
    }

    pub fn insert(&mut self, shard: Shard) {
        let idx = shard.shard_index;
        if idx < self.shards.len() { self.shards[idx] = Some(shard); }
    }

    pub fn present_count(&self) -> usize {
        self.shards.iter().filter(|s| s.is_some()).count()
    }

    pub fn is_recoverable(&self) -> bool {
        self.present_count() >= self.data_shards
    }

    /// Convert to Vec<Option<Vec<u8>>> for ReedSolomon::reconstruct
    pub fn to_raw(&self) -> Vec<Option<Vec<u8>>> {
        self.shards.iter()
            .map(|s| s.as_ref().map(|sh| sh.data.clone()))
            .collect()
    }
}
