//! Cauchy matrix over GF(256) — used to build the encoding matrix.
//! A Cauchy matrix M[i][j] = 1 / (x_i XOR y_j) is always invertible
//! for distinct x_i, y_j, making it ideal for MDS erasure codes.

use crate::gf256::{add, div, mul};

#[derive(Debug, Clone)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<Vec<u8>>,
}

impl Matrix {
    pub fn new(rows: usize, cols: usize) -> Self {
        Self { rows, cols, data: vec![vec![0u8; cols]; rows] }
    }

    /// Identity matrix
    pub fn identity(n: usize) -> Self {
        let mut m = Self::new(n, n);
        for i in 0..n { m.data[i][i] = 1; }
        m
    }

    /// Vandermonde-style encoding matrix: top = identity (data rows),
    /// bottom = Cauchy rows (parity rows).
    pub fn cauchy_encoding(data: usize, parity: usize) -> Self {
        let mut m = Self::new(data + parity, data);
        // Data rows = identity
        for i in 0..data { m.data[i][i] = 1; }
        // Parity rows = Cauchy
        for i in 0..parity {
            for j in 0..data {
                m.data[data + i][j] = div(1, add((i + data) as u8, j as u8));
            }
        }
        m
    }

    /// Gaussian elimination to find the inverse of a square matrix.
    /// Returns None if singular.
    pub fn invert(&self) -> Option<Self> {
        assert_eq!(self.rows, self.cols);
        let n = self.rows;
        let mut aug = Self::new(n, 2 * n);
        for i in 0..n {
            for j in 0..n { aug.data[i][j] = self.data[i][j]; }
            aug.data[i][n + i] = 1;
        }
        // Forward elimination
        for col in 0..n {
            let pivot = (col..n).find(|&r| aug.data[r][col] != 0)?;
            aug.data.swap(col, pivot);
            let scale = aug.data[col][col];
            for j in 0..2*n { aug.data[col][j] = div(aug.data[col][j], scale); }
            for row in 0..n {
                if row == col { continue; }
                let factor = aug.data[row][col];
                for j in 0..2*n {
                    let v = mul(factor, aug.data[col][j]);
                    aug.data[row][j] ^= v;
                }
            }
        }
        let mut inv = Self::new(n, n);
        for i in 0..n { for j in 0..n { inv.data[i][j] = aug.data[i][n + j]; } }
        Some(inv)
    }

    /// Matrix × vector over GF(256)
    pub fn mul_vec(&self, v: &[u8]) -> Vec<u8> {
        assert_eq!(v.len(), self.cols);
        (0..self.rows).map(|r|
            (0..self.cols).fold(0u8, |acc, c| acc ^ mul(self.data[r][c], v[c]))
        ).collect()
    }

    /// Sub-matrix with given row indices
    pub fn rows_subset(&self, rows: &[usize]) -> Self {
        let data: Vec<Vec<u8>> = rows.iter().map(|&r| self.data[r].clone()).collect();
        Self { rows: rows.len(), cols: self.cols, data }
    }
}
