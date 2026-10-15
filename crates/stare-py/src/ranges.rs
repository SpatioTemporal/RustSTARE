//! Interval operations exposed for use as the consumer's test oracle.

use numpy::{PyArray1, PyArray2, PyReadonlyArray1, PyReadonlyArray2};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use stare_ranges::SidRangeSet;

use crate::{check_levels, flat_to_pairs};

fn pairs_to_vec(a: &PyReadonlyArray2<'_, u64>) -> PyResult<Vec<(u64, u64)>> {
    let arr = a.as_array();
    if arr.ncols() != 2 {
        return Err(PyValueError::new_err(format!(
            "expected shape (n, 2), got {:?}",
            arr.shape()
        )));
    }
    Ok(arr.rows().into_iter().map(|r| (r[0], r[1])).collect())
}

fn canonical_set(a: &PyReadonlyArray2<'_, u64>) -> PyResult<SidRangeSet> {
    let flat: Vec<u64> = pairs_to_vec(a)?
        .into_iter()
        .flat_map(|(lo, hi)| [lo, hi])
        .collect();
    SidRangeSet::from_flat(&flat).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Coalesced span cover of SIDs at any mix of levels.
#[pyfunction]
pub fn cover_from_sids<'py>(
    py: Python<'py>,
    sids: PyReadonlyArray1<'py, u64>,
) -> PyResult<Bound<'py, PyArray2<u64>>> {
    let sids = sids.as_slice()?;
    check_levels(sids)?;
    flat_to_pairs(py, SidRangeSet::from_sids(sids).to_flat())
}

/// Canonical form of raw (unsorted, overlapping, adjacent) position spans.
#[pyfunction]
pub fn coalesce<'py>(
    py: Python<'py>,
    spans: PyReadonlyArray2<'py, u64>,
) -> PyResult<Bound<'py, PyArray2<u64>>> {
    let pairs = pairs_to_vec(&spans)?;
    if let Some((lo, hi)) = pairs.iter().find(|(lo, hi)| lo > hi) {
        return Err(PyValueError::new_err(format!(
            "inverted span ({lo:#x}, {hi:#x})"
        )));
    }
    flat_to_pairs(py, SidRangeSet::from_ranges(&pairs).to_flat())
}

/// Does any interval of `a` overlap any interval of `b`? Both must be canonical.
#[pyfunction]
pub fn intersects(a: PyReadonlyArray2<'_, u64>, b: PyReadonlyArray2<'_, u64>) -> PyResult<bool> {
    Ok(SidRangeSet::intersects(
        &canonical_set(&a)?,
        &canonical_set(&b)?,
    ))
}

/// Element-wise: is the SID's whole span inside one interval of `cover`?
#[pyfunction]
pub fn contains_sids<'py>(
    py: Python<'py>,
    cover: PyReadonlyArray2<'py, u64>,
    sids: PyReadonlyArray1<'py, u64>,
) -> PyResult<Bound<'py, PyArray1<bool>>> {
    let set = canonical_set(&cover)?;
    let sids = sids.as_slice()?;
    check_levels(sids)?;
    Ok(PyArray1::from_vec(py, set.contains_sids(sids)))
}
