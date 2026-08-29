use anyhow::Result;
use redb::{Database, TableDefinition};
use std::path::Path;
use crate::types::{BucketMeta, ObjectMeta};

const BUCKETS: TableDefinition<&str, &str> = TableDefinition::new("buckets");
const OBJECTS: TableDefinition<&str, &str> = TableDefinition::new("objects");

pub struct MetadataStore {
    db: Database,
}

impl MetadataStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        std::fs::create_dir_all(path.as_ref())?;
        let db = Database::create(path.as_ref().join("metadata.redb"))?;
        let write_txn = db.begin_write()?;
        { write_txn.open_table(BUCKETS)?; }
        { write_txn.open_table(OBJECTS)?; }
        write_txn.commit()?;
        Ok(Self { db })
    }

    // ── Buckets ──────────────────────────────────────────────────────────────

    pub fn put_bucket(&self, meta: &BucketMeta) -> Result<()> {
        let val = serde_json::to_string(meta)?;
        let w = self.db.begin_write()?;
        { let mut t = w.open_table(BUCKETS)?; t.insert(meta.name.as_str(), val.as_str())?; }
        w.commit()?;
        Ok(())
    }

    pub fn get_bucket(&self, name: &str) -> Result<Option<BucketMeta>> {
        let r = self.db.begin_read()?;
        let t = r.open_table(BUCKETS)?;
        match t.get(name)? {
            Some(v) => Ok(Some(serde_json::from_str(v.value())?)),
            None    => Ok(None),
        }
    }

    pub fn delete_bucket(&self, name: &str) -> Result<()> {
        let w = self.db.begin_write()?;
        { let mut t = w.open_table(BUCKETS)?; t.remove(name)?; }
        w.commit()?;
        Ok(())
    }

    pub fn list_buckets(&self) -> Result<Vec<BucketMeta>> {
        let r = self.db.begin_read()?;
        let t = r.open_table(BUCKETS)?;
        let mut out = Vec::new();
        for item in t.iter()? {
            let (_, v) = item?;
            out.push(serde_json::from_str(v.value())?);
        }
        Ok(out)
    }

    // ── Objects ──────────────────────────────────────────────────────────────

    pub fn put_object(&self, meta: &ObjectMeta) -> Result<()> {
        let k = object_key(&meta.bucket, &meta.key);
        let val = serde_json::to_string(meta)?;
        let w = self.db.begin_write()?;
        { let mut t = w.open_table(OBJECTS)?; t.insert(k.as_str(), val.as_str())?; }
        w.commit()?;
        Ok(())
    }

    pub fn get_object(&self, bucket: &str, key: &str) -> Result<Option<ObjectMeta>> {
        let k = object_key(bucket, key);
        let r = self.db.begin_read()?;
        let t = r.open_table(OBJECTS)?;
        match t.get(k.as_str())? {
            Some(v) => Ok(Some(serde_json::from_str(v.value())?)),
            None    => Ok(None),
        }
    }

    pub fn delete_object(&self, bucket: &str, key: &str) -> Result<()> {
        let k = object_key(bucket, key);
        let w = self.db.begin_write()?;
        { let mut t = w.open_table(OBJECTS)?; t.remove(k.as_str())?; }
        w.commit()?;
        Ok(())
    }

    pub fn list_objects(&self, bucket: &str, prefix: &str, max_keys: usize) -> Result<Vec<ObjectMeta>> {
        let r = self.db.begin_read()?;
        let t = r.open_table(OBJECTS)?;
        let bucket_prefix = format!("{bucket}/");
        let mut out = Vec::new();
        for item in t.iter()? {
            let (k, v) = item?;
            let key_str = k.value();
            if !key_str.starts_with(&bucket_prefix) { continue; }
            let obj_key = &key_str[bucket_prefix.len()..];
            if !prefix.is_empty() && !obj_key.starts_with(prefix) { continue; }
            out.push(serde_json::from_str(v.value())?);
            if out.len() >= max_keys { break; }
        }
        Ok(out)
    }
}

fn object_key(bucket: &str, key: &str) -> String {
    format!("{bucket}/{key}")
}
