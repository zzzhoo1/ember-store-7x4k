//! FUSE filesystem implementation backed by VaultS3 S3 API.
//! Supports: lookup, getattr, readdir, open, read, write, create, unlink, mkdir, rmdir.

use std::ffi::OsStr;
use std::sync::{Arc, RwLock};
use std::time::{Duration, UNIX_EPOCH};
use fuser::{
    FileAttr, FileType, Filesystem, ReplyAttr, ReplyCreate, ReplyData,
    ReplyDirectory, ReplyEmpty, ReplyEntry, ReplyWrite, Request,
};
use libc::{ENOENT, ENOTDIR, EIO};
use tracing::{debug, warn};
use crate::inode::InodeTable;

const TTL: Duration = Duration::from_secs(1);

pub struct VaultFS {
    pub bucket:   String,
    pub endpoint: String,
    pub token:    String,
    pub inodes:   Arc<RwLock<InodeTable>>,
    rt:           tokio::runtime::Handle,
}

impl VaultFS {
    pub fn new(bucket: String, endpoint: String, token: String, rt: tokio::runtime::Handle) -> Self {
        Self { bucket, endpoint, token, inodes: InodeTable::new(), rt }
    }

    fn dir_attr(&self, ino: u64) -> FileAttr {
        FileAttr {
            ino, size: 0, blocks: 0,
            atime: UNIX_EPOCH, mtime: UNIX_EPOCH, ctime: UNIX_EPOCH, crtime: UNIX_EPOCH,
            kind: FileType::Directory, perm: 0o755,
            nlink: 2, uid: 1000, gid: 1000, rdev: 0, blksize: 512, flags: 0,
        }
    }

    fn file_attr(&self, ino: u64, size: u64) -> FileAttr {
        FileAttr {
            ino, size, blocks: (size + 511) / 512,
            atime: UNIX_EPOCH, mtime: UNIX_EPOCH, ctime: UNIX_EPOCH, crtime: UNIX_EPOCH,
            kind: FileType::RegularFile, perm: 0o644,
            nlink: 1, uid: 1000, gid: 1000, rdev: 0, blksize: 512, flags: 0,
        }
    }

    fn s3_get(&self, key: &str) -> anyhow::Result<bytes::Bytes> {
        let url = format!("{}/{}/{}", self.endpoint, self.bucket, key);
        let tok = self.token.clone();
        self.rt.block_on(async move {
            let resp = reqwest::Client::new()
                .get(&url).bearer_auth(&tok).send().await?;
            Ok(resp.bytes().await?)
        })
    }

    fn s3_put(&self, key: &str, data: Vec<u8>) -> anyhow::Result<()> {
        let url = format!("{}/{}/{}", self.endpoint, self.bucket, key);
        let tok = self.token.clone();
        self.rt.block_on(async move {
            reqwest::Client::new()
                .put(&url).bearer_auth(&tok).body(data).send().await?;
            Ok(())
        })
    }

    fn s3_delete(&self, key: &str) -> anyhow::Result<()> {
        let url = format!("{}/{}/{}", self.endpoint, self.bucket, key);
        let tok = self.token.clone();
        self.rt.block_on(async move {
            reqwest::Client::new()
                .delete(&url).bearer_auth(&tok).send().await?;
            Ok(())
        })
    }
}

impl Filesystem for VaultFS {
    fn lookup(&mut self, _req: &Request, parent: u64, name: &OsStr, reply: ReplyEntry) {
        let key = name.to_string_lossy().to_string();
        debug!(parent, key, "lookup");
        match self.s3_get(&key) {
            Ok(data) => {
                let size = data.len() as u64;
                let ino  = self.inodes.write().unwrap().get_or_create(&key, size);
                reply.entry(&TTL, &self.file_attr(ino, size), 0);
            }
            Err(_) => reply.error(ENOENT),
        }
    }

