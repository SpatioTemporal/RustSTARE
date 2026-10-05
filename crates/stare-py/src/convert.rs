//! Name/position/geometry conversions: lat/lon → SID, SID → span, polygon → cover.

use numpy::{PyArray2, PyReadonlyArray1};
use pyo3::prelude::*;
use stare_core::sid_span as core_sid_span;

use crate::{check_levels, flat_to_pairs};

/// Inclusive position span of each SID, as a `(n, 2)` array.
#[pyfunction]
pub fn sid_span<'py>(
    py: Python<'py>,
    sids: PyReadonlyArray1<'py, u64>,
) -> PyResult<Bound<'py, PyArray2<u64>>> {
    let sids = sids.as_slice()?;
    check_levels(sids)?;
    let mut flat = Vec::with_capacity(sids.len() * 2);
    for &s in sids {
        let (lo, hi) = core_sid_span(s);
        flat.push(lo);
        flat.push(hi);
    }
    flat_to_pairs(py, flat)
}
