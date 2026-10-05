use stare_core::{sid_span, Sid};

/// Why a flat `[lo0, hi0, lo1, hi1, …]` array is not a valid `SidRangeSet`.
///
/// Decoding is strict — a wire format should detect corruption, not repair it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FlatFormatError {
    #[error("flat range set has odd length {0}")]
    OddLength(usize),
    #[error("interval {index} is inverted: ({lo:#x}, {hi:#x})")]
    Inverted { index: usize, lo: u64, hi: u64 },
    #[error("interval {index} does not start strictly after its predecessor's end + 1")]
    NotCanonical { index: usize },
}

/// A sorted, non-overlapping list of inclusive `(lo, hi)` position-span intervals.
///
/// Elements are curve *positions* (see `stare_core::sid_span`), never raw SIDs; convert
/// at the boundary with `from_sids`, not inside the algebra. Analogous to `HtmRange` in
/// the C++ reference; the canonical type for spatial set operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidRangeSet(Vec<(Sid, Sid)>);

impl SidRangeSet {
    /// Serializes as `[lo0, hi0, lo1, hi1, …]`, the manifest wire format.
    pub fn to_flat(&self) -> Vec<u64> {
        self.0.iter().flat_map(|&(lo, hi)| [lo, hi]).collect()
    }

    /// Decodes `to_flat` output, rejecting anything that is not already sorted, disjoint,
    /// and non-adjacent.
    pub fn from_flat(flat: &[u64]) -> Result<Self, FlatFormatError> {
        if !flat.len().is_multiple_of(2) {
            return Err(FlatFormatError::OddLength(flat.len()));
        }
        let mut intervals: Vec<(Sid, Sid)> = Vec::with_capacity(flat.len() / 2);
        for (index, pair) in flat.chunks_exact(2).enumerate() {
            let (lo, hi) = (pair[0], pair[1]);
            if lo > hi {
                return Err(FlatFormatError::Inverted { index, lo, hi });
            }
            if let Some(&(_, prev_hi)) = intervals.last() {
                if prev_hi == u64::MAX || lo <= prev_hi + 1 {
                    return Err(FlatFormatError::NotCanonical { index });
                }
            }
            intervals.push((lo, hi));
        }
        Ok(Self(intervals))
    }

    /// Builds the coalesced position-span cover of SIDs at any mix of levels.
    ///
    /// Descendants fold into ancestors and complete sibling sets fold into their parent, so
    /// the result is the coarsest exact description of the covered area.
    pub fn from_sids(sids: &[Sid]) -> Self {
        let spans: Vec<(Sid, Sid)> = sids.iter().map(|&s| sid_span(s)).collect();
        Self::from_ranges(&spans)
    }

    pub fn intervals(&self) -> &[(Sid, Sid)] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Builds an empty range set.
    pub fn empty() -> Self {
        Self(Vec::new())
    }

    /// Builds a single interval from inclusive curve positions (span endpoints), not SID names.
    ///
    /// `lo` must be <= `hi`; violating this returns an empty set rather than panicking,
    /// since callers may compute `(lo, hi)` from level arithmetic where an off-by-one
    /// elsewhere should not crash traversal.
    pub fn from_range(lo: Sid, hi: Sid) -> Self {
        if lo > hi {
            return Self(Vec::new());
        }
        Self(vec![(lo, hi)])
    }

    /// Sorts and merges inclusive `(lo, hi)` curve-position ranges (span endpoints, not SID names).
    ///
    /// Ranges with `lo > hi` are dropped.
    pub fn from_ranges(ranges: &[(Sid, Sid)]) -> Self {
        let mut sorted: Vec<(Sid, Sid)> = ranges
            .iter()
            .copied()
            .filter(|&(lo, hi)| lo <= hi)
            .collect();
        sorted.sort_unstable();
        let mut merged: Vec<(Sid, Sid)> = Vec::new();
        for (lo, hi) in sorted {
            if let Some(last) = merged.last_mut() {
                if lo <= last.1.saturating_add(1) {
                    last.1 = last.1.max(hi);
                    continue;
                }
            }
            merged.push((lo, hi));
        }
        Self(merged)
    }

