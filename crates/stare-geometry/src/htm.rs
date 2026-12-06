// SPDX-License-Identifier: GPL-2.0-only
// Copyright (C) 2000 Peter Z. Kunszt, Alex S. Szalay, Aniruddha R. Thakar
// The Johns Hopkins University
// Copyright (C) 2026 Niklas Griessbaum
// Modified Rust implementation, 2026-12-05. See THIRD_PARTY_NOTICES.md.

//! Trixel classification (`Mark`) and recursive HTM tree traversal.
//!
//! Mirrors the C++ reference `RangeConvex::testTrixel`/`testNode`/`testTriangle`:
//! a trixel is `Full` if all 3 vertices satisfy every half-space constraint,
//! `Reject` if provably disjoint from the polygon, and `Partial` otherwise.
//! `Full` trixels stop recursion and emit their own position span (`sid_span`), so coarse
//! trixels appear as single wide intervals;
//! `Partial` trixels recurse until `target_level`, where they are only kept
//! if boundary (not just interior) coverage was requested.

use crate::convex::ConvexConstraints;
use crate::geometry::{
    great_circle_segments_intersect, point_in_spherical_triangle, root_trixels, Vec3,
};
use stare_core::{sid_children, sid_level, sid_span, Level, Sid};
use stare_ranges::SidRangeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    Full,
    Reject,
    Partial,
}

/// Classifies a trixel against the polygon's half-space constraints.
///
/// `vsum` (how many of the 3 trixel vertices satisfy every constraint) drives
/// the fast paths: 3 -> `Full`, 1 or 2 -> `Partial`. For `vsum == 0` neither
/// `Full` nor `Reject` can be assumed from vertices alone — the trixel may
/// still swallow the whole (smaller) polygon, or the polygon may cross a
/// trixel edge without either shape containing a vertex of the other. Those
/// two cases are checked explicitly before falling back to `Reject`.
pub(crate) fn classify_trixel(
    trixel: (Vec3, Vec3, Vec3),
    polygon_vertices: &[Vec3],
    constraints: &ConvexConstraints,
) -> Mark {
    let (t0, t1, t2) = trixel;
    let vsum = [t0, t1, t2]
        .iter()
        .filter(|v| constraints.half_spaces.iter().all(|hs| hs.contains(v)))
        .count();

    match vsum {
        3 => Mark::Full,
        1 | 2 => Mark::Partial,
        _ => {
            if polygon_vertices
                .iter()
                .any(|&pv| point_in_spherical_triangle(pv, trixel))
            {
                return Mark::Partial;
            }
            let trixel_edges = [(t0, t1), (t1, t2), (t2, t0)];
            let n = polygon_vertices.len();
            for i in 0..n {
                let pa = polygon_vertices[i];
                let pb = polygon_vertices[(i + 1) % n];
                for &(ta, tb) in &trixel_edges {
                    if great_circle_segments_intersect(ta, tb, pa, pb) {
                        return Mark::Partial;
                    }
                }
            }
            Mark::Reject
        }
    }
}

/// Returns the 8 HTM root SIDs at level 0 (the 3-bit face field), in the same
/// S0..S3, N0..N3 order as `geometry::root_trixels`.
fn root_sids() -> [Sid; 8] {
    let mut out = [0u64; 8];
    let mut idx = 0;
    for hemi in 0..2u64 {
        for chunk in 0..4u64 {
            out[idx] = (hemi << 61) | (chunk << 59);
            idx += 1;
        }
    }
    out
}

