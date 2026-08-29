use anyhow::Result;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

/// Filesystem-backed object storage engine
pub struct StorageEngine {
    data_dir: PathBuf,
}

impl StorageEngine {
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self { data_dir: data_dir.as_ref().to_path_buf() }
    }

    /// Returns the filesystem path for a given bucket/key
    fn object_path(&self, bucket: &str, key: &str) -> PathBuf {
        self.data_dir.join(bucket).join(key)
    }

    pub async fn put(&self, bucket: &str, key: &str, data: bytes::Bytes) -> Result<()> {
        let path = self.object_path(bucket, key);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut f = tokio::fs::File::create(&path).await?;
        f.write_all(&data).await?;
        Ok(())
    }

    pub async fn get(&self, bucket: &str, key: &str) -> Result<bytes::Bytes> {
        let path = self.object_path(bucket, key);
        let data = tokio::fs::read(&path).await?;
        Ok(bytes::Bytes::from(data))
    }

    pub async fn delete(&self, bucket: &str, key: &str) -> Result<()> {
        let path = self.object_path(bucket, key);
        tokio::fs::remove_file(&path).await?;
        Ok(())
    }

    pub async fn exists(&self, bucket: &str, key: &str) -> bool {
        self.object_path(bucket, key).exists()
    }
}