    /// O(n) merge of two sorted interval lists.
    pub fn union(a: &SidRangeSet, b: &SidRangeSet) -> SidRangeSet {
        let mut result: Vec<(Sid, Sid)> = Vec::new();
        let mut ai = a.0.iter().peekable();
        let mut bi = b.0.iter().peekable();

        loop {
            let (lo, hi) = match (ai.peek(), bi.peek()) {
                (Some(&&(alo, _)), Some(&&(blo, _))) => {
                    if alo <= blo {
                        *ai.next().unwrap()
                    } else {
                        *bi.next().unwrap()
                    }
                }
                (Some(_), None) => *ai.next().unwrap(),
                (None, Some(_)) => *bi.next().unwrap(),
                (None, None) => break,
            };
            if let Some(last) = result.last_mut() {
                if lo <= last.1.saturating_add(1) {
                    last.1 = last.1.max(hi);
                } else {
                    result.push((lo, hi));
                }
            } else {
                result.push((lo, hi));
            }
        }
        SidRangeSet(result)
    }

    /// O(n) intersection of two sorted interval lists.
    pub fn intersection(a: &SidRangeSet, b: &SidRangeSet) -> SidRangeSet {
        let mut result: Vec<(Sid, Sid)> = Vec::new();
        let mut ai = 0;
        let mut bi = 0;
        while ai < a.0.len() && bi < b.0.len() {
            let (alo, ahi) = a.0[ai];
            let (blo, bhi) = b.0[bi];
            let lo = alo.max(blo);
            let hi = ahi.min(bhi);
            if lo <= hi {
                result.push((lo, hi));
            }
            if ahi < bhi {
                ai += 1;
            } else {
                bi += 1;
            }
        }
        SidRangeSet(result)
    }

    /// O(n) set difference: intervals in `a` not covered by any interval in `b`.
    pub fn difference(a: &SidRangeSet, b: &SidRangeSet) -> SidRangeSet {
        let mut result: Vec<(Sid, Sid)> = Vec::new();
        let mut bi = 0;
        for &(mut lo, hi) in &a.0 {
            while bi < b.0.len() && b.0[bi].1 < lo {
                bi += 1;
            }
            let mut j = bi;
            while j < b.0.len() && b.0[j].0 <= hi {
                if b.0[j].0 > lo {
                    result.push((lo, b.0[j].0 - 1));
                }
                lo = b.0[j].1.saturating_add(1);
                j += 1;
            }
            if lo <= hi {
                result.push((lo, hi));
            }
        }
        SidRangeSet(result)
    }

    /// Reports whether any position lies in both sets, stopping at the first overlap.
    pub fn intersects(a: &SidRangeSet, b: &SidRangeSet) -> bool {
        let mut ai = 0;
        let mut bi = 0;
        while ai < a.0.len() && bi < b.0.len() {
            let (alo, ahi) = a.0[ai];
            let (blo, bhi) = b.0[bi];
            if alo.max(blo) <= ahi.min(bhi) {
                return true;
            }
            if ahi < bhi {
                ai += 1;
            } else {
                bi += 1;
            }
        }
        false
    }

    /// Reports whether the whole span of `sid` lies inside a single interval of the set.
    ///
    /// A coarser trixel that is only partially covered is *not* contained.
    pub fn contains_sid(&self, sid: Sid) -> bool {
        let (lo, hi) = sid_span(sid);
        let idx = self.0.partition_point(|&(ilo, _)| ilo <= lo);
        idx > 0 && self.0[idx - 1].1 >= hi
    }

