//! Stands in for the `rand` crate, with just what piccolo's math.random uses. The real one's
//! SmallRng takes a smaller seed on 32-bit targets, so piccolo doesn't build for WebAssembly
//! with it. Remove once piccolo does.

pub use rand_core::{RngCore, SeedableRng};
use std::ops::RangeInclusive;

pub mod rngs {
    pub use rand_xoshiro::Xoshiro256PlusPlus as SmallRng;
}

pub trait Standard {
    fn from_bits(bits: u64) -> Self;
}

impl Standard for f64 {
    /// 0 up to, but not including, 1.
    fn from_bits(bits: u64) -> f64 {
        (bits >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl Standard for i64 {
    fn from_bits(bits: u64) -> i64 {
        bits as i64
    }
}

pub trait Rng: RngCore {
    fn r#gen<T: Standard>(&mut self) -> T {
        T::from_bits(self.next_u64())
    }

    fn gen_range(&mut self, r: RangeInclusive<i64>) -> i64 {
        assert!(r.start() <= r.end(), "empty range");
        let size = (*r.end() as i128 - *r.start() as i128 + 1) as u128;
        (*r.start() as i128 + ((self.next_u64() as u128 * size) >> 64) as i128) as i64
    }
}

impl<R: RngCore> Rng for R {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_in_range() {
        let mut r = rngs::SmallRng::seed_from_u64(1);
        let mut seen = [0; 6];
        for _ in 0..6000 {
            seen[r.gen_range(1..=6) as usize - 1] += 1;
            assert!((0.0..1.0).contains(&r.r#gen::<f64>()));
            r.gen_range(i64::MIN..=i64::MAX);
        }
        assert!(seen.iter().all(|n| (800..1200).contains(n)), "{seen:?}");
        assert_eq!(r.gen_range(5..=5), 5);
    }
}