/// Recursively classifies `sid` (and, if `Partial`, its children) against the
/// polygon, appending `Full` trixels (always) and `Partial` trixels (only at
/// `target_level`, and only if `include_partial`) to `out`.
///
/// Appends rather than returning a set so the caller coalesces once; merging
/// per child would be quadratic in the number of emitted ranges.
fn collect_node_ranges(
    sid: Sid,
    vertices: (Vec3, Vec3, Vec3),
    target_level: Level,
    polygon_vertices: &[Vec3],
    constraints: &ConvexConstraints,
    include_partial: bool,
    out: &mut Vec<(Sid, Sid)>,
) {
    let level = sid_level(sid);
    let mark = classify_trixel(vertices, polygon_vertices, constraints);

    match mark {
        Mark::Reject => {}
        Mark::Full => {
            // FULL always stops recursion (regardless of level); the trixel's own span
            // already covers every descendant, so no expansion to target_level is needed.
            out.push(sid_span(sid));
        }
        Mark::Partial => {
            if level >= target_level {
                // Leaf level reached while still partial: include iff boundary requested.
                if include_partial {
                    out.push(sid_span(sid));
                }
            } else {
                // NOTE: do not "collect and return early" here even though PARTIAL
                // is a match for `include_partial` — only leaf-level or FULL
                // trixels are ever included directly; PARTIAL above target_level
                // always recurses into children (matches the C++ reference's
                // `testTrixel`, which only calls `saveTrixel` at FULL or at a
                // leaf node, never at an interior PARTIAL node).
                let (v0, v1, v2) = vertices;
                let w0 = (v1 + v2).normalize();
                let w1 = (v0 + v2).normalize();
                let w2 = (v0 + v1).normalize();
                let child_vertices = [(v0, w2, w1), (v1, w0, w2), (v2, w1, w0), (w0, w1, w2)];
                let children = sid_children(sid);
                for i in 0..4 {
                    collect_node_ranges(
                        children[i],
                        child_vertices[i],
                        target_level,
                        polygon_vertices,
                        constraints,
                        include_partial,
                        out,
                    );
                }
            }
        }
    }
}

