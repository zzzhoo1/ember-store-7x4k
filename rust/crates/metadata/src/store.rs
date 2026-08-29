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
        let db = Database::create(path.as_ref().join("metadata.redb"))?;
        // Init tables
        let write_txn = db.begin_write()?;
        { write_txn.open_table(BUCKETS)?; }
        { write_txn.open_table(OBJECTS)?; }
        write_txn.commit()?;
        Ok(Self { db })
    }

    pub fn put_bucket(&self, meta: &BucketMeta) -> Result<()> {
        let val = serde_json::to_string(meta)?;
        let wtxn = self.db.begin_write()?;
        {
            let mut table = wtxn.open_table(BUCKETS)?;
            table.insert(meta.name.as_str(), val.as_str())?;
        }
        wtxn.commit()?;
        Ok(())
    }

    pub fn get_bucket(&self, name: &str) -> Result<Option<BucketMeta>> {
        let rtxn = self.db.begin_read()?;
        let table = rtxn.open_table(BUCKETS)?;
        match table.get(name)? {
            Some(v) => Ok(Some(serde_json::from_str(v.value())?)),
            None    => Ok(None),
        }
    }

    pub fn list_buckets(&self) -> Result<Vec<BucketMeta>> {
        let rtxn = self.db.begin_read()?;
        let table = rtxn.open_table(BUCKETS)?;
        let mut out = Vec::new();
        for item in table.iter()? {
            let (_, v) = item?;
            out.push(serde_json::from_str(v.value())?);
        }
        Ok(out)
    }

    pub fn put_object(&self, meta: &ObjectMeta) -> Result<()> {
        let key = format!("{}/{}", meta.bucket, meta.key);
        let val = serde_json::to_string(meta)?;
        let wtxn = self.db.begin_write()?;
        {
            let mut table = wtxn.open_table(OBJECTS)?;
            table.insert(key.as_str(), val.as_str())?;
        }
        wtxn.commit()?;
        Ok(())
    }

    pub fn get_object(&self, bucket: &str, key: &str) -> Result<Option<ObjectMeta>> {
        let k = format!("{bucket}/{key}");
        let rtxn = self.db.begin_read()?;
        let table = rtxn.open_table(OBJECTS)?;
        match table.get(k.as_str())? {
            Some(v) => Ok(Some(serde_json::from_str(v.value())?)),
            None    => Ok(None),
        }
    }

    pub fn delete_object(&self, bucket: &str, key: &str) -> Result<()> {
        let k = format!("{bucket}/{key}");
        let wtxn = self.db.begin_write()?;
        {
            let mut table = wtxn.open_table(OBJECTS)?;
            table.remove(k.as_str())?;
        }
        wtxn.commit()?;
        Ok(())
    }
}
