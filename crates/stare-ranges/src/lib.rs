use stare_core::Sid;

/// A sorted, non-overlapping list of (lo, hi) inclusive SID intervals.
///
/// Analogous to HtmRange in the C++ reference; the canonical type for spatial set operations.
pub struct SidRangeSet(Vec<(Sid, Sid)>);

impl SidRangeSet {
    /// Collapses a flat slice of SIDs into sorted, non-overlapping intervals.
    ///
    /// Adjacent SIDs (differing by 1) are merged into a single interval.
    pub fn from_sids(sids: &[Sid]) -> Self {
        if sids.is_empty() {
            return Self(Vec::new());
        }
        let mut sorted = sids.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        let mut intervals: Vec<(Sid, Sid)> = Vec::new();
        let mut lo = sorted[0];
        let mut hi = sorted[0];
        for &sid in &sorted[1..] {
            if sid == hi + 1 {
                hi = sid;
            } else {
                intervals.push((lo, hi));
                lo = sid;
                hi = sid;
            }
        }
        intervals.push((lo, hi));
        Self(intervals)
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

    /// Builds a single canonical interval directly, without materializing every SID in between.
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

    /// Sorts and merges a list of (lo, hi) ranges in O(n log n), without expanding any range
    /// into individual SIDs.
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_sids_empty_produces_empty() {
        assert!(SidRangeSet::from_sids(&[]).is_empty());
    }

    #[test]
    fn empty_produces_no_intervals() {
        assert!(SidRangeSet::empty().is_empty());
        assert_eq!(SidRangeSet::empty().intervals(), &[]);
    }

    #[test]
    fn from_range_single_interval_is_returned_unchanged() {
        assert_eq!(SidRangeSet::from_range(10, 20).intervals(), &[(10, 20)]);
    }

    #[test]
    fn from_range_single_point_produces_singleton_interval() {
        assert_eq!(SidRangeSet::from_range(5, 5).intervals(), &[(5, 5)]);
    }

    #[test]
    fn from_range_inverted_bounds_produce_empty_set() {
        assert!(SidRangeSet::from_range(20, 10).is_empty());
    }

    #[test]
    fn from_ranges_merges_overlapping_and_adjacent_pairs() {
        let set = SidRangeSet::from_ranges(&[(10, 20), (21, 25), (1, 5)]);
        assert_eq!(set.intervals(), &[(1, 5), (10, 25)]);
    }

    #[test]
    fn from_ranges_empty_input_produces_empty_set() {
        assert!(SidRangeSet::from_ranges(&[]).is_empty());
    }

    #[test]
    fn from_sids_single_produces_one_interval() {
        assert_eq!(SidRangeSet::from_sids(&[42]).intervals(), &[(42, 42)]);
    }

    #[test]
    fn from_sids_adjacent_sids_merge_into_one_interval() {
        assert_eq!(
            SidRangeSet::from_sids(&[10, 11, 12]).intervals(),
            &[(10, 12)]
        );
    }

    #[test]
    fn from_sids_non_adjacent_produce_separate_intervals() {
        assert_eq!(
            SidRangeSet::from_sids(&[1, 2, 5, 6, 7]).intervals(),
            &[(1, 2), (5, 7)]
        );
    }

    #[test]
    fn from_sids_unsorted_input_is_handled() {
        assert_eq!(
            SidRangeSet::from_sids(&[5, 1, 3, 2]).intervals(),
            &[(1, 3), (5, 5)]
        );
    }

    #[test]
    fn union_disjoint_ranges_concatenates_them() {
        let a = SidRangeSet::from_sids(&[1, 2]);
        let b = SidRangeSet::from_sids(&[5, 6]);
        assert_eq!(SidRangeSet::union(&a, &b).intervals(), &[(1, 2), (5, 6)]);
    }

    #[test]
    fn union_overlapping_ranges_merges_them() {
        let a = SidRangeSet::from_sids(&[1, 2, 3]);
        let b = SidRangeSet::from_sids(&[2, 3, 4]);
        assert_eq!(SidRangeSet::union(&a, &b).intervals(), &[(1, 4)]);
    }

    #[test]
    fn union_adjacent_intervals_merge() {
        let a = SidRangeSet::from_sids(&[1, 2]);
        let b = SidRangeSet::from_sids(&[3, 4]);
        assert_eq!(SidRangeSet::union(&a, &b).intervals(), &[(1, 4)]);
    }

    #[test]
    fn intersection_overlapping_ranges() {
        let a = SidRangeSet::from_sids(&[1, 2, 3, 4]);
        let b = SidRangeSet::from_sids(&[3, 4, 5]);
        assert_eq!(SidRangeSet::intersection(&a, &b).intervals(), &[(3, 4)]);
    }

    #[test]
    fn intersection_disjoint_ranges_is_empty() {
        let a = SidRangeSet::from_sids(&[1, 2]);
        let b = SidRangeSet::from_sids(&[5, 6]);
        assert!(SidRangeSet::intersection(&a, &b).is_empty());
    }

    #[test]
    fn difference_removes_overlap() {
        let a = SidRangeSet::from_sids(&[1, 2, 3, 4, 5]);
        let b = SidRangeSet::from_sids(&[3, 4]);
        assert_eq!(
            SidRangeSet::difference(&a, &b).intervals(),
            &[(1, 2), (5, 5)]
        );
    }

    #[test]
    fn difference_no_overlap_returns_a_unchanged() {
        let a = SidRangeSet::from_sids(&[1, 2, 3]);
        let b = SidRangeSet::from_sids(&[10, 11]);
        assert_eq!(SidRangeSet::difference(&a, &b).intervals(), &[(1, 3)]);
    }

    #[test]
    fn difference_full_overlap_returns_empty() {
        let a = SidRangeSet::from_sids(&[1, 2, 3]);
        let b = SidRangeSet::from_sids(&[1, 2, 3]);
        assert!(SidRangeSet::difference(&a, &b).is_empty());
    }
}
