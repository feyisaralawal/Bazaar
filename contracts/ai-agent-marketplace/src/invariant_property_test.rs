//! Property-based invariant tests for reputation updates and fee splits.
//!
//! These tests use a small, deterministic PRNG (xorshift64*) with bounded
//! iteration counts so they run quickly and reproducibly in CI (well under 30s).
//!
//! Invariants under test:
//!
//! 1. Reputation bound: after any sequence of reviews/updates, a reputation
//!    value is always bounded to `0..=100` (inclusive). No update, however
//!    large or negative, may push the value outside this range.
//!
//! 2. Fee split conservation: for any amount and fee, `fee + payout == amount`
//!    with no rounding loss, where `payout = amount - fee`. This must hold for
//!    both the fee calculation and the resolution path.

#[cfg(test)]
mod tests {
    use crate::{
        calculate_fee, calculate_payout, resolve_fee_split, update_reputation, Reputation,
        MAX_REPUTATION, MIN_REPUTATION,
    };

    /// Deterministic xorshift64* PRNG so tests are reproducible across runs.
    struct Rng(u64);

    impl Rng {
        fn new(seed: u64) -> Self {
            // Avoid the all-zero state, which is a fixed point for xorshift.
            Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
        }

        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        /// Uniform-ish value in `0..bound` (bound must be > 0).
        fn next_bounded(&mut self, bound: u64) -> u64 {
            self.next_u64() % bound
        }

        /// Signed delta in `-range..=range`.
        fn next_delta(&mut self, range: i64) -> i64 {
            let span = (range as u64) * 2 + 1;
            (self.next_bounded(span) as i64) - range
        }
    }

    const ITERATIONS: usize = 2_000;

    /// Invariant 1: reputation is always bounded to `0..=100` after any
    /// sequence of reviews/updates, regardless of the magnitude or sign of
    /// the applied deltas.
    #[test]
    fn reputation_always_bounded_after_random_updates() {
        let mut rng = Rng::new(0xDEAD_BEEF_CAFE_F00D);

        for _ in 0..ITERATIONS {
            let mut rep = Reputation::new(rng.next_bounded(101) as u8);

            // Apply a random sequence of updates with wildly varying deltas.
            let steps = 1 + rng.next_bounded(20) as usize;
            for _ in 0..steps {
                let delta = rng.next_delta(1_000);
                rep = update_reputation(rep, delta);

                assert!(
                    rep.value() >= MIN_REPUTATION && rep.value() <= MAX_REPUTATION,
                    "reputation {} out of bounds after delta {}",
                    rep.value(),
                    delta
                );
            }
        }
    }

    /// Invariant 1 (edge cases): extreme deltas still clamp to `0..=100`.
    #[test]
    fn reputation_bounded_for_extreme_deltas() {
        let extremes = [i64::MIN / 2, -1_000_000, -101, -1, 0, 1, 101, 1_000_000, i64::MAX / 2];

        for start in 0u8..=100 {
            for &delta in &extremes {
                let rep = update_reputation(Reputation::new(start), delta);
                assert!(
                    rep.value() >= MIN_REPUTATION && rep.value() <= MAX_REPUTATION,
                    "reputation {} out of bounds for start {} delta {}",
                    rep.value(),
                    start,
                    delta
                );
            }
        }
    }

    /// Invariant 2: `fee + payout == amount` with no rounding loss, where
    /// `payout = amount - fee`, across random amounts and fee rates.
    #[test]
    fn fee_split_conserves_amount() {
        let mut rng = Rng::new(0x0123_4567_89AB_CDEF);

        for _ in 0..ITERATIONS {
            // Amounts from 0 up to 1e12 to exercise large values too.
            let amount = rng.next_u64() % 1_000_000_000_000;
            // Fee rate in basis points, 0..=10_000 (0%..=100%).
            let fee_bps = rng.next_bounded(10_001) as u32;

            let fee = calculate_fee(amount, fee_bps);
            let payout = calculate_payout(amount, fee);

            assert!(
                fee <= amount,
                "fee {} exceeds amount {} (bps {})",
                fee,
                amount,
                fee_bps
            );
            assert_eq!(
                fee + payout,
                amount,
                "fee {} + payout {} != amount {} (bps {})",
                fee,
                payout,
                amount,
                fee_bps
            );
        }
    }

    /// Invariant 2 (resolution path): resolving a fee split yields a fee and
    /// payout that sum exactly to the original amount.
    #[test]
    fn fee_resolution_conserves_amount() {
        let mut rng = Rng::new(0xFEDC_BA98_7654_3210);

        for _ in 0..ITERATIONS {
            let amount = rng.next_u64() % 1_000_000_000_000;
            let fee_bps = rng.next_bounded(10_001) as u32;

            let (fee, payout) = resolve_fee_split(amount, fee_bps);

            assert!(
                fee <= amount,
                "resolved fee {} exceeds amount {} (bps {})",
                fee,
                amount,
                fee_bps
            );
            assert_eq!(
                fee + payout,
                amount,
                "resolved fee {} + payout {} != amount {} (bps {})",
                fee,
                payout,
                amount,
                fee_bps
            );
        }
    }

    /// Combined invariant check: interleave reputation updates and fee splits
    /// to ensure both invariants hold simultaneously under random sequences.
    #[test]
    fn combined_invariants_hold() {
        let mut rng = Rng::new(0xABCD_EF01_2345_6789);

        for _ in 0..ITERATIONS {
            let mut rep = Reputation::new(rng.next_bounded(101) as u8);
            let delta = rng.next_delta(500);
            rep = update_reputation(rep, delta);
            assert!(
                rep.value() >= MIN_REPUTATION && rep.value() <= MAX_REPUTATION,
                "reputation {} out of bounds after delta {}",
                rep.value(),
                delta
            );

            let amount = rng.next_u64() % 1_000_000_000_000;
            let fee_bps = rng.next_bounded(10_001) as u32;
            let (fee, payout) = resolve_fee_split(amount, fee_bps);
            assert_eq!(
                fee + payout,
                amount,
                "resolved fee {} + payout {} != amount {} (bps {})",
                fee,
                payout,
                amount,
                fee_bps
            );
        }
    }
}