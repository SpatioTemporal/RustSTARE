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
    for i in 0..n {
        let start = points[i];
        let end = points[(i + 1) % n];
        let cross = start.cross(&end);
        if cross.magnitude() < 1e-12 {
            return Err("degenerate edge: vertices too close".to_string());
        }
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
    if half_spaces
        .iter()
        .any(|h| points.iter().any(|p| h.normal.dot(p) < -1e-12))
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
}
