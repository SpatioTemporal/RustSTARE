//! Name/position/geometry conversions: lat/lon → SID, SID → span, polygon → cover.

use numpy::{PyArray1, PyArray2, PyArrayMethods, PyReadonlyArray1};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use rayon::prelude::*;
use stare_core::{from_latlon_to_sid, sid_level, sid_span as core_sid_span, sid_to_vertices, LatLon, Level, Sid, MAX_LEVEL};
use stare_geometry::{convex_boundary, polygon_boundary, ConvexPolygon};

use crate::{check_levels, flat_to_pairs};

/// Fails with ValueError unless lat and lon have equal length and every pair is finite with
/// lat in [-90, 90], lon in [-180, 360], so no non-finite value reaches the geometry.
fn check_coords(lat: &[f64], lon: &[f64]) -> PyResult<()> {
    if lat.len() != lon.len() {
        return Err(PyValueError::new_err(format!(
            "lat has {} elements, lon has {}",
            lat.len(),
            lon.len()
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
    Ok(())
}

/// Fails with ValueError if `level` exceeds `MAX_LEVEL`.
fn check_level(level: u8) -> PyResult<()> {
    if level > MAX_LEVEL {
        return Err(PyValueError::new_err(format!(
            "level {level} > MAX_LEVEL {MAX_LEVEL}"
        )));
    }
    Ok(())
}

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
    check_coords(lat, lon)?;
    check_level(level)?;
    let sids: Result<Vec<Sid>, String> = py.detach(|| {
        lat.par_iter()
            .zip(lon.par_iter())
            .map(|(&la, &lo)| from_latlon_to_sid(la, lo, level as Level))
            .collect()
    });
    let sids = sids.map_err(PyValueError::new_err)?;
    Ok(PyArray1::from_vec(py, sids))
}

/// Coalesced spans of every level-`level` trixel touching the polygon. Vertices must form a
/// convex, counter-clockwise ring (first vertex not repeated) spanning at most a hemisphere.
#[pyfunction]
pub fn convex_cover<'py>(
    py: Python<'py>,
    lat: PyReadonlyArray1<'py, f64>,
    lon: PyReadonlyArray1<'py, f64>,
    level: u8,
) -> PyResult<Bound<'py, PyArray2<u64>>> {
    let (lat, lon) = (lat.as_slice()?, lon.as_slice()?);
    check_coords(lat, lon)?;
    check_level(level)?;
    let vertices = lat
        .iter()
        .zip(lon)
        .map(|(&a, &o)| LatLon::new(a, o))
        .collect();
    let polygon = ConvexPolygon::new(vertices).map_err(PyValueError::new_err)?;
    let set = convex_boundary(&polygon, level as Level).map_err(PyValueError::new_err)?;
    flat_to_pairs(py, set.to_flat())
}

/// Coalesced spans of every level-`level` trixel touching a simple spherical polygon.
#[pyfunction]
pub fn polygon_cover<'py>(
    py: Python<'py>,
    lat: PyReadonlyArray1<'py, f64>,
    lon: PyReadonlyArray1<'py, f64>,
    level: u8,
) -> PyResult<Bound<'py, PyArray2<u64>>> {
    let (lat, lon) = (lat.as_slice()?, lon.as_slice()?);
    check_coords(lat, lon)?;
    check_level(level)?;
    let vertices = lat
        .iter()
        .zip(lon)
        .map(|(&a, &o)| LatLon::new(a, o))
        .collect::<Vec<_>>();
    let set = polygon_boundary(&vertices, level as Level).map_err(PyValueError::new_err)?;
    flat_to_pairs(py, set.to_flat())
}


/// Level of each SID (its low five bits), as a `(n,)` uint8 array.
#[pyfunction]
pub fn sid_levels<'py>(py: Python<'py>, sids: PyReadonlyArray1<'py, u64>) -> PyResult<Bound<'py, PyArray1<u8>>> {
    let levels: Vec<u8> = sids.as_slice()?.iter().map(|&s| sid_level(s) as u8).collect();
    Ok(PyArray1::from_vec(py, levels))
}

/// Corners of the trixel each SID names at its own level: `(n, 3, 2)` array of (lat, lon) in degrees,
/// counter-clockwise. Used to draw covers as the triangles they are.
#[pyfunction]
pub fn sid_vertices<'py>(py: Python<'py>, sids: PyReadonlyArray1<'py, u64>) -> PyResult<Bound<'py, PyArray2<f64>>> {
    let sids = sids.as_slice()?;
    let mut flat = Vec::with_capacity(sids.len() * 6);
    for &s in sids {
        for v in sid_to_vertices(s) {
            flat.push(v.lat_degrees);
            flat.push(v.lon_degrees);
        }
    }
    let n = sids.len() * 3;
    PyArray1::from_vec(py, flat).reshape([n, 2])
}
