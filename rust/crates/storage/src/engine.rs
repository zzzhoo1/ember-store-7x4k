use anyhow::Result;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

pub struct StorageEngine {
    data_dir: PathBuf,
}

impl StorageEngine {
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self { data_dir: data_dir.as_ref().to_path_buf() }
    }

    fn path(&self, bucket: &str, key: &str) -> PathBuf {
        self.data_dir.join(bucket).join(key)
    }

    pub async fn put(&self, bucket: &str, key: &str, data: bytes::Bytes) -> Result<()> {
        let p = self.path(bucket, key);
        tokio::fs::create_dir_all(p.parent().unwrap()).await?;
        let mut f = tokio::fs::File::create(&p).await?;
        f.write_all(&data).await?;
        Ok(())
    }

    pub async fn get(&self, bucket: &str, key: &str) -> Result<bytes::Bytes> {
        let data = tokio::fs::read(self.path(bucket, key)).await?;
        Ok(bytes::Bytes::from(data))
    }

    pub async fn delete(&self, bucket: &str, key: &str) -> Result<()> {
        let p = self.path(bucket, key);
        if p.exists() { tokio::fs::remove_file(p).await?; }
        Ok(())
    }

    pub async fn exists(&self, bucket: &str, key: &str) -> bool {
        self.path(bucket, key).exists()
    }

    /// Delete all keys under a given prefix (used for multipart cleanup)
    pub async fn delete_prefix(&self, bucket: &str, prefix: &str) -> Result<()> {
        let dir = self.data_dir.join(bucket).join(prefix.trim_end_matches('/'));
        if dir.exists() {
            tokio::fs::remove_dir_all(dir).await?;
        }
        Ok(())
    }
}