    /// Element-wise `contains_sid`.
    pub fn contains_sids(&self, sids: &[Sid]) -> Vec<bool> {
        sids.iter().map(|&s| self.contains_sid(s)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stare_core::{
        from_latlon_to_sid, sid_children, sid_level, sid_normalize, sid_parent, MAX_LEVEL,
    };

    fn sid(lat: f64, lon: f64, level: u8) -> Sid {
        from_latlon_to_sid(lat, lon, level).unwrap()
    }

    /// Deterministic generator so property tests are reproducible without a dev-dependency.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
        fn latlon(&mut self) -> (f64, f64) {
            let lat = (self.next() % 180_000) as f64 / 1000.0 - 90.0;
            let lon = (self.next() % 360_000) as f64 / 1000.0;
            (lat, lon)
        }
        fn level(&mut self, lo: u8, hi: u8) -> u8 {
            lo + (self.next() % (hi - lo + 1) as u64) as u8
        }
    }

    /// Ancestry by walking up the tree — independent of any span arithmetic.
    fn is_ancestor_or_self(ancestor: Sid, descendant: Sid) -> bool {
        let mut cur = sid_normalize(descendant);
        while sid_level(cur) > sid_level(ancestor) {
            cur = sid_parent(cur);
        }
        cur == sid_normalize(ancestor)
    }

    fn position_covered(set: &SidRangeSet, pos: u64) -> bool {
        set.intervals()
            .iter()
            .any(|&(lo, hi)| lo <= pos && pos <= hi)
    }

    // --- construction from raw positions ---

    #[test]
    fn empty_produces_no_intervals() {
        assert!(SidRangeSet::empty().is_empty());
        assert!(SidRangeSet::empty().intervals().is_empty());
    }

    #[test]
    fn from_range_single_interval_is_returned_unchanged() {
        assert_eq!(SidRangeSet::from_range(10, 20).intervals(), &[(10, 20)]);
    }

    #[test]
    fn from_range_single_point_produces_singleton_interval() {
        assert_eq!(SidRangeSet::from_range(7, 7).intervals(), &[(7, 7)]);
    }

    #[test]
    fn from_range_inverted_bounds_produce_empty_set() {
        assert!(SidRangeSet::from_range(20, 10).is_empty());
    }

    #[test]
    fn from_ranges_merges_overlapping_and_adjacent_pairs() {
        let set = SidRangeSet::from_ranges(&[(1, 3), (4, 6), (10, 12), (11, 15)]);
        assert_eq!(set.intervals(), &[(1, 6), (10, 15)]);
    }

    #[test]
    fn from_ranges_empty_input_produces_empty_set() {
        assert!(SidRangeSet::from_ranges(&[]).is_empty());
    }

    // --- from_sids: multi-level cover (C) ---

    #[test]
    fn from_sids_empty_produces_empty() {
        assert!(SidRangeSet::from_sids(&[]).is_empty());
    }

    #[test]
    fn from_sids_single_sid_is_its_span() {
        let s = sid(10.0, 20.0, 8);
        assert_eq!(SidRangeSet::from_sids(&[s]).intervals(), &[sid_span(s)]);
    }

    #[test]
    fn from_sids_four_siblings_coalesce_to_their_parent() {
        let parent = sid(10.0, 20.0, 8);
        let children = sid_children(parent);
        assert_eq!(
            SidRangeSet::from_sids(&children),
            SidRangeSet::from_sids(&[parent])
        );
    }

    #[test]
    fn from_sids_descendant_folds_into_ancestor() {
        let coarse = sid(10.0, 20.0, 6);
        let fine = sid(10.0, 20.0, 14);
        assert!(is_ancestor_or_self(coarse, fine));
        assert_eq!(
            SidRangeSet::from_sids(&[fine, coarse]),
            SidRangeSet::from_sids(&[coarse])
        );
    }

    #[test]
    fn from_sids_three_siblings_stay_three_intervals_or_fewer_but_not_the_parent() {
        let parent = sid(10.0, 20.0, 8);
        let children = sid_children(parent);
        let set = SidRangeSet::from_sids(&children[..3]);
        assert_ne!(set, SidRangeSet::from_sids(&[parent]));
        let (plo, phi) = sid_span(parent);
        assert!(!(position_covered(&set, plo) && position_covered(&set, phi)));
    }

    #[test]
    fn from_sids_in_different_octants_are_separate_intervals() {
        let a = sid(45.0, 10.0, 5);
        let b = sid(-45.0, 190.0, 5);
        assert_eq!(SidRangeSet::from_sids(&[b, a]).intervals().len(), 2);
    }

    #[test]
    fn from_sids_covers_a_leaf_iff_some_input_is_its_ancestor_or_self() {
        let mut rng = Lcg(0x5eed);
        for _ in 0..200 {
            let n = 1 + (rng.next() % 6) as usize;
            let inputs: Vec<Sid> = (0..n)
                .map(|_| {
                    let (lat, lon) = rng.latlon();
                    sid(lat, lon, rng.level(0, 12))
                })
                .collect();
            let cover = SidRangeSet::from_sids(&inputs);
            // Probe: leaves under each input (must be covered) and random leaves.
            for &s in &inputs {
                let (lat, lon) = stare_core::sid_to_latlon(s)
                    .map(|ll| (ll.lat_degrees, ll.lon_degrees))
                    .unwrap();
                let leaf = sid(lat, lon, MAX_LEVEL);
                assert!(is_ancestor_or_self(s, leaf));
                assert!(
                    position_covered(&cover, leaf),
                    "leaf under input {s:#x} not covered"
                );
            }
            for _ in 0..20 {
                let (lat, lon) = rng.latlon();
                let leaf = sid(lat, lon, MAX_LEVEL);
                let expected = inputs.iter().any(|&s| is_ancestor_or_self(s, leaf));
                assert_eq!(position_covered(&cover, leaf), expected, "leaf {leaf:#x}");
            }
        }
    }

    // --- set algebra on raw positions ---

    #[test]
    fn union_disjoint_ranges_concatenates_them() {
        let a = SidRangeSet::from_range(1, 2);
        let b = SidRangeSet::from_range(5, 6);
        assert_eq!(SidRangeSet::union(&a, &b).intervals(), &[(1, 2), (5, 6)]);
    }

    #[test]
    fn union_overlapping_ranges_merges_them() {
        let a = SidRangeSet::from_range(1, 3);
        let b = SidRangeSet::from_range(2, 4);
        assert_eq!(SidRangeSet::union(&a, &b).intervals(), &[(1, 4)]);
    }

    #[test]
    fn union_adjacent_intervals_merge() {
        let a = SidRangeSet::from_range(1, 2);
        let b = SidRangeSet::from_range(3, 4);
        assert_eq!(SidRangeSet::union(&a, &b).intervals(), &[(1, 4)]);
    }

    #[test]
    fn intersection_overlapping_ranges() {
        let a = SidRangeSet::from_range(1, 4);
        let b = SidRangeSet::from_range(3, 5);
        assert_eq!(SidRangeSet::intersection(&a, &b).intervals(), &[(3, 4)]);
    }

    #[test]
    fn intersection_disjoint_ranges_is_empty() {
        let a = SidRangeSet::from_range(1, 2);
        let b = SidRangeSet::from_range(5, 6);
        assert!(SidRangeSet::intersection(&a, &b).is_empty());
    }

    #[test]
    fn difference_removes_overlap() {
        let a = SidRangeSet::from_range(1, 5);
        let b = SidRangeSet::from_range(3, 4);
        assert_eq!(
            SidRangeSet::difference(&a, &b).intervals(),
            &[(1, 2), (5, 5)]
        );
    }

    #[test]
    fn difference_no_overlap_returns_a_unchanged() {
        let a = SidRangeSet::from_range(1, 3);
        let b = SidRangeSet::from_range(10, 11);
        assert_eq!(SidRangeSet::difference(&a, &b), a);
    }

    #[test]
    fn difference_full_overlap_returns_empty() {
        let a = SidRangeSet::from_range(1, 3);
        let b = SidRangeSet::from_range(1, 3);
        assert!(SidRangeSet::difference(&a, &b).is_empty());
    }

    // --- intersects (A) ---

    #[test]
    fn intersects_is_false_for_disjoint_sets() {
        let a = SidRangeSet::from_range(1, 2);
        let b = SidRangeSet::from_range(5, 6);
        assert!(!SidRangeSet::intersects(&a, &b));
    }

    #[test]
    fn intersects_is_false_for_merely_adjacent_sets() {
        let a = SidRangeSet::from_range(1, 2);
        let b = SidRangeSet::from_range(3, 4);
        assert!(!SidRangeSet::intersects(&a, &b));
    }

    #[test]
    fn intersects_is_true_when_one_position_is_shared() {
        let a = SidRangeSet::from_range(1, 3);
        let b = SidRangeSet::from_range(3, 9);
        assert!(SidRangeSet::intersects(&a, &b));
        assert!(SidRangeSet::intersects(&b, &a));
    }

    #[test]
    fn intersects_is_false_when_either_set_is_empty() {
        let a = SidRangeSet::from_range(1, 3);
        assert!(!SidRangeSet::intersects(&a, &SidRangeSet::empty()));
        assert!(!SidRangeSet::intersects(&SidRangeSet::empty(), &a));
        assert!(!SidRangeSet::intersects(
            &SidRangeSet::empty(),
            &SidRangeSet::empty()
        ));
    }

    #[test]
    fn intersects_finds_overlap_deep_in_the_second_set() {
        let a = SidRangeSet::from_range(100, 101);
        let b = SidRangeSet::from_ranges(&[(1, 2), (10, 11), (50, 60), (101, 200)]);
        assert!(SidRangeSet::intersects(&a, &b));
    }

    #[test]
    fn intersects_matches_brute_force_over_small_position_universe() {
        let mut rng = Lcg(0xa11ce);
        for _ in 0..500 {
            let gen = |rng: &mut Lcg| -> SidRangeSet {
                let n = (rng.next() % 5) as usize;
                let ranges: Vec<(u64, u64)> = (0..n)
                    .map(|_| {
                        let lo = rng.next() % 64;
                        let hi = lo + rng.next() % 8;
                        (lo, hi)
                    })
                    .collect();
                SidRangeSet::from_ranges(&ranges)
            };
            let a = gen(&mut rng);
            let b = gen(&mut rng);
            let expected = (0..80u64).any(|x| position_covered(&a, x) && position_covered(&b, x));
            assert_eq!(SidRangeSet::intersects(&a, &b), expected, "{a:?} vs {b:?}");
            assert_eq!(
                SidRangeSet::intersects(&a, &b),
                !SidRangeSet::intersection(&a, &b).is_empty()
            );
        }
    }

    // --- contains_sid / contains_sids (B) ---

    #[test]
    fn contains_sid_is_true_for_an_input_sid_and_its_descendants() {
        let s = sid(10.0, 20.0, 8);
        let cover = SidRangeSet::from_sids(&[s]);
        assert!(cover.contains_sid(s));
        assert!(cover.contains_sid(sid(10.0, 20.0, 15)));
        assert!(cover.contains_sid(sid(10.0, 20.0, MAX_LEVEL)));
    }

    #[test]
    fn contains_sid_is_false_for_a_partially_covered_ancestor() {
        let s = sid(10.0, 20.0, 8);
        let cover = SidRangeSet::from_sids(&[s]);
        assert!(!cover.contains_sid(sid_parent(s)));
    }

    #[test]
    fn contains_sid_is_false_for_parent_when_only_first_child_is_covered() {
        let parent = sid(10.0, 20.0, 8);
        let first_child = stare_core::sid_children(parent)[0];
        let cover = SidRangeSet::from_sids(&[first_child]);
        assert!(!cover.contains_sid(parent));
        assert!(cover.contains_sid(first_child));
    }

    #[test]
    fn contains_sid_is_true_for_parent_of_a_complete_sibling_set() {
        let parent = sid(10.0, 20.0, 8);
        let cover = SidRangeSet::from_sids(&sid_children(parent));
        assert!(cover.contains_sid(parent));
    }

    #[test]
    fn contains_sid_is_false_for_a_sid_in_another_octant_and_for_empty_set() {
        let cover = SidRangeSet::from_sids(&[sid(45.0, 10.0, 5)]);
        assert!(!cover.contains_sid(sid(-45.0, 190.0, 5)));
        assert!(!SidRangeSet::empty().contains_sid(sid(45.0, 10.0, 5)));
    }

    #[test]
    fn contains_sid_agrees_with_set_difference_and_with_ancestry() {
        let mut rng = Lcg(0xc0ffee);
        for _ in 0..200 {
            let n = 1 + (rng.next() % 6) as usize;
            let inputs: Vec<Sid> = (0..n)
                .map(|_| {
                    let (lat, lon) = rng.latlon();
                    sid(lat, lon, rng.level(0, 12))
                })
                .collect();
            let cover = SidRangeSet::from_sids(&inputs);
            for _ in 0..20 {
                let (lat, lon) = rng.latlon();
                let probe = sid(lat, lon, rng.level(0, MAX_LEVEL));
                let by_difference =
                    SidRangeSet::difference(&SidRangeSet::from_sids(&[probe]), &cover).is_empty();
                assert_eq!(cover.contains_sid(probe), by_difference, "probe {probe:#x}");
                if inputs.iter().any(|&s| is_ancestor_or_self(s, probe)) {
                    assert!(
                        cover.contains_sid(probe),
                        "descendant probe {probe:#x} not contained"
                    );
                }
            }
        }
    }

    #[test]
    fn contains_sids_matches_elementwise_contains_sid() {
        let cover = SidRangeSet::from_sids(&[sid(10.0, 20.0, 8), sid(-45.0, 190.0, 5)]);
        let probes = [
            sid(10.0, 20.0, 12),
            sid(0.0, 0.0, 12),
            sid(-45.0, 190.0, 5),
            sid(-45.0, 190.0, 4),
        ];
        let expected: Vec<bool> = probes.iter().map(|&p| cover.contains_sid(p)).collect();
        assert_eq!(cover.contains_sids(&probes), expected);
        assert_eq!(expected, vec![true, false, true, false]);
        assert!(cover.contains_sids(&[]).is_empty());
    }

    // --- flat serialization (D) ---

    #[test]
    fn to_flat_interleaves_lo_and_hi() {
        let set = SidRangeSet::from_ranges(&[(1, 3), (10, 12)]);
        assert_eq!(set.to_flat(), vec![1, 3, 10, 12]);
        assert!(SidRangeSet::empty().to_flat().is_empty());
    }

    #[test]
    fn from_flat_round_trips_covers() {
        let mut rng = Lcg(0xf1a7);
        for _ in 0..100 {
            let n = (rng.next() % 8) as usize;
            let inputs: Vec<Sid> = (0..n)
                .map(|_| {
                    let (lat, lon) = rng.latlon();
                    sid(lat, lon, rng.level(0, 12))
                })
                .collect();
            let cover = SidRangeSet::from_sids(&inputs);
            assert_eq!(SidRangeSet::from_flat(&cover.to_flat()), Ok(cover));
        }
    }

    #[test]
    fn from_flat_rejects_odd_length() {
        assert_eq!(
            SidRangeSet::from_flat(&[1, 2, 3]),
            Err(FlatFormatError::OddLength(3))
        );
    }

    #[test]
    fn from_flat_rejects_inverted_pair() {
        assert_eq!(
            SidRangeSet::from_flat(&[1, 2, 9, 5]),
            Err(FlatFormatError::Inverted {
                index: 1,
                lo: 9,
                hi: 5,
            })
        );
    }

    #[test]
    fn from_flat_rejects_overlapping_unsorted_and_adjacent_pairs() {
        assert_eq!(
            SidRangeSet::from_flat(&[1, 5, 4, 8]),
            Err(FlatFormatError::NotCanonical { index: 1 })
        );
        assert_eq!(
            SidRangeSet::from_flat(&[10, 12, 1, 2]),
            Err(FlatFormatError::NotCanonical { index: 1 })
        );
        assert_eq!(
            SidRangeSet::from_flat(&[1, 2, 3, 4]),
            Err(FlatFormatError::NotCanonical { index: 1 })
        );
    }

    #[test]
    fn from_flat_accepts_canonical_input_and_empty_input() {
        assert_eq!(
            SidRangeSet::from_flat(&[1, 2, 4, 6]),
            Ok(SidRangeSet::from_ranges(&[(1, 2), (4, 6)]))
        );
        assert_eq!(SidRangeSet::from_flat(&[]), Ok(SidRangeSet::empty()));
        assert_eq!(
            SidRangeSet::from_flat(&[7, 7]),
            Ok(SidRangeSet::from_range(7, 7))
        );
    }
}
