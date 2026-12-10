//! numpy-facing bindings for RustSTARE. Wraps public functions only; adds no capability.

use numpy::{PyArray1, PyArray2, PyArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use stare_core::{sid_level, Sid, MAX_LEVEL};

mod convert;
mod ranges;

/// Reshapes `[lo0, hi0, lo1, hi1, …]` into a `(n, 2)` uint64 array.
pub(crate) fn flat_to_pairs<'py>(
    py: Python<'py>,
    flat: Vec<u64>,
) -> PyResult<Bound<'py, PyArray2<u64>>> {
    let n = flat.len() / 2;
    PyArray1::from_vec(py, flat).reshape([n, 2])
}

/// Fails with ValueError if any SID has bits 63:62 set or a level above `MAX_LEVEL`, so
/// the core functions' assertions never fire across the FFI boundary.
pub(crate) fn check_levels(sids: &[Sid]) -> PyResult<()> {
    if let Some(bad) = sids.iter().find(|&&s| s >> 62 != 0) {
        return Err(PyValueError::new_err(format!(
            "SID {bad:#x} has bits 63:62 set"
        )));
    }
    if let Some(bad) = sids.iter().find(|&&s| sid_level(s) > MAX_LEVEL) {
        return Err(PyValueError::new_err(format!(
            "SID {bad:#x} has level {} > MAX_LEVEL {MAX_LEVEL}",
            sid_level(*bad)
        )));
    }
    Ok(())
}

#[pymodule]
fn ruststare(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(convert::sid_span, m)?)?;
    m.add_function(wrap_pyfunction!(convert::latlon_to_sid, m)?)?;
    m.add_function(wrap_pyfunction!(convert::convex_cover, m)?)?;
    m.add_function(wrap_pyfunction!(convert::polygon_cover, m)?)?;
    m.add_function(wrap_pyfunction!(convert::sid_levels, m)?)?;
    m.add_function(wrap_pyfunction!(convert::sid_vertices, m)?)?;
    m.add_function(wrap_pyfunction!(ranges::cover_from_sids, m)?)?;
    m.add_function(wrap_pyfunction!(ranges::coalesce, m)?)?;
    m.add_function(wrap_pyfunction!(ranges::intersects, m)?)?;
    m.add_function(wrap_pyfunction!(ranges::contains_sids, m)?)?;
    m.add("MAX_LEVEL", MAX_LEVEL)?;
    Ok(())
}
