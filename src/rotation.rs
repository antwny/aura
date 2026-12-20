//! Picks wallpapers for rotation, including one different image per monitor.

/// Picks `count` pool indices for one rotation step.
///
/// Random order: distinct indices (as far as the pool allows), none in
/// `avoid` when the pool has room. Sequential order: consecutive indices
/// after `previous`. `entropy` is any changing number (e.g. a clock reading).
pub fn pick_indices(pool_len: usize, count: usize, previous: usize, avoid: &[usize], random: bool, entropy: u64) -> Vec<usize> {
    if pool_len == 0 || count == 0 {
        return Vec::new();
    }
    if !random {
        return (0..count).map(|i| (previous + 1 + i) % pool_len).collect();
    }
    let mut state = entropy ^ 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        // xorshift64*: cheap, good enough for shuffling wallpapers.
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };
    let mut picked: Vec<usize> = Vec::with_capacity(count);
    for _ in 0..count {
        // Strictest first: not already used and not currently shown. If that
        // leaves nothing, allow currently shown images; only then allow repeats.
        let start = (next() % pool_len as u64) as usize;
        let candidate = || (0..pool_len).map(|offset| (start + offset) % pool_len);
        let choice = candidate()
            .find(|i| !picked.contains(i) && !avoid.contains(i))
            .or_else(|| candidate().find(|i| !picked.contains(i)))
            // Pool smaller than the screen count: repeats are unavoidable.
            .unwrap_or_else(|| (next() % pool_len as u64) as usize);
        picked.push(choice);
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_inputs() {
        assert!(pick_indices(0, 2, 0, &[], true, 1).is_empty());
        assert!(pick_indices(5, 0, 0, &[], true, 1).is_empty());
    }

    #[test]
    fn random_is_distinct_and_avoids_previous() {
        for seed in 0..500u64 {
            let v = pick_indices(6, 2, 3, &[3], true, seed);
            assert_eq!(v.len(), 2);
            assert_ne!(v[0], v[1], "seed {seed}");
            assert!(v.iter().all(|&i| i != 3 && i < 6), "seed {seed}");
        }
    }

    #[test]
    fn small_pool_still_returns_valid() {
        let v = pick_indices(2, 3, 0, &[0], true, 7);
        assert_eq!(v.len(), 3);
        assert!(v.iter().all(|&i| i < 2));
        assert_eq!(pick_indices(1, 2, 0, &[0], true, 7), vec![0, 0]);
    }

    #[test]
    fn pool_equal_to_screen_count_uses_every_image_once() {
        for seed in 0..200u64 {
            let mut v = pick_indices(2, 2, 0, &[0], true, seed);
            v.sort();
            assert_eq!(v, vec![0, 1], "seed {seed}");
            let mut v = pick_indices(3, 3, 1, &[1], true, seed);
            v.sort();
            assert_eq!(v, vec![0, 1, 2], "seed {seed}");
        }
    }

    #[test]
    fn sequential_walks_forward() {
        assert_eq!(pick_indices(5, 2, 3, &[4, 0], false, 0), vec![4, 0]);
    }

    #[test]
    fn random_avoids_each_screen_current_image() {
        for seed in 0..500u64 {
            let picks = pick_indices(4, 2, 0, &[0, 1], true, seed);
            assert_ne!(picks[0], 0, "seed {seed}");
            assert_ne!(picks[1], 1, "seed {seed}");
            assert_ne!(picks[0], picks[1], "seed {seed}");
        }
    }

    #[test]
    fn random_single_screen_still_avoids_previous_image() {
        for seed in 0..100u64 {
            let picks = pick_indices(4, 1, 2, &[2], true, seed);
            assert_eq!(picks.len(), 1);
            assert_ne!(picks[0], 2, "seed {seed}");
        }
    }
}
