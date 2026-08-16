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
