//! Reed-Solomon (data_shards, parity_shards) over GF(256).
//!
//! encode(data) → data_shards + parity_shards
//! reconstruct(shards_with_gaps) → restored all shards
//!
//! Any `data_shards` out of `data_shards + parity_shards` total shards
//! are sufficient to recover the original data (MDS property).

use anyhow::{anyhow, Result};
use crate::matrix::Matrix;

#[derive(Debug, Clone)]
pub struct ReedSolomon {
    pub data_shards:   usize,
    pub parity_shards: usize,
    enc_matrix:        Matrix,
}

impl ReedSolomon {
    pub fn new(data_shards: usize, parity_shards: usize) -> Self {
        assert!(data_shards > 0 && parity_shards > 0);
        assert!(data_shards + parity_shards <= 256);
        let enc_matrix = Matrix::cauchy_encoding(data_shards, parity_shards);
        Self { data_shards, parity_shards, enc_matrix }
    }

    pub fn total_shards(&self) -> usize { self.data_shards + self.parity_shards }

    /// Split `data` into equal-size chunks and compute parity shards.
    /// Pads the last chunk with 0x00 if needed.
    /// Returns `total_shards` byte vectors.
    pub fn encode(&self, data: &[u8]) -> Result<Vec<Vec<u8>>> {
        let shard_size = shard_size(data.len(), self.data_shards);
        let mut shards: Vec<Vec<u8>> = (0..self.data_shards).map(|i| {
            let start = i * shard_size;
            let end   = ((i + 1) * shard_size).min(data.len());
            let mut s = data[start..end].to_vec();
            s.resize(shard_size, 0);
            s
        }).collect();

        // Compute parity shards byte-by-byte (column-major)
        for _ in 0..self.parity_shards {
            shards.push(vec![0u8; shard_size]);
        }
        let parity_rows: Vec<Vec<u8>> = self.enc_matrix.data[self.data_shards..].to_vec();
        for b in 0..shard_size {
            let col: Vec<u8> = (0..self.data_shards).map(|i| shards[i][b]).collect();
            for (p, row) in parity_rows.iter().enumerate() {
                shards[self.data_shards + p][b] =
                    (0..self.data_shards).fold(0u8, |acc, c| acc ^ crate::gf256::mul(row[c], col[c]));
            }
        }
        Ok(shards)
    }

    /// Reconstruct all shards from a subset.
    /// `present` is `total_shards` entries; `None` = missing shard.
    pub fn reconstruct(&self, present: Vec<Option<Vec<u8>>>) -> Result<Vec<Vec<u8>>> {
        if present.len() != self.total_shards() {
            return Err(anyhow!("expected {} shards, got {}", self.total_shards(), present.len()));
        }
        let shard_size = present.iter().flatten().next()
            .map(|s| s.len())
            .ok_or_else(|| anyhow!("all shards missing"))?;

        let available: Vec<usize> = present.iter().enumerate()
            .filter(|(_, s)| s.is_some()).map(|(i, _)| i).collect();
        if available.len() < self.data_shards {
            return Err(anyhow!(
                "need {} shards, only {} available",
                self.data_shards, available.len()
            ));
        }

        // Pick exactly data_shards rows, prefer data rows first
        let decode_rows: Vec<usize> = {
            let mut preferred: Vec<usize> = available.iter().filter(|&&i| i < self.data_shards).cloned().collect();
            let mut parity_rows: Vec<usize> = available.iter().filter(|&&i| i >= self.data_shards).cloned().collect();
            preferred.append(&mut parity_rows);
            preferred.truncate(self.data_shards);
            preferred.sort();
            preferred
        };

        let sub = self.enc_matrix.rows_subset(&decode_rows);
        let inv = sub.invert().ok_or_else(|| anyhow!("matrix not invertible"))?;

        let known: Vec<&Vec<u8>> = decode_rows.iter()
            .map(|&i| present[i].as_ref().unwrap())
            .collect();

        let mut result: Vec<Vec<u8>> = vec![vec![0u8; shard_size]; self.total_shards()];
        for b in 0..shard_size {
            let col: Vec<u8> = known.iter().map(|s| s[b]).collect();
            let recovered = inv.mul_vec(&col);
            for (di, &val) in recovered.iter().enumerate() {
                result[di][b] = val;
            }
        }
        // Fill in parity shards from recovered data
        let parity_enc = Matrix::cauchy_encoding(self.data_shards, self.parity_shards);
        for b in 0..shard_size {
            let col: Vec<u8> = (0..self.data_shards).map(|i| result[i][b]).collect();
            for p in 0..self.parity_shards {
                result[self.data_shards + p][b] =
                    (0..self.data_shards).fold(0u8, |acc, c|
                        acc ^ crate::gf256::mul(parity_enc.data[self.data_shards + p][c], col[c]));
            }
        }
        Ok(result)
    }

    /// Re-join data shards into the original byte sequence
    pub fn join(&self, shards: &[Vec<u8>], original_len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(original_len);
        for s in shards.iter().take(self.data_shards) { out.extend_from_slice(s); }
        out.truncate(original_len);
        out
    }
}

fn shard_size(total: usize, data_shards: usize) -> usize {
    (total + data_shards - 1) / data_shards
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_no_loss() {
        let rs   = ReedSolomon::new(4, 2);
        let data = b"Hello, VaultS3 erasure coding!".to_vec();
        let shards = rs.encode(&data).unwrap();
        assert_eq!(shards.len(), 6);
        let present: Vec<Option<Vec<u8>>> = shards.iter().map(|s| Some(s.clone())).collect();
        let recovered = rs.reconstruct(present).unwrap();
        let joined = rs.join(&recovered, data.len());
        assert_eq!(joined, data);
    }

    #[test]
    fn encode_decode_with_2_missing() {
        let rs   = ReedSolomon::new(4, 2);
        let data = (0u8..=255).cycle().take(1024).collect::<Vec<_>>();
        let shards = rs.encode(&data).unwrap();
        // Drop shards 0 and 3
        let present: Vec<Option<Vec<u8>>> = shards.iter().enumerate().map(|(i, s)| {
            if i == 0 || i == 3 { None } else { Some(s.clone()) }
        }).collect();
        let recovered = rs.reconstruct(present).unwrap();
        let joined = rs.join(&recovered, data.len());
        assert_eq!(joined, data);
    }

    #[test]
    fn too_many_missing_returns_err() {
        let rs     = ReedSolomon::new(4, 2);
        let data   = vec![1u8; 64];
        let shards = rs.encode(&data).unwrap();
        let present: Vec<Option<Vec<u8>>> = shards.iter().enumerate().map(|(i, s)| {
            if i < 3 { None } else { Some(s.clone()) }
        }).collect();
        assert!(rs.reconstruct(present).is_err());
    }
}