/// Traverses all 8 HTM root trixels, returning the union of matching coverage.
pub(crate) fn traverse(
    polygon_vertices: &[Vec3],
    constraints: &ConvexConstraints,
    target_level: Level,
    include_partial: bool,
) -> SidRangeSet {
    let roots = root_sids();
    let trixels = root_trixels();
    let mut ranges: Vec<(Sid, Sid)> = Vec::new();
    for i in 0..8 {
        collect_node_ranges(
            roots[i],
            trixels[i],
            target_level,
            polygon_vertices,
            constraints,
            include_partial,
            &mut ranges,
        );
    }
    SidRangeSet::from_ranges(&ranges)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::HalfSpace;

    fn triangle_constraints(vertices: &[Vec3]) -> ConvexConstraints {
        let n = vertices.len();
        let half_spaces = (0..n)
            .map(|i| {
                let a = vertices[i];
                let b = vertices[(i + 1) % n];
                HalfSpace {
                    normal: a.cross(&b).normalize(),
                    sign: true,
                }
            })
            .collect();
        ConvexConstraints { half_spaces }
    }

    /// A CCW triangle strictly inside `tri`, small enough that none of `tri`'s
    /// own vertices fall within it.
    fn shrunk_triangle(tri: (Vec3, Vec3, Vec3)) -> Vec<Vec3> {
        let (t0, t1, t2) = tri;
        let c = (t0 + t1 + t2).normalize();
        [t0, t1, t2]
            .iter()
            .map(|&t| (t + c + c + c).normalize())
            .collect()
    }

    #[test]
    fn root_sids_match_root_trixels_geometry_for_each_face() {
        // Cross-check that root_sids()[i] (a real SID at level 0) actually
        // classifies as inside root_trixels()[i] (its matching geometric
        // triangle), using a point derived directly from the SID via
        // stare-core — this validates the S0..N3 ordering and child-index
        // convention line up between stare-core's bit layout and this crate's
        // rotated vertex table.
        let roots = root_sids();
        let trixels = root_trixels();
        for i in 0..8 {
            let ll = stare_core::sid_to_latlon(roots[i]).unwrap();
            let p = Vec3::from_latlon(ll);
            assert!(
                point_in_spherical_triangle(p, trixels[i]),
                "root {i}: representative point not inside matching root trixel"
            );
            // And it must not also fall inside a different root's trixel
            // (sanity check against a systematic off-by-one in face order).
            for (j, trixel) in trixels.iter().enumerate() {
                if j != i {
                    assert!(
                        !point_in_spherical_triangle(p, *trixel),
                        "root {i}'s point unexpectedly also inside root {j}'s trixel"
                    );
                }
            }
        }
    }

    #[test]
    fn classify_trixel_returns_full_when_all_trixel_vertices_inside_polygon() {
        // A tiny trixel-like triangle fully inside a large polygon covering
        // most of a root face.
        let big_polygon = vec![
            Vec3::from_latlon(stare_core::LatLon::new(-40.0, -40.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-40.0, 40.0)),
            Vec3::from_latlon(stare_core::LatLon::new(40.0, 0.0)),
        ];
        let constraints = triangle_constraints(&big_polygon);
        let tiny = (
            Vec3::from_latlon(stare_core::LatLon::new(-1.0, -1.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-1.0, 1.0)),
            Vec3::from_latlon(stare_core::LatLon::new(1.0, 0.0)),
        );
        assert_eq!(
            classify_trixel(tiny, &big_polygon, &constraints),
            Mark::Full
        );
    }

    #[test]
    fn classify_trixel_returns_reject_when_disjoint() {
        let polygon = vec![
            Vec3::from_latlon(stare_core::LatLon::new(-1.0, -1.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-1.0, 1.0)),
            Vec3::from_latlon(stare_core::LatLon::new(1.0, 0.0)),
        ];
        let constraints = triangle_constraints(&polygon);
        // A trixel on the opposite side of the sphere.
        let far = (
            Vec3::from_latlon(stare_core::LatLon::new(-60.0, 90.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-60.0, 120.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-40.0, 105.0)),
        );
        assert_eq!(classify_trixel(far, &polygon, &constraints), Mark::Reject);
    }

    #[test]
    fn classify_trixel_returns_partial_when_exactly_two_vertices_inside() {
        // Regression test for the spec's break-on-first-failure bug: this case
        // must NOT be misreported as REJECT.
        let polygon = vec![
            Vec3::from_latlon(stare_core::LatLon::new(-5.0, -5.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-5.0, 5.0)),
            Vec3::from_latlon(stare_core::LatLon::new(5.0, 0.0)),
        ];
        let constraints = triangle_constraints(&polygon);
        // A trixel with 2 vertices inside the polygon and 1 far outside.
        let straddling = (
            Vec3::from_latlon(stare_core::LatLon::new(-2.0, -2.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-2.0, 2.0)),
            Vec3::from_latlon(stare_core::LatLon::new(50.0, 0.0)),
        );
        assert_eq!(
            classify_trixel(straddling, &polygon, &constraints),
            Mark::Partial
        );
    }

    #[test]
    fn classify_trixel_returns_partial_when_polygon_is_swallowed_by_trixel() {
        // vsum == 0 (no trixel vertex is inside the tiny polygon) but a
        // polygon vertex is inside the (much larger) trixel.
        let tiny_polygon = vec![
            Vec3::from_latlon(stare_core::LatLon::new(-1.0, -1.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-1.0, 1.0)),
            Vec3::from_latlon(stare_core::LatLon::new(1.0, 0.0)),
        ];
        let constraints = triangle_constraints(&tiny_polygon);
        let huge_trixel = (
            Vec3::from_latlon(stare_core::LatLon::new(-40.0, -40.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-40.0, 40.0)),
            Vec3::from_latlon(stare_core::LatLon::new(40.0, 0.0)),
        );
        assert_eq!(
            classify_trixel(huge_trixel, &tiny_polygon, &constraints),
            Mark::Partial
        );
    }

    #[test]
    fn traverse_with_include_partial_false_only_returns_full_trixels() {
        let polygon = vec![
            Vec3::from_latlon(stare_core::LatLon::new(-20.0, -20.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-20.0, 20.0)),
            Vec3::from_latlon(stare_core::LatLon::new(20.0, 0.0)),
        ];
        let constraints = triangle_constraints(&polygon);
        let interior = traverse(&polygon, &constraints, 4, false);
        let boundary = traverse(&polygon, &constraints, 4, true);
        assert_eq!(
            SidRangeSet::intersection(&interior, &boundary).intervals(),
            interior.intervals()
        );
    }

    #[test]
    fn collect_node_ranges_at_max_level_emits_the_leaf_instead_of_subdividing() {
        // `sid_children` panics at MAX_LEVEL, so this leaf guard is the only
        // thing keeping traversal off it. `sid` and `vertices` are independent
        // inputs here, so a coarse trixel carrying a MAX_LEVEL level field
        // exercises the guard without a level-27 traversal.
        let trixel = root_trixels()[0];
        let polygon = shrunk_triangle(trixel);
        let constraints = triangle_constraints(&polygon);
        assert_eq!(
            classify_trixel(trixel, &polygon, &constraints),
            Mark::Partial
        );

        let sid = (root_sids()[0] & !0x1Fu64) | stare_core::MAX_LEVEL as Sid;
        let mut boundary = Vec::new();
        collect_node_ranges(
            sid,
            trixel,
            stare_core::MAX_LEVEL,
            &polygon,
            &constraints,
            true,
            &mut boundary,
        );
        assert_eq!(boundary, vec![sid_span(sid)]);

        let mut interior = Vec::new();
        collect_node_ranges(
            sid,
            trixel,
            stare_core::MAX_LEVEL,
            &polygon,
            &constraints,
            false,
            &mut interior,
        );
        assert!(interior.is_empty());
    }

    #[test]
    fn traverse_emits_position_spans_not_level_tagged_sids() {
        let polygon = vec![
            Vec3::from_latlon(stare_core::LatLon::new(-20.0, -20.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-20.0, 20.0)),
            Vec3::from_latlon(stare_core::LatLon::new(20.0, 0.0)),
        ];
        let constraints = triangle_constraints(&polygon);
        for include_partial in [false, true] {
            let cover = traverse(&polygon, &constraints, 5, include_partial);
            assert!(!cover.is_empty());
            for &(lo, hi) in cover.intervals() {
                assert_eq!(
                    stare_core::sid_level(lo),
                    0,
                    "lo {lo:#x} is not a span start"
                );
                assert_eq!(
                    stare_core::sid_level(hi),
                    31,
                    "hi {hi:#x} is not a span end"
                );
            }
        }
    }

    #[test]
    fn collect_node_ranges_emits_ascending_disjoint_ranges() {
        // Measured, not assumed: depth-first traversal visits roots and
        // children in ascending SID order, so the emitted ranges need only be
        // coalesced, never sorted or merged pairwise.
        let big = vec![
            Vec3::from_latlon(stare_core::LatLon::new(-20.0, -20.0)),
            Vec3::from_latlon(stare_core::LatLon::new(-20.0, 20.0)),
            Vec3::from_latlon(stare_core::LatLon::new(20.0, 0.0)),
        ];
        let near_pole = vec![
            Vec3::from_latlon(stare_core::LatLon::new(80.0, 0.0)),
            Vec3::from_latlon(stare_core::LatLon::new(80.0, 120.0)),
            Vec3::from_latlon(stare_core::LatLon::new(80.0, 240.0)),
        ];
        let tiny = shrunk_triangle(root_trixels()[5]);

        for polygon in [&big, &near_pole, &tiny] {
            let constraints = triangle_constraints(polygon);
            for target_level in 1..=6 {
                for include_partial in [false, true] {
                    let roots = root_sids();
                    let trixels = root_trixels();
                    let mut ranges: Vec<(Sid, Sid)> = Vec::new();
                    for i in 0..8 {
                        collect_node_ranges(
                            roots[i],
                            trixels[i],
                            target_level,
                            polygon,
                            &constraints,
                            include_partial,
                            &mut ranges,
                        );
                    }
                    for &(lo, hi) in &ranges {
                        assert!(lo <= hi, "emitted inverted range ({lo}, {hi})");
                    }
                    for pair in ranges.windows(2) {
                        assert!(
                            pair[0].1 < pair[1].0,
                            "level {target_level}: emitted {:?} before {:?}",
                            pair[0],
                            pair[1]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn traverse_result_is_non_empty_for_a_polygon_covering_a_full_root_octant() {
        // A polygon covering essentially all of root trixel S0.
        let (v0, v1, v2) = root_trixels()[0];
        let shrink = |v: Vec3, centroid: Vec3| (v + centroid).normalize();
        let centroid = (v0 + v1 + v2).normalize();
        // Slightly shrink towards the centroid to keep the polygon safely inside
        // one hemisphere (avoids the >180 degenerate check).
        let big_triangle = [
            shrink(v0, centroid),
            shrink(v1, centroid),
            shrink(v2, centroid),
        ];
        let constraints = triangle_constraints(&big_triangle);
        let result = traverse(&big_triangle, &constraints, 3, true);
        assert!(!result.is_empty());
    }
}
