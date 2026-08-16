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

/// Computes the set intersection of multiple SID collections.
///
/// Returns SIDs that appear in ALL input collections. If any input is empty,
/// the result is empty. Requires at least one collection to be provided.
///
/// # Arguments
/// * `sets` - Slice of SID collection slices to intersect (must be non-empty)
///
/// # Returns
/// * `Ok(Vec<Sid>)` - Sorted SIDs present in all inputs
/// * `Err(String)` - If `sets` is empty
///
/// # Complexity
/// O(n log n) where n is the size of the smallest input collection.
///
/// # Example
/// ```
/// use stare_index::aggregation::intersection;
/// let a = vec![1, 2, 3];
/// let b = vec![2, 3, 4];
/// let result = intersection(&[&a, &b]).unwrap();
/// assert_eq!(result, vec![2, 3]);
/// ```
pub fn intersection(sets: &[&[Sid]]) -> Result<Vec<Sid>, String> {
    if sets.is_empty() {
        return Err("intersection requires at least one set".to_string());
    }

    let mut result: BTreeSet<Sid> = sets[0].iter().cloned().collect();

    for set in &sets[1..] {
        let current: BTreeSet<Sid> = set.iter().cloned().collect();
        result = result
            .intersection(&current)
            .cloned()
            .collect();
    }

    Ok(result.into_iter().collect())
}

/// Computes the set difference (a - b): SIDs in `a` but not in `b`.
///
/// # Arguments
/// * `a` - The base set
/// * `b` - The set to subtract
///
/// # Returns
/// * `Vec<Sid>` - Sorted SIDs in `a` but not in `b`
///
/// # Complexity
/// O((|a| + |b|) log(|b|))
///
/// # Example
/// ```
/// use stare_index::aggregation::difference;
/// let a = vec![1, 2, 3];
/// let b = vec![2, 4];
/// let result = difference(&a, &b);
/// assert_eq!(result, vec![1, 3]);
/// ```
pub fn difference(a: &[Sid], b: &[Sid]) -> Vec<Sid> {
    let b_set: BTreeSet<Sid> = b.iter().cloned().collect();
    let mut result = BTreeSet::new();
    for &sid in a {
        if !b_set.contains(&sid) {
            result.insert(sid);
        }
    }
    result.into_iter().collect()
}
