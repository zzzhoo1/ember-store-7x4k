use anyhow::Result;
use fuser::MountOption;
use std::path::Path;
use crate::fs::VaultFS;

/// Mount `bucket` at `mountpoint` using the VaultS3 REST API.
/// Blocks until the filesystem is unmounted.
pub fn mount_bucket(
    bucket:     &str,
    mountpoint: &Path,
    endpoint:   &str,
    token:      &str,
) -> Result<()> {
    let rt = tokio::runtime::Handle::current();
    let fs = VaultFS::new(
        bucket.to_string(),
        endpoint.to_string(),
        token.to_string(),
        rt,
    );
    let opts = vec![
        MountOption::RW,
        MountOption::FSName(format!("vaults3:{bucket}")),
        MountOption::AutoUnmount,
        MountOption::AllowOther,
    ];
    fuser::mount2(fs, mountpoint, &opts)?;
    Ok(())
}
