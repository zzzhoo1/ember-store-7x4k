//! Inode table: maps (bucket, key) paths to FUSE inode numbers.
//! Inodes 1..N are directories (bucket root = 1).
//! Files get sequential inodes starting from FIRST_FILE_INO.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

const FIRST_FILE_INO: u64 = 1_000_000;

#[derive(Debug, Clone)]
pub struct InodeEntry {
    pub ino:    u64,
    pub key:    String,   // S3 key, empty for directories
    pub is_dir: bool,
    pub size:   u64,
}

#[derive(Default)]
pub struct InodeTable {
    next:         u64,
    by_ino:       HashMap<u64, InodeEntry>,
    by_key:       HashMap<String, u64>,
}

impl InodeTable {
    pub fn new() -> Arc<RwLock<Self>> {
        let mut t = Self { next: FIRST_FILE_INO, ..Default::default() };
        // ino=1 is always the bucket root directory
        t.by_ino.insert(1, InodeEntry { ino: 1, key: String::new(), is_dir: true, size: 0 });
        t.by_key.insert(String::new(), 1);
        Arc::new(RwLock::new(t))
    }

    pub fn get_or_create(&mut self, key: &str, size: u64) -> u64 {
        if let Some(&ino) = self.by_key.get(key) { return ino; }
        let ino = self.next;
        self.next += 1;
        let entry = InodeEntry { ino, key: key.to_string(), is_dir: false, size };
        self.by_ino.insert(ino, entry);
        self.by_key.insert(key.to_string(), ino);
        ino
    }

    pub fn get(&self, ino: u64) -> Option<&InodeEntry> { self.by_ino.get(&ino) }
    pub fn get_by_key(&self, key: &str) -> Option<u64> { self.by_key.get(key).copied() }
    pub fn update_size(&mut self, ino: u64, size: u64) {
        if let Some(e) = self.by_ino.get_mut(&ino) { e.size = size; }
    }
    pub fn remove(&mut self, ino: u64) {
        if let Some(e) = self.by_ino.remove(&ino) { self.by_key.remove(&e.key); }
    }
}
