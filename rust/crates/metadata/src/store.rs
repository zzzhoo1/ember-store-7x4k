use anyhow::Result;
use redb::{Database, TableDefinition};
use std::path::Path;
use crate::types::{BucketMeta, ObjectMeta, MultipartUpload, MultipartPart, LifecycleRule, VersionRecord};
use chrono::Utc;

const BUCKETS:    TableDefinition<&str, &str> = TableDefinition::new("buckets");
const OBJECTS:    TableDefinition<&str, &str> = TableDefinition::new("objects");
const VERSIONS:   TableDefinition<&str, &str> = TableDefinition::new("versions");
const MULTIPARTS: TableDefinition<&str, &str> = TableDefinition::new("multiparts");
const MP_PARTS:   TableDefinition<&str, &str> = TableDefinition::new("mp_parts");
const LIFECYCLE:  TableDefinition<&str, &str> = TableDefinition::new("lifecycle");

pub struct MetadataStore { db: Database }

impl MetadataStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        std::fs::create_dir_all(path.as_ref())?;
        let db = Database::create(path.as_ref().join("metadata.redb"))?;
        let w = db.begin_write()?;
        { w.open_table(BUCKETS)?; }
        { w.open_table(OBJECTS)?; }
        { w.open_table(VERSIONS)?; }
        { w.open_table(MULTIPARTS)?; }
        { w.open_table(MP_PARTS)?; }
        { w.open_table(LIFECYCLE)?; }
        w.commit()?;
        Ok(Self { db })
    }

    // ── Buckets ──────────────────────────────────────────────────────────────

    pub fn put_bucket(&self, meta: &BucketMeta) -> Result<()> {
        self.insert(BUCKETS, &meta.name, &serde_json::to_string(meta)?)
    }
    pub fn get_bucket(&self, name: &str) -> Result<Option<BucketMeta>> {
        self.fetch(BUCKETS, name)
    }
    pub fn delete_bucket(&self, name: &str) -> Result<()> {
        self.remove(BUCKETS, name)
    }
    pub fn list_buckets(&self) -> Result<Vec<BucketMeta>> {
        self.scan_all(BUCKETS)
    }

    // ── Objects ──────────────────────────────────────────────────────────────

    pub fn put_object(&self, meta: &ObjectMeta) -> Result<()> {
        let k = obj_key(&meta.bucket, &meta.key);
        self.insert(OBJECTS, &k, &serde_json::to_string(meta)?)?;
        // Also write version record if version_id is set
        if let Some(ref vid) = meta.version_id {
            let vr = VersionRecord {
                bucket:           meta.bucket.clone(),
                key:              meta.key.clone(),
                version_id:       vid.clone(),
                is_delete_marker: meta.is_delete_marker,
                size:             meta.size,
                etag:             meta.etag.clone(),
                last_modified:    meta.last_modified,
            };
            let vk = format!("{}/{}/{}", meta.bucket, meta.key, vid);
            self.insert(VERSIONS, &vk, &serde_json::to_string(&vr)?)?;
        }
        Ok(())
    }
    pub fn get_object(&self, bucket: &str, key: &str) -> Result<Option<ObjectMeta>> {
        self.fetch(OBJECTS, &obj_key(bucket, key))
    }
    pub fn delete_object(&self, bucket: &str, key: &str) -> Result<()> {
        self.remove(OBJECTS, &obj_key(bucket, key))
    }
    pub fn list_objects(&self, bucket: &str, prefix: &str, max_keys: usize) -> Result<Vec<ObjectMeta>> {
        let bp = format!("{bucket}/");
        let r  = self.db.begin_read()?;
        let t  = r.open_table(OBJECTS)?;
        let mut out = Vec::new();
        for item in t.iter()? {
            let (k, v) = item?;
            if !k.value().starts_with(&bp) { continue; }
            let obj_k = &k.value()[bp.len()..];
            if !prefix.is_empty() && !obj_k.starts_with(prefix) { continue; }
            out.push(serde_json::from_str(v.value())?);
            if out.len() >= max_keys { break; }
        }
        Ok(out)
    }

    // ── Versions ─────────────────────────────────────────────────────────────

    pub fn list_versions(&self, bucket: &str, key: &str) -> Result<Vec<VersionRecord>> {
        let prefix = format!("{bucket}/{key}/");
        let r = self.db.begin_read()?;
        let t = r.open_table(VERSIONS)?;
        let mut out = Vec::new();
        for item in t.iter()? {
            let (k, v) = item?;
            if k.value().starts_with(&prefix) {
                out.push(serde_json::from_str(v.value())?);
            }
        }
        out.sort_by(|a, b| b.last_modified.cmp(&a.last_modified));
        Ok(out)
    }

    // ── Multipart ────────────────────────────────────────────────────────────

    pub fn create_multipart_upload(&self, upload_id: &str, bucket: &str, key: &str, content_type: &str) -> Result<()> {
        let u = MultipartUpload {
            upload_id: upload_id.to_string(),
            bucket: bucket.to_string(),
            key: key.to_string(),
            content_type: content_type.to_string(),
            created_at: Utc::now(),
        };
        self.insert(MULTIPARTS, upload_id, &serde_json::to_string(&u)?)
    }
    pub fn get_multipart_upload(&self, upload_id: &str) -> Result<Option<MultipartUpload>> {
        self.fetch(MULTIPARTS, upload_id)
    }
    pub fn list_multipart_uploads(&self, bucket: &str) -> Result<Vec<MultipartUpload>> {
        let all: Vec<MultipartUpload> = self.scan_all(MULTIPARTS)?;
        Ok(all.into_iter().filter(|u| u.bucket == bucket).collect())
    }
    pub fn put_multipart_part(&self, upload_id: &str, part: MultipartPart) -> Result<()> {
        let k = format!("{upload_id}/{:05}", part.part_number);
        self.insert(MP_PARTS, &k, &serde_json::to_string(&part)?)
    }
    pub fn list_multipart_parts(&self, upload_id: &str) -> Result<Vec<MultipartPart>> {
        let prefix = format!("{upload_id}/");
        let r = self.db.begin_read()?;
        let t = r.open_table(MP_PARTS)?;
        let mut out = Vec::new();
        for item in t.iter()? {
            let (k, v) = item?;
            if k.value().starts_with(&prefix) {
                out.push(serde_json::from_str(v.value())?);
            }
        }
        Ok(out)
    }
    pub fn delete_multipart(&self, upload_id: &str) -> Result<()> {
        self.remove(MULTIPARTS, upload_id)?;
        // Remove all parts
        let prefix = format!("{upload_id}/");
        let r = self.db.begin_read()?;
        let t = r.open_table(MP_PARTS)?;
        let keys: Vec<String> = t.iter()?.filter_map(|item| {
            item.ok().and_then(|(k, _)| {
                if k.value().starts_with(&prefix) { Some(k.value().to_string()) } else { None }
            })
        }).collect();
        drop(t); drop(r);
        for k in keys { self.remove(MP_PARTS, &k)?; }
        Ok(())
    }

    // ── Lifecycle ────────────────────────────────────────────────────────────

    pub fn put_lifecycle(&self, bucket: &str, rules: &[LifecycleRule]) -> Result<()> {
        self.insert(LIFECYCLE, bucket, &serde_json::to_string(rules)?)
    }
    pub fn get_lifecycle(&self, bucket: &str) -> Result<Vec<LifecycleRule>> {
        Ok(self.fetch::<Vec<LifecycleRule>>(LIFECYCLE, bucket)?.unwrap_or_default())
    }
    pub fn delete_lifecycle(&self, bucket: &str) -> Result<()> {
        self.remove(LIFECYCLE, bucket)
    }

    // ── generic helpers ──────────────────────────────────────────────────────

    fn insert(&self, table: TableDefinition<&str, &str>, key: &str, val: &str) -> Result<()> {
        let w = self.db.begin_write()?;
        { let mut t = w.open_table(table)?; t.insert(key, val)?; }
        w.commit()?;
        Ok(())
    }
    fn fetch<T: serde::de::DeserializeOwned>(&self, table: TableDefinition<&str, &str>, key: &str) -> Result<Option<T>> {
        let r = self.db.begin_read()?;
        let t = r.open_table(table)?;
        match t.get(key)? {
            Some(v) => Ok(Some(serde_json::from_str(v.value())?)),
            None    => Ok(None),
        }
    }
    fn remove(&self, table: TableDefinition<&str, &str>, key: &str) -> Result<()> {
        let w = self.db.begin_write()?;
        { let mut t = w.open_table(table)?; t.remove(key)?; }
        w.commit()?;
        Ok(())
    }
    fn scan_all<T: serde::de::DeserializeOwned>(&self, table: TableDefinition<&str, &str>) -> Result<Vec<T>> {
        let r = self.db.begin_read()?;
        let t = r.open_table(table)?;
        let mut out = Vec::new();
        for item in t.iter()? {
            let (_, v) = item?;
            out.push(serde_json::from_str(v.value())?);
        }
        Ok(out)
    }
}

fn obj_key(bucket: &str, key: &str) -> String { format!("{bucket}/{key}") }
