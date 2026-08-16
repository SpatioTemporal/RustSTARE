//! SID set operations for region aggregation.
//!
//! This module provides set operations (union, intersection, difference) over STARE Spatial Index
//! (SID) collections. All operations return sorted, deduplicated output.

use std::collections::BTreeSet;
use crate::Sid;

/// Sorts and removes duplicate SIDs from a collection.
///
/// Useful for post-processing multiple region conversions or normalizing
/// SID collections before downstream operations.
///
/// # Arguments
/// * `sids` - Slice of SIDs (may contain duplicates, in any order)
///
/// # Returns
/// * `Vec<Sid>` - Sorted, deduplicated SIDs
///
/// # Example
/// ```
/// use stare_index::aggregation::deduplicate_and_sort;
/// let input = vec![3, 1, 2, 1, 3];
/// let output = deduplicate_and_sort(&input);
/// assert_eq!(output, vec![1, 2, 3]);
/// ```
pub fn deduplicate_and_sort(sids: &[Sid]) -> Vec<Sid> {
    let set: BTreeSet<_> = sids.iter().cloned().collect();
    set.into_iter().collect()
}

/// Computes the set union of multiple SID collections.
///
/// Returns a deduplicated, sorted vector containing all SIDs present in any input.
/// Empty inputs are tolerated; a fully empty result returns an empty vector.
///
/// # Arguments
/// * `sets` - Slice of SID collection slices to union
///
/// # Returns
/// * `Vec<Sid>` - Sorted, deduplicated union of all input SIDs
///
/// # Complexity
/// O(n log n) where n is the total number of SIDs across all inputs.
///
/// # Example
/// ```
/// use stare_index::aggregation::union;
/// let a = vec![1, 2, 3];
/// let b = vec![2, 3, 4];
/// let result = union(&[&a, &b]);
/// assert_eq!(result, vec![1, 2, 3, 4]);
/// ```
pub fn union(sets: &[&[Sid]]) -> Vec<Sid> {
    let mut combined = BTreeSet::new();
    for set in sets {
        for &sid in *set {
            combined.insert(sid);
        }
    }
    combined.into_iter().collect()
}
