//! GF(2^8) arithmetic over the field with irreducible polynomial
//! x^8 + x^4 + x^3 + x^2 + 1  (0x11d)
//!
//! Multiplication via log/exp tables — O(1) per operation.

const POLY: u32 = 0x11d;

std::thread_local! {
    static EXP_TABLE: [u8; 512] = build_exp();
    static LOG_TABLE: [u8; 256] = build_log();
}

fn build_exp() -> [u8; 512] {
    let mut exp = [0u8; 512];
    let mut x: u32 = 1;
    for i in 0..255usize {
        exp[i] = x as u8;
        x <<= 1;
        if x & 0x100 != 0 { x ^= POLY; }
    }
    for i in 255..512usize { exp[i] = exp[i - 255]; }
    exp
}

fn build_log() -> [u8; 256] {
    let exp = build_exp();
    let mut log = [0u8; 256];
    for i in 0..255usize { log[exp[i] as usize] = i as u8; }
    log
}

#[inline]
pub fn add(a: u8, b: u8) -> u8 { a ^ b }

#[inline]
pub fn mul(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 { return 0; }
    EXP_TABLE.with(|exp| LOG_TABLE.with(|log| {
        exp[(log[a as usize] as usize) + (log[b as usize] as usize)]
    }))
}

#[inline]
pub fn div(a: u8, b: u8) -> u8 {
    assert_ne!(b, 0, "division by zero in GF(256)");
    if a == 0 { return 0; }
    EXP_TABLE.with(|exp| LOG_TABLE.with(|log| {
        let diff = (log[a as usize] as i32 - log[b as usize] as i32 + 255) as usize % 255;
        exp[diff]
    }))
}

#[inline]
pub fn pow(a: u8, n: usize) -> u8 {
    if n == 0 { return 1; }
    if a == 0 { return 0; }
    EXP_TABLE.with(|exp| LOG_TABLE.with(|log| {
        exp[((log[a as usize] as usize) * n) % 255]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn add_self_zero()   { assert_eq!(add(0xab, 0xab), 0); }
    #[test] fn mul_one()         { for i in 1u8..=255 { assert_eq!(mul(i, 1), i); } }
    #[test] fn mul_commutative() { assert_eq!(mul(3, 7), mul(7, 3)); }
    #[test] fn div_mul_inverse() {
        for a in 1u8..=255 { for b in 1u8..=255 {
            assert_eq!(div(mul(a, b), b), a);
        }}
    }
}
