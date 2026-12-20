//! Picks wallpapers for rotation, including one different image per monitor.

/// Picks sequential images while keeping assignments distinct when the pool
/// can cover every target, and avoiding each target's current image when a
/// valid distinct assignment exists. Matching cost is O(targets² × pool size),
/// with target counts normally limited to the number of connected monitors.
pub fn pick_sequential_indices(
    pool_len: usize,
    previous: usize,
    current: &[Option<usize>],
) -> Vec<usize> {
    if pool_len == 0 || current.is_empty() {
        return Vec::new();
    }

    let start = (previous % pool_len + 1) % pool_len;
    let starts: Vec<usize> = (0..current.len())
        .map(|target| (start + target) % pool_len)
        .collect();
    pick_target_indices(pool_len, current, &starts)
}

/// Picks distinct random images while avoiding each target's current image
/// whenever a complete assignment exists.
pub fn pick_random_target_indices(
    pool_len: usize,
    current: &[Option<usize>],
    entropy: u64,
) -> Vec<usize> {
    if pool_len == 0 || current.is_empty() {
        return Vec::new();
    }
    let mut state = entropy ^ 0x9E37_79B9_7F4A_7C15;
    let starts: Vec<usize> = (0..current.len())
        .map(|_| {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(0x2545_F491_4F6C_DD1D) % pool_len as u64) as usize
        })
        .collect();
    pick_target_indices(pool_len, current, &starts)
}

fn pick_target_indices(pool_len: usize, current: &[Option<usize>], starts: &[usize]) -> Vec<usize> {
    fn assign(
        target: usize,
        pool_len: usize,
        current: &[Option<usize>],
        starts: &[usize],
        owners: &mut [Option<usize>],
        seen: &mut [bool],
    ) -> bool {
        let preferred = starts[target];
        for avoid_current in [true, false] {
            for offset in 0..pool_len {
                let candidate = (preferred + offset) % pool_len;
                if seen[candidate]
                    || (avoid_current && current[target] == Some(candidate))
                    || (!avoid_current && current[target] != Some(candidate))
                {
                    continue;
                }
                seen[candidate] = true;
                if owners[candidate].is_none()
                    || assign(
                        owners[candidate].unwrap(),
                        pool_len,
                        current,
                        starts,
                        owners,
                        seen,
                    )
                {
                    owners[candidate] = Some(target);
                    return true;
                }
            }
        }
        false
    }

    let mut owners = vec![None; pool_len];
    for target in 0..current.len().min(pool_len) {
        let mut seen = vec![false; pool_len];
        assign(target, pool_len, current, starts, &mut owners, &mut seen);
    }

    let mut picks = vec![None; current.len()];
    for (candidate, target) in owners.into_iter().enumerate() {
        if let Some(target) = target {
            picks[target] = Some(candidate);
        }
    }
    for target in 0..picks.len() {
        if picks[target].is_none() {
            let preferred = starts[target];
            picks[target] = (0..pool_len)
                .map(|offset| (preferred + offset) % pool_len)
                .find(|candidate| current[target] != Some(*candidate))
                .or(Some(preferred));
        }
    }
    picks.into_iter().map(Option::unwrap).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_inputs() {
        assert!(pick_sequential_indices(0, 0, &[None, None]).is_empty());
        assert!(pick_random_target_indices(5, &[], 1).is_empty());
    }

    #[test]
    fn random_is_distinct_and_avoids_previous() {
        for seed in 0..500u64 {
            let v = pick_random_target_indices(6, &[Some(3), None], seed);
            assert_eq!(v.len(), 2);
            assert_ne!(v[0], v[1], "seed {seed}");
            assert_ne!(v[0], 3, "seed {seed}");
            assert!(v.iter().all(|&i| i < 6), "seed {seed}");
        }
    }

    #[test]
    fn small_pool_still_returns_valid() {
        let v = pick_random_target_indices(2, &[Some(0), None, None], 7);
        assert_eq!(v.len(), 3);
        assert!(v.iter().all(|&i| i < 2));
        assert_eq!(
            pick_random_target_indices(1, &[Some(0), Some(0)], 7),
            vec![0, 0]
        );
    }

    #[test]
    fn pool_equal_to_screen_count_uses_every_image_once() {
        for seed in 0..200u64 {
            let mut v = pick_random_target_indices(2, &[Some(0), Some(1)], seed);
            v.sort();
            assert_eq!(v, vec![0, 1], "seed {seed}");
            let mut v = pick_random_target_indices(3, &[Some(1), None, None], seed);
            v.sort();
            assert_eq!(v, vec![0, 1, 2], "seed {seed}");
        }
    }

    #[test]
    fn sequential_walks_forward() {
        assert_eq!(pick_sequential_indices(5, 3, &[None, None]), vec![4, 0]);
    }

    #[test]
    fn random_avoids_each_screen_current_image() {
        for seed in 0..500u64 {
            let picks = pick_random_target_indices(4, &[Some(0), Some(1)], seed);
            assert_ne!(picks[0], 0, "seed {seed}");
            assert_ne!(picks[1], 1, "seed {seed}");
            assert_ne!(picks[0], picks[1], "seed {seed}");
        }
    }

    #[test]
    fn random_single_screen_still_avoids_previous_image() {
        for seed in 0..100u64 {
            let picks = pick_random_target_indices(4, &[Some(2)], seed);
            assert_eq!(picks.len(), 1);
            assert_ne!(picks[0], 2, "seed {seed}");
        }
    }

    #[test]
    fn sequential_assignments_stay_distinct_after_unchanged_targets_are_skipped() {
        // Three images for two screens. The naive sequence [2, 0] would leave
        // screen one on 0 and move screen two from 1 to 0, producing a duplicate.
        let picks = pick_sequential_indices(3, 1, &[Some(0), Some(1)]);
        assert_eq!(picks.len(), 2);
        assert_ne!(picks[0], 0);
        assert_ne!(picks[1], 1);
        assert_ne!(picks[0], picks[1]);
    }

    #[test]
    fn sequential_assignments_handle_pool_smaller_than_screen_count() {
        let picks = pick_sequential_indices(2, 0, &[Some(0), Some(1), Some(0)]);
        assert_eq!(picks.len(), 3);
        assert!(picks.iter().all(|pick| *pick < 2));
        assert_ne!(picks[0], 0);
        assert_ne!(picks[1], 1);
    }

    #[test]
    fn random_assignment_can_swap_all_images_when_pool_equals_screens() {
        for seed in 0..64 {
            let picks = pick_random_target_indices(2, &[Some(0), Some(1)], seed);
            assert_eq!(picks.len(), 2);
            assert_ne!(picks[0], picks[1]);
            assert_ne!(picks[0], 0);
            assert_ne!(picks[1], 1);
        }
    }
}
