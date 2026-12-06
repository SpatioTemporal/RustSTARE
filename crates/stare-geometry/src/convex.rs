// SPDX-License-Identifier: GPL-2.0-only
// Copyright (C) 2000 Peter Z. Kunszt, Alex S. Szalay, Aniruddha R. Thakar
// The Johns Hopkins University
// Copyright (C) 2026 Niklas Griessbaum
// Modified Rust implementation, 2026-12-05. See THIRD_PARTY_NOTICES.md.

//! `ConvexPolygon`, half-space constraint construction, and the public
//! `convex_interior`/`convex_boundary` coverage entry points.

use crate::geometry::{HalfSpace, Vec3};
use crate::htm;
use stare_core::{LatLon, Level, MAX_LEVEL};
use stare_ranges::SidRangeSet;

/// A convex polygon on a sphere, represented as lat/lon vertices in counter-clockwise order.
///
/// Vertices form an implicitly closed ring; do not repeat the first vertex as the last.
#[derive(Debug)]
pub struct ConvexPolygon {
    vertices: Vec<LatLon>,
}

impl ConvexPolygon {
    /// Requires at least 3 vertices; convexity and orientation are validated when covered.
    pub fn new(vertices: Vec<LatLon>) -> Result<Self, String> {
        if vertices.len() < 3 {
            return Err("polygon requires at least 3 vertices".to_string());
        }
        Ok(Self { vertices })
    }
}

/// The half-space constraints derived from a `ConvexPolygon`'s edges.
///
/// A trixel vertex is "inside" the polygon iff it satisfies every constraint.
#[derive(Debug)]
pub(crate) struct ConvexConstraints {
    pub(crate) half_spaces: Vec<HalfSpace>,
}

/// Builds one half-space constraint per polygon edge and validates the polygon.
///
/// Rejects degenerate edges (coincident/antipodal consecutive vertices), polygons
/// spanning more than a hemisphere (per spec section 5's operational definition:
/// not all vertices lie within one open hemisphere centered on their own mean
/// direction), and rings that are not convex in counter-clockwise order.
pub(crate) fn build_constraints(polygon: &ConvexPolygon) -> Result<ConvexConstraints, String> {
    let points: Vec<Vec3> = polygon
        .vertices
        .iter()
        .map(|&ll| Vec3::from_latlon(ll))
        .collect();
    let n = points.len();

    let mut half_spaces = Vec::with_capacity(n);
    let mut crosses = Vec::with_capacity(n);
    for i in 0..n {
        let start = points[i];
        let end = points[(i + 1) % n];
        let cross = start.cross(&end);
        if cross.magnitude() < 1e-12 {
            return Err("degenerate edge: vertices too close".to_string());
        }
        crosses.push(cross);
        half_spaces.push(HalfSpace {
            normal: cross.normalize(),
            sign: true,
        });
    }

    let mut mean = points[0];
    for &p in &points[1..] {
        mean = mean + p;
    }
    if mean.magnitude() < 1e-12 {
        return Err("polygon spans > 180°".to_string());
    }
    let mean = mean.normalize();
    if points.iter().any(|p| mean.dot(p) <= 0.0) {
        return Err("polygon spans > 180°".to_string());
    }

    // The half-space orientation is the CCW convention: a clockwise or
    // non-convex ring leaves some vertex outside some edge's half-space.
    //
    // Test the un-normalised triple product `cross.dot(p)` rather than
    // `normal.dot(p)`: normalising `cross` divides by its magnitude, which for
    // a short edge (|cross| on the order of the edge length) amplifies the
    // ~1e-16 absolute rounding error in the cross product into noise far
    // larger than a fixed tolerance on the *normalised* dot product can
    // absorb — e.g. a genuinely convex ~4e-5 rad edge can fail its own
    // vertex's half-space by ~1e-12 after normalisation. The triple product
    // of unit vectors is itself only accurate to a few ulp (~1e-16), so an
    // absolute tolerance on it is scale-independent.
    if crosses
        .iter()
        .any(|cross| points.iter().any(|p| cross.dot(p) < -1e-15))
    {
        return Err("polygon is not convex and counter-clockwise".to_string());
    }

    Ok(ConvexConstraints { half_spaces })
}

