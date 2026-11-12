//! Transposition table as described by Romen: compact 80-bit key, prime table
//! size S, only the low `k` bits of the key stored (Chinese remainder theorem
//! makes `(key mod S, key mod 2^k)` collision free when `S * 2^k >= 2^80`),
//! 64-bit entries accessed atomically, replacement NEW / BIG / TWOBIG.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replace {
    New,
    Big,
    TwoBig,
}

impl std::str::FromStr for Replace {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "new" => Ok(Replace::New),
            "big" => Ok(Replace::Big),
            "twobig" => Ok(Replace::TwoBig),
            _ => Err(format!("unknown replacement strategy {s}")),
        }
    }
}

/// Ask the kernel to back a large table with transparent huge pages (the
/// tables are probed at random, so 4 KiB pages mean a TLB miss per probe).
/// Disabled by setting `C43D_NO_THP`.
#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
pub fn advise_huge_pages<T>(v: &[T]) {
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" {
            fn madvise(addr: *mut std::ffi::c_void, len: usize, advice: i32) -> i32;
        }
        const MADV_HUGEPAGE: i32 = 14;
        let bytes = std::mem::size_of_val(v);
        if bytes < (64 << 20) || std::env::var_os("C43D_NO_THP").is_some() {
            return;
        }
        // align to 2 MiB inside the allocation
        let start = (v.as_ptr() as usize + (2 << 20) - 1) & !((2 << 20) - 1);
        let end = (v.as_ptr() as usize + bytes) & !((2 << 20) - 1);
        if end > start {
            unsafe {
                madvise(start as *mut std::ffi::c_void, end - start, MADV_HUGEPAGE);
            }
        }
    }
}

pub fn zeroed_atomics(n: usize) -> Vec<AtomicU64> {
    // vec![0u64; n] uses calloc: pages are mapped lazily, so this is O(1).
    let mut v = std::mem::ManuallyDrop::new(vec![0u64; n]);
    advise_huge_pages(&v[..]);
    // SAFETY: AtomicU64 has the same size and alignment as u64.
    unsafe { Vec::from_raw_parts(v.as_mut_ptr() as *mut AtomicU64, v.len(), v.capacity()) }
}

fn mul_mod(a: u64, b: u64, m: u64) -> u64 {
    ((a as u128 * b as u128) % m as u128) as u64
}
fn pow_mod(mut a: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1;
    a %= m;
    while e > 0 {
        if e & 1 == 1 {
            r = mul_mod(r, a, m);
        }
        a = mul_mod(a, a, m);
        e >>= 1;
    }
    r
}
pub fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for p in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        if n % p == 0 {
            return n == p;
        }
    }
    let (mut d, mut s) = (n - 1, 0);
    while d % 2 == 0 {
        d /= 2;
        s += 1;
    }
    'w: for a in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        let mut x = pow_mod(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mul_mod(x, x, n);
            if x == n - 1 {
                continue 'w;
            }
        }
        return false;
    }
    true
}
pub fn prime_below(mut n: u64) -> u64 {
    while !is_prime(n) {
        n -= 1;
    }
    n
}

const VALID: u64 = 1 << 56;
const RESULT: u64 = 1 << 57;
const WORK_SHIFT: u32 = 58;

pub struct PaperTT {
    data: Vec<AtomicU64>,
    size: u64, // S, number of buckets (prime)
    slots: usize,
    kbits: u32,
    kmask: u64,
    pub strat: Replace,
}

impl PaperTT {
    /// `bytes`: memory budget. Each slot is 8 bytes; TWOBIG uses 2 slots per bucket.
    pub fn new(bytes: usize, strat: Replace) -> Self {
        let slots = if strat == Replace::TwoBig { 2 } else { 1 };
        let size = prime_below((bytes / 8 / slots) as u64);
        let floor_log = 63 - size.leading_zeros();
        let kbits = 80 - floor_log;
        assert!(kbits <= 56, "table too small for exact 64-bit entries (need >= 2^24 buckets)");
        PaperTT {
            data: zeroed_atomics(size as usize * slots),
            size,
            slots,
            kbits,
            kmask: (1u64 << kbits) - 1,
            strat,
        }
    }

    pub fn buckets(&self) -> u64 {
        self.size
    }
    pub fn key_bits(&self) -> u32 {
        self.kbits
    }

    /// Hash of the 80-bit key (cover:16 | board:64) modulo S, as in the write-up.
    #[inline(always)]
    fn index(&self, cover: u64, board: u64) -> usize {
        let s = self.size;
        let h = (cover << 48) % s;
        let h = ((h << 16) + (board % s)) % s;
        h as usize * self.slots
    }

    #[inline(always)]
    pub fn get(&self, cover: u64, board: u64) -> Option<bool> {
        let i = self.index(cover, board);
        let k = board & self.kmask | VALID;
        for j in 0..self.slots {
            let e = self.data[i + j].load(Relaxed);
            if e & (self.kmask | VALID) == k {
                return Some(e & RESULT != 0);
            }
        }
        None
    }

    /// `work`: log2 of the subtree size (0..=63).
    #[inline(always)]
    pub fn put(&self, cover: u64, board: u64, result: bool, work: u32) {
        let i = self.index(cover, board);
        let k = board & self.kmask | VALID;
        let e = k | if result { RESULT } else { 0 } | (work.min(63) as u64) << WORK_SHIFT;
        let w = |x: u64| x >> WORK_SHIFT;
        match self.strat {
            Replace::New => self.data[i].store(e, Relaxed),
            Replace::Big => {
                let old = self.data[i].load(Relaxed);
                if old & VALID == 0 || w(old) <= w(e) || old & (self.kmask | VALID) == k {
                    self.data[i].store(e, Relaxed)
                }
            }
            Replace::TwoBig => {
                let old = self.data[i].load(Relaxed);
                if old & (self.kmask | VALID) == k || old & VALID == 0 {
                    self.data[i].store(e, Relaxed);
                } else if w(e) >= w(old) {
                    self.data[i].store(e, Relaxed);
                    self.data[i + 1].store(old, Relaxed);
                } else {
                    self.data[i + 1].store(e, Relaxed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primes() {
        assert!(is_prime(2813000011));
        assert_eq!(prime_below(100), 97);
    }
    #[test]
    fn exact_keys() {
        let tt = PaperTT::new(1 << 29, Replace::TwoBig);
        // Keys that agree in the low k bits but differ above must not alias.
        let b1 = 0x1234_5678_9ABC_DEF0u64;
        let b2 = b1 ^ (1u64 << 60);
        tt.put(0, b1, true, 5);
        assert_eq!(tt.get(0, b1), Some(true));
        assert_eq!(tt.get(0, b2), None);
        assert_eq!(tt.get(1, b1), None);
    }
}