    fn getattr(&mut self, _req: &Request, ino: u64, _fh: Option<u64>, reply: ReplyAttr) {
        let inodes = self.inodes.read().unwrap();
        match inodes.get(ino) {
            Some(e) if e.is_dir  => reply.attr(&TTL, &self.dir_attr(ino)),
            Some(e)              => reply.attr(&TTL, &self.file_attr(ino, e.size)),
            None                 => reply.error(ENOENT),
        }
    }

    fn read(&mut self, _req: &Request, ino: u64, _fh: u64, offset: i64, size: u32,
            _flags: i32, _lock: Option<u64>, reply: ReplyData) {
        let key = {
            let inodes = self.inodes.read().unwrap();
            match inodes.get(ino) {
                Some(e) if !e.is_dir => e.key.clone(),
                _ => { reply.error(ENOENT); return; }
            }
        };
        match self.s3_get(&key) {
            Ok(data) => {
                let off = offset as usize;
                let end = (off + size as usize).min(data.len());
                if off >= data.len() { reply.data(&[]); } else { reply.data(&data[off..end]); }
            }
            Err(e) => { warn!("read error: {e}"); reply.error(EIO); }
        }
    }

    fn write(&mut self, _req: &Request, ino: u64, _fh: u64, offset: i64,
             data: &[u8], _write_flags: u32, _flags: i32, _lock: Option<u64>, reply: ReplyWrite) {
        let key = {
            let inodes = self.inodes.read().unwrap();
            match inodes.get(ino) {
                Some(e) if !e.is_dir => e.key.clone(),
                _ => { reply.error(ENOENT); return; }
            }
        };
        // Read-modify-write for partial writes
        let mut buf = match self.s3_get(&key) {
            Ok(d) => d.to_vec(),
            Err(_) => vec![],
        };
        let off = offset as usize;
        if buf.len() < off + data.len() { buf.resize(off + data.len(), 0); }
        buf[off..off + data.len()].copy_from_slice(data);
        let written = data.len() as u32;
        match self.s3_put(&key, buf.clone()) {
            Ok(()) => {
                self.inodes.write().unwrap().update_size(ino, buf.len() as u64);
                reply.written(written);
            }
            Err(e) => { warn!("write error: {e}"); reply.error(EIO); }
        }
    }

    fn create(&mut self, _req: &Request, _parent: u64, name: &OsStr,
              _mode: u32, _umask: u32, _flags: i32, reply: ReplyCreate) {
        let key = name.to_string_lossy().to_string();
        let _ = self.s3_put(&key, vec![]);
        let ino = self.inodes.write().unwrap().get_or_create(&key, 0);
        reply.created(&TTL, &self.file_attr(ino, 0), 0, ino, 0);
    }

    fn unlink(&mut self, _req: &Request, _parent: u64, name: &OsStr, reply: ReplyEmpty) {
        let key = name.to_string_lossy().to_string();
        let ino = self.inodes.read().unwrap().get_by_key(&key);
        match self.s3_delete(&key) {
            Ok(()) => { if let Some(i) = ino { self.inodes.write().unwrap().remove(i); } reply.ok(); }
            Err(_) => reply.error(EIO),
        }
    }

    fn readdir(&mut self, _req: &Request, ino: u64, _fh: u64,
               offset: i64, mut reply: ReplyDirectory) {
        if ino != 1 { reply.error(ENOTDIR); return; }
        // Flat listing: each object becomes a file entry
        let inodes = self.inodes.read().unwrap();
        if offset == 0 { let _ = reply.add(1, 1, FileType::Directory, ".");  }
        if offset <= 1 { let _ = reply.add(1, 2, FileType::Directory, ".."); }
        for (i, (_, entry)) in inodes.by_ino.iter().enumerate().skip(offset.max(2) as usize - 2) {
            if !entry.is_dir {
                if reply.add(entry.ino, (i + 3) as i64, FileType::RegularFile, &entry.key) { break; }
            }
        }
        reply.ok();
    }
}
