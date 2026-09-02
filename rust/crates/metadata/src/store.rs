use anyhow::Result;
use redb::{Database, TableDefinition};
use std::path::Path;
use crate::types::{
    BucketMeta, ObjectMeta, MultipartUpload, MultipartPart,
    LifecycleRule, VersionRecord, IamUser, IamPolicy,
};
use chrono::Utc;

const BUCKETS:       TableDefinition<&str, &str> = TableDefinition::new("buckets");
const OBJECTS:       TableDefinition<&str, &str> = TableDefinition::new("objects");
const VERSIONS:      TableDefinition<&str, &str> = TableDefinition::new("versions");
const MULTIPARTS:    TableDefinition<&str, &str> = TableDefinition::new("multiparts");
const MP_PARTS:      TableDefinition<&str, &str> = TableDefinition::new("mp_parts");
const LIFECYCLE:     TableDefinition<&str, &str> = TableDefinition::new("lifecycle");
const BUCKET_POLICY: TableDefinition<&str, &str> = TableDefinition::new("bucket_policy");
const IAM_USERS:     TableDefinition<&str, &str> = TableDefinition::new("iam_users");
const IAM_POLICIES:  TableDefinition<&str, &str> = TableDefinition::new("iam_policies");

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
        { w.open_table(BUCKET_POLICY)?; }
        { w.open_table(IAM_USERS)?; }
        { w.open_table(IAM_POLICIES)?; }
        w.commit()?;
        Ok(Self { db })
    }

    // ── Buckets ──────────────────────────────────────────────────────────────
    pub fn put_bucket(&self, m: &BucketMeta) -> Result<()>       { self.insert(BUCKETS, &m.name, &serde_json::to_string(m)?) }
    pub fn get_bucket(&self, n: &str) -> Result<Option<BucketMeta>> { self.fetch(BUCKETS, n) }
    pub fn delete_bucket(&self, n: &str) -> Result<()>           { self.remove(BUCKETS, n) }
    pub fn list_buckets(&self) -> Result<Vec<BucketMeta>>        { self.scan_all(BUCKETS) }

    // ── Objects ──────────────────────────────────────────────────────────────
    pub fn put_object(&self, m: &ObjectMeta) -> Result<()> {
        self.insert(OBJECTS, &obj_key(&m.bucket, &m.key), &serde_json::to_string(m)?)?;
        if let Some(ref vid) = m.version_id {
            let vr = VersionRecord {
                bucket: m.bucket.clone(), key: m.key.clone(),
                version_id: vid.clone(), is_delete_marker: m.is_delete_marker,
                size: m.size, etag: m.etag.clone(), last_modified: m.last_modified,
            };
            self.insert(VERSIONS, &format!("{}/{}/{}", m.bucket, m.key, vid), &serde_json::to_string(&vr)?)?;
        }
        Ok(())
    }
    pub fn get_object(&self, b: &str, k: &str) -> Result<Option<ObjectMeta>> { self.fetch(OBJECTS, &obj_key(b, k)) }
    pub fn delete_object(&self, b: &str, k: &str) -> Result<()>              { self.remove(OBJECTS, &obj_key(b, k)) }
    pub fn list_objects(&self, bucket: &str, prefix: &str, max: usize) -> Result<Vec<ObjectMeta>> {
        let bp = format!("{bucket}/");
        let r = self.db.begin_read()?;
        let t = r.open_table(OBJECTS)?;
        let mut out = Vec::new();
        for item in t.iter()? {
            let (k, v) = item?;
            if !k.value().starts_with(&bp) { continue; }
            let ok = &k.value()[bp.len()..];
            if !prefix.is_empty() && !ok.starts_with(prefix) { continue; }
            out.push(serde_json::from_str(v.value())?);
            if out.len() >= max { break; }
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
            if k.value().starts_with(&prefix) { out.push(serde_json::from_str(v.value())?); }
        }
        out.sort_by(|a, b| b.last_modified.cmp(&a.last_modified));
        Ok(out)
    }

    // ── Multipart ────────────────────────────────────────────────────────────
    pub fn create_multipart_upload(&self, uid: &str, b: &str, k: &str, ct: &str) -> Result<()> {
        let u = MultipartUpload { upload_id: uid.to_string(), bucket: b.to_string(), key: k.to_string(), content_type: ct.to_string(), created_at: Utc::now() };
        self.insert(MULTIPARTS, uid, &serde_json::to_string(&u)?)
    }
    pub fn get_multipart_upload(&self, uid: &str) -> Result<Option<MultipartUpload>> { self.fetch(MULTIPARTS, uid) }
    pub fn list_multipart_uploads(&self, b: &str) -> Result<Vec<MultipartUpload>> {
        let all: Vec<MultipartUpload> = self.scan_all(MULTIPARTS)?;
        Ok(all.into_iter().filter(|u| u.bucket == b).collect())
    }
    pub fn put_multipart_part(&self, uid: &str, p: MultipartPart) -> Result<()> {
        self.insert(MP_PARTS, &format!("{uid}/{:05}", p.part_number), &serde_json::to_string(&p)?)
    }
    pub fn list_multipart_parts(&self, uid: &str) -> Result<Vec<MultipartPart>> {
        let prefix = format!("{uid}/");
        let r = self.db.begin_read()?;
        let t = r.open_table(MP_PARTS)?;
        let mut out = Vec::new();
        for item in t.iter()? {
            let (k, v) = item?;
            if k.value().starts_with(&prefix) { out.push(serde_json::from_str(v.value())?); }
        }
        Ok(out)
    }
    pub fn delete_multipart(&self, uid: &str) -> Result<()> {
        self.remove(MULTIPARTS, uid)?;
        let prefix = format!("{uid}/");
        let r = self.db.begin_read()?;
        let t = r.open_table(MP_PARTS)?;
        let keys: Vec<String> = t.iter()?.filter_map(|i| i.ok().and_then(|(k, _)|
            if k.value().starts_with(&prefix) { Some(k.value().to_string()) } else { None }
        )).collect();
        drop(t); drop(r);
        for k in keys { self.remove(MP_PARTS, &k)?; }
        Ok(())
    }

    // ── Lifecycle ────────────────────────────────────────────────────────────
    pub fn put_lifecycle(&self, b: &str, r: &[LifecycleRule]) -> Result<()> { self.insert(LIFECYCLE, b, &serde_json::to_string(r)?) }
    pub fn get_lifecycle(&self, b: &str) -> Result<Vec<LifecycleRule>> { Ok(self.fetch::<Vec<LifecycleRule>>(LIFECYCLE, b)?.unwrap_or_default()) }
    pub fn delete_lifecycle(&self, b: &str) -> Result<()> { self.remove(LIFECYCLE, b) }

    // ── Bucket Policy ────────────────────────────────────────────────────────
    pub fn put_bucket_policy(&self, b: &str, policy: &str) -> Result<()> { self.insert(BUCKET_POLICY, b, policy) }
    pub fn get_bucket_policy(&self, b: &str) -> Result<Option<String>> {
        let r = self.db.begin_read()?;
        let t = r.open_table(BUCKET_POLICY)?;
        Ok(t.get(b)?.map(|v| v.value().to_string()))
    }
    pub fn delete_bucket_policy(&self, b: &str) -> Result<()> { self.remove(BUCKET_POLICY, b) }

    // ── IAM Users ───────────────────────────────────────────────────────────
    pub fn put_iam_user(&self, u: &IamUser) -> Result<()>      { self.insert(IAM_USERS, &u.name, &serde_json::to_string(u)?) }
    pub fn get_iam_user(&self, n: &str) -> Result<Option<IamUser>> { self.fetch(IAM_USERS, n) }
    pub fn delete_iam_user(&self, n: &str) -> Result<()>       { self.remove(IAM_USERS, n) }
    pub fn list_iam_users(&self) -> Result<Vec<IamUser>>       { self.scan_all(IAM_USERS) }
    pub fn get_user_by_access_key(&self, ak: &str) -> Result<Option<IamUser>> {
        let users: Vec<IamUser> = self.scan_all(IAM_USERS)?;
        Ok(users.into_iter().find(|u| u.access_key == ak))
    }

    // ── IAM Policies ─────────────────────────────────────────────────────────
    pub fn put_iam_policy(&self, p: &IamPolicy) -> Result<()>    { self.insert(IAM_POLICIES, &p.name, &serde_json::to_string(p)?) }
    pub fn get_iam_policy(&self, n: &str) -> Result<Option<IamPolicy>> { self.fetch(IAM_POLICIES, n) }
    pub fn delete_iam_policy(&self, n: &str) -> Result<()>       { self.remove(IAM_POLICIES, n) }
    pub fn list_iam_policies(&self) -> Result<Vec<IamPolicy>>    { self.scan_all(IAM_POLICIES) }

    // ── generic helpers ──────────────────────────────────────────────────────
    fn insert(&self, table: TableDefinition<&str, &str>, key: &str, val: &str) -> Result<()> {
        let w = self.db.begin_write()?;
        { let mut t = w.open_table(table)?; t.insert(key, val)?; }
        w.commit()?; Ok(())
    }
    fn fetch<T: serde::de::DeserializeOwned>(&self, table: TableDefinition<&str, &str>, key: &str) -> Result<Option<T>> {
        let r = self.db.begin_read()?;
        let t = r.open_table(table)?;
        match t.get(key)? { Some(v) => Ok(Some(serde_json::from_str(v.value())?)), None => Ok(None) }
    }
    fn remove(&self, table: TableDefinition<&str, &str>, key: &str) -> Result<()> {
        let w = self.db.begin_write()?;
        { let mut t = w.open_table(table)?; t.remove(key)?; }
        w.commit()?; Ok(())
    }
    fn scan_all<T: serde::de::DeserializeOwned>(&self, table: TableDefinition<&str, &str>) -> Result<Vec<T>> {
        let r = self.db.begin_read()?;
        let t = r.open_table(table)?;
        let mut out = Vec::new();
        for item in t.iter()? { let (_, v) = item?; out.push(serde_json::from_str(v.value())?); }
        Ok(out)
    }
}

fn obj_key(b: &str, k: &str) -> String { format!("{b}/{k}") }