/// Returns the position spans of trixels fully contained within the polygon.
///
/// Intervals are `stare_core::sid_span` spans, never raw SIDs; coalescing is exact, so a
/// full sibling set appears as its parent's span.
///
/// Errors if the polygon has < 3 vertices, spans > 180°, is not convex and counter-clockwise,
/// or `target_level` > `MAX_LEVEL`.
pub fn convex_interior(
    polygon: &ConvexPolygon,
    target_level: Level,
) -> Result<SidRangeSet, String> {
    coverage(polygon, target_level, false)
}

/// Returns the position spans of all trixels intersecting or contained within the polygon.
///
/// Guarantees that the union of returned spans covers the full polygon area. Intervals are
/// `stare_core::sid_span` spans, never raw SIDs.
///
/// Errors if the polygon has < 3 vertices, spans > 180°, is not convex and counter-clockwise,
/// or `target_level` > `MAX_LEVEL`.
pub fn convex_boundary(
    polygon: &ConvexPolygon,
    target_level: Level,
) -> Result<SidRangeSet, String> {
    coverage(polygon, target_level, true)
}

fn coverage(
    polygon: &ConvexPolygon,
    target_level: Level,
    include_partial: bool,
) -> Result<SidRangeSet, String> {
    if target_level > MAX_LEVEL {
        return Err(format!(
            "level must be in [0, {MAX_LEVEL}], got {target_level}"
        ));
    }
    let constraints = build_constraints(polygon)?;
    let polygon_vertices: Vec<Vec3> = polygon
        .vertices
        .iter()
        .map(|&ll| Vec3::from_latlon(ll))
        .collect();
    Ok(htm::traverse(
        &polygon_vertices,
        &constraints,
        target_level,
        include_partial,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small_triangle() -> ConvexPolygon {
        ConvexPolygon::new(vec![
            LatLon::new(0.0, -1.0),
            LatLon::new(0.0, 1.0),
            LatLon::new(1.0, 0.0),
        ])
        .unwrap()
    }

    #[test]
    fn new_rejects_polygons_with_fewer_than_three_vertices() {
        let err =
            ConvexPolygon::new(vec![LatLon::new(0.0, 0.0), LatLon::new(1.0, 1.0)]).unwrap_err();
        assert!(err.contains("at least 3 vertices"));
    }

    #[test]
    fn build_constraints_rejects_duplicate_consecutive_vertices() {
        let p = ConvexPolygon::new(vec![
            LatLon::new(0.0, 0.0),
            LatLon::new(0.0, 0.0),
            LatLon::new(1.0, 1.0),
        ])
        .unwrap();
        let err = build_constraints(&p).unwrap_err();
        assert!(err.contains("degenerate edge"));
    }

    #[test]
    fn build_constraints_rejects_polygon_spanning_more_than_a_hemisphere() {
        // Vertices scattered so no common hemisphere contains all of them.
        let p = ConvexPolygon::new(vec![
            LatLon::new(0.0, 0.0),
            LatLon::new(0.0, 120.0),
            LatLon::new(0.0, -120.0),
        ])
        .unwrap();
        let err = build_constraints(&p).unwrap_err();
        assert!(err.contains("180"));
    }

    #[test]
    fn build_constraints_rejects_clockwise_ring() {
        let p = ConvexPolygon::new(vec![
            LatLon::new(0.0, -1.0),
            LatLon::new(1.0, 0.0),
            LatLon::new(0.0, 1.0),
        ])
        .unwrap();
        let err = build_constraints(&p).unwrap_err();
        assert!(err.contains("counter-clockwise"));
    }

    #[test]
    fn build_constraints_rejects_non_convex_ring() {
        // A CCW "arrowhead": the fourth vertex is pulled in past the chord.
        let p = ConvexPolygon::new(vec![
            LatLon::new(0.0, -2.0),
            LatLon::new(0.0, 2.0),
            LatLon::new(2.0, 0.0),
            LatLon::new(0.5, 0.0),
        ])
        .unwrap();
        let err = build_constraints(&p).unwrap_err();
        assert!(err.contains("convex"));
    }

    #[test]
    fn build_constraints_produces_one_half_space_per_edge() {
        let p = small_triangle();
        let constraints = build_constraints(&p).unwrap();
        assert_eq!(constraints.half_spaces.len(), 3);
    }

    #[test]
    fn convex_interior_errors_on_level_above_max() {
        let p = small_triangle();
        assert!(convex_interior(&p, MAX_LEVEL + 1).is_err());
    }

    #[test]
    fn convex_boundary_errors_on_level_above_max() {
        let p = small_triangle();
        assert!(convex_boundary(&p, MAX_LEVEL + 1).is_err());
    }

    #[test]
    fn convex_interior_is_subset_of_convex_boundary() {
        let p = small_triangle();
        let interior = convex_interior(&p, 8).unwrap();
        let boundary = convex_boundary(&p, 8).unwrap();
        assert_eq!(
            SidRangeSet::intersection(&interior, &boundary).intervals(),
            interior.intervals()
        );
    }

    #[test]
    fn convex_boundary_is_non_empty_for_a_valid_polygon() {
        let p = small_triangle();
        let boundary = convex_boundary(&p, 6).unwrap();
        assert!(!boundary.is_empty());
    }

    /// A regular `n`-gon centered at (`center_lat`, `center_lon`) (degrees) with angular
    /// circumradius `radius_rad`, CCW in this module's convention (lon as x, lat as y,
    /// standard increasing-angle CCW — see `small_triangle`'s accepted vertex order).
    fn regular_ngon(center_lat: f64, center_lon: f64, radius_rad: f64, n: usize) -> ConvexPolygon {
        let radius_deg = radius_rad.to_degrees();
        let vertices = (0..n)
            .map(|k| {
                let theta = std::f64::consts::TAU * (k as f64) / (n as f64);
                LatLon::new(
                    center_lat + radius_deg * theta.sin(),
                    center_lon + radius_deg * theta.cos(),
                )
            })
            .collect();
        ConvexPolygon::new(vertices).unwrap()
    }

    // dilated_hull_ring (virtualizarr-dggs) places a regular octagon of angular
    // circumradius delta/cos(pi/8) around each hull vertex; at dilation_level >= 16,
    // delta ~ 4.8e-5 rad, giving edges ~4e-5 rad long. A pre-fix build_constraints
    // normalised the edge cross product before comparing against a fixed -1e-12
    // tolerance, which amplified ~1e-16 rounding noise into ~1e-12 for edges this
    // short — enough to make a vertex spuriously fail its own edge's half-space.
    #[test]
    fn build_constraints_accepts_a_fine_regular_octagon_at_dilation_scale() {
        let p = regular_ngon(10.0, 20.0, 4.8e-5 / (std::f64::consts::PI / 8.0).cos(), 8);
        assert!(build_constraints(&p).is_ok());
    }

    #[test]
    fn build_constraints_accepts_a_microradian_scale_regular_octagon() {
        let p = regular_ngon(10.0, 20.0, 1e-6, 8);
        assert!(build_constraints(&p).is_ok());
    }

    #[test]
    fn build_constraints_rejects_the_fine_octagon_reversed_to_clockwise() {
        let p = regular_ngon(10.0, 20.0, 4.8e-5 / (std::f64::consts::PI / 8.0).cos(), 8);
        let mut reversed = p.vertices;
        reversed.reverse();
        let p = ConvexPolygon::new(reversed).unwrap();
        let err = build_constraints(&p).unwrap_err();
        assert!(err.contains("counter-clockwise"));
    }

    #[test]
    fn build_constraints_rejects_a_fine_chevron_with_a_reflex_vertex() {
        // Same shape as `build_constraints_rejects_non_convex_ring`'s arrowhead
        // (apex-to-reflex ratio 2 : 0.5), scaled so the reflex vertex is displaced
        // ~1.5e-3 rad inward from the chord — small enough to sit in the same
        // "fine input" regime as the octagon tests above, but orders of magnitude
        // larger than the ~1e-15 tolerance, so it must still be rejected.
        let m = 1e-3_f64.to_degrees();
        let p = ConvexPolygon::new(vec![
            LatLon::new(0.0, -2.0 * m),
            LatLon::new(0.0, 2.0 * m),
            LatLon::new(2.0 * m, 0.0),
            LatLon::new(0.5 * m, 0.0),
        ])
        .unwrap();
        let err = build_constraints(&p).unwrap_err();
        assert!(err.contains("convex"));
    }
}
