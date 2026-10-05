//! Name/position/geometry conversions: lat/lon → SID, SID → span, polygon → cover.

use numpy::{PyArray1, PyArray2, PyReadonlyArray1};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use rayon::prelude::*;
use stare_core::{from_latlon_to_sid, sid_span as core_sid_span, LatLon, Level, Sid, MAX_LEVEL};
use stare_geometry::{convex_boundary, ConvexPolygon};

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

/// SID of the level-`level` trixel containing each point. Coordinates must be finite,
/// lat in [-90, 90], lon in [-180, 360]; mask fill values before calling.
#[pyfunction]
pub fn latlon_to_sid<'py>(
    py: Python<'py>,
    lat: PyReadonlyArray1<'py, f64>,
    lon: PyReadonlyArray1<'py, f64>,
    level: u8,
) -> PyResult<Bound<'py, PyArray1<u64>>> {
    let (lat, lon) = (lat.as_slice()?, lon.as_slice()?);
    if lat.len() != lon.len() {
        return Err(PyValueError::new_err(format!(
            "lat has {} elements, lon has {}",
            lat.len(),
            lon.len()
        )));
    }
    if level > MAX_LEVEL {
        return Err(PyValueError::new_err(format!(
            "level {level} > MAX_LEVEL {MAX_LEVEL}"
        )));
    }
    if let Some(i) = (0..lat.len()).find(|&i| {
        !(lat[i].is_finite()
            && lon[i].is_finite()
            && (-90.0..=90.0).contains(&lat[i])
            && (-180.0..=360.0).contains(&lon[i]))
    }) {
        return Err(PyValueError::new_err(format!(
            "coordinate {i} is not a valid (lat, lon): ({}, {})",
            lat[i], lon[i]
        )));
    }
    let sids: Result<Vec<Sid>, String> = py.detach(|| {
        lat.par_iter()
            .zip(lon.par_iter())
            .map(|(&la, &lo)| from_latlon_to_sid(la, lo, level as Level))
            .collect()
    });
    let sids = sids.map_err(PyValueError::new_err)?;
    Ok(PyArray1::from_vec(py, sids))
}

/// Coalesced spans of every trixel at or above `level` touching the convex polygon.
#[pyfunction]
pub fn convex_cover<'py>(
    py: Python<'py>,
    lat: PyReadonlyArray1<'py, f64>,
    lon: PyReadonlyArray1<'py, f64>,
    level: u8,
) -> PyResult<Bound<'py, PyArray2<u64>>> {
    let (lat, lon) = (lat.as_slice()?, lon.as_slice()?);
    if lat.len() != lon.len() {
        return Err(PyValueError::new_err("lat and lon lengths differ"));
    }
    if level > MAX_LEVEL {
        return Err(PyValueError::new_err(format!(
            "level {level} > MAX_LEVEL {MAX_LEVEL}"
        )));
    }
    let vertices = lat
        .iter()
        .zip(lon)
        .map(|(&a, &o)| LatLon::new(a, o))
        .collect();
    let polygon = ConvexPolygon::new(vertices).map_err(PyValueError::new_err)?;
    let set = convex_boundary(&polygon, level as Level).map_err(PyValueError::new_err)?;
    flat_to_pairs(py, set.to_flat())
}
