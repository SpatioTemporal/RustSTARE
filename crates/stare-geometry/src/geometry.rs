// SPDX-License-Identifier: GPL-2.0-only
// Copyright (C) 2000 Peter Z. Kunszt, Alex S. Szalay, Aniruddha R. Thakar
// The Johns Hopkins University
// Copyright (C) 2019 Rilee Systems Technologies LLC
// Copyright (C) 2026 Niklas Griessbaum
// Modified Rust implementation, 2026-12-05. See THIRD_PARTY_NOTICES.md.

//! Vec3 math, half-space representation, and the rotated HTM root trixel table.
//!
//! Mirrors the geometry used by the C++ reference: `STARE::STARE()`'s
//! `rotate_root_octahedron` for the root vertex table, and
//! `SpatialIndex::init`'s root-triangle assembly for face ordering.

use stare_core::LatLon;

/// A point (or direction) on the unit sphere in Cartesian coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Converts a lat/lon (degrees) to a unit vector on the sphere.
    pub fn from_latlon(latlon: LatLon) -> Self {
        let lat = latlon.lat_degrees.to_radians();
        let lon = latlon.lon_degrees.to_radians();
        Self {
            x: lat.cos() * lon.cos(),
            y: lat.cos() * lon.sin(),
            z: lat.sin(),
        }
    }

    pub fn dot(&self, other: &Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(&self, other: &Vec3) -> Vec3 {
        Vec3::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn magnitude(&self) -> f64 {
        self.dot(self).sqrt()
    }

    /// Scales `self` to unit length.
    ///
    /// Debug-asserts the input isn't near-zero; degenerate input is a caller bug
    /// (e.g. coincident polygon vertices), not a runtime condition to recover from.
    pub fn normalize(&self) -> Vec3 {
        let mag = self.magnitude();
        debug_assert!(mag > 1e-15, "cannot normalize a near-zero vector");
        Vec3::new(self.x / mag, self.y / mag, self.z / mag)
    }
}

impl std::ops::Add for Vec3 {
    type Output = Vec3;
    fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl std::ops::Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl std::ops::Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

/// A half-space constraint from one polygon edge: points with
/// `dot(normal) >= 0` are "inside" when `sign` is true.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HalfSpace {
    pub(crate) normal: Vec3,
    pub(crate) sign: bool,
}

impl HalfSpace {
    pub(crate) fn contains(&self, v: &Vec3) -> bool {
        (v.dot(&self.normal) >= 0.0) == self.sign
    }
}

/// Rotates `v` by `theta` radians around unit axis `axis` (Rodrigues' rotation formula).
fn rotate(v: Vec3, axis: Vec3, theta: f64) -> Vec3 {
    let (sin_t, cos_t) = theta.sin_cos();
    let term1 = Vec3::new(v.x * cos_t, v.y * cos_t, v.z * cos_t);
    let cross = axis.cross(&v);
    let term2 = Vec3::new(cross.x * sin_t, cross.y * sin_t, cross.z * sin_t);
    let scale = axis.dot(&v) * (1.0 - cos_t);
    let term3 = Vec3::new(axis.x * scale, axis.y * scale, axis.z * scale);
    term1 + term2 + term3
}

/// Returns the 8 HTM root trixels (S0..S3, N0..N3, in that order), each a CCW
/// `(v0, v1, v2)` triple.
///
/// Applies the same root-octahedron rotation as the C++ reference
/// (`STARE::STARE()`'s `rotate_root_octahedron`: axis `(1,1,0)/sqrt(2)`,
/// `theta = pi/4 - 12e-9`) — using axis-aligned vertices would classify
/// polygons against the wrong trixel boundaries.
pub(crate) fn root_trixels() -> [(Vec3, Vec3, Vec3); 8] {
    let axis = Vec3::new(0.5, 0.5, 0.0).normalize();
    let theta = std::f64::consts::FRAC_PI_4 - 12.0e-9;
    let body_xhat = rotate(Vec3::new(1.0, 0.0, 0.0), axis, theta);
    let body_yhat = rotate(Vec3::new(0.0, 1.0, 0.0), axis, theta);
    let body_zhat = rotate(Vec3::new(0.0, 0.0, 1.0), axis, theta);

    let v0 = body_zhat;
    let v1 = body_xhat;
    let v2 = body_yhat;
    let v3 = -body_xhat;
    let v4 = -body_yhat;
    let v5 = -body_zhat;

    [
        (v1, v5, v2), // S0
        (v2, v5, v3), // S1
        (v3, v5, v4), // S2
        (v4, v5, v1), // S3
        (v1, v0, v4), // N0
        (v4, v0, v3), // N1
        (v3, v0, v2), // N2
        (v2, v0, v1), // N3
    ]
}

/// Tests whether `p` lies inside (or on the boundary of) the spherical
/// triangle `tri`, using the "same side of every edge great-circle as the
/// opposite vertex" test.
pub(crate) fn point_in_spherical_triangle(p: Vec3, tri: (Vec3, Vec3, Vec3)) -> bool {
    let (a, b, c) = tri;
    let edges = [(a, b, c), (b, c, a), (c, a, b)];
    edges.iter().all(|&(e0, e1, opposite)| {
        let normal = e0.cross(&e1);
        let reference = opposite.dot(&normal);
        let candidate = p.dot(&normal);
        // Same sign (or on the great circle itself) as the opposite vertex.
        reference == 0.0 || candidate * reference >= 0.0
    })
}

/// Tests whether `p`, assumed to lie on the great circle with normal `normal`,
/// falls on the arc running from `a0` to `a1`. Valid for arcs shorter than 180°.
fn point_on_arc(p: Vec3, a0: Vec3, a1: Vec3, normal: Vec3) -> bool {
    a0.cross(&p).dot(&normal) >= 0.0 && p.cross(&a1).dot(&normal) >= 0.0
}

/// Tests whether great-circle arc `(a0, a1)` crosses great-circle arc `(b0, b1)`.
///
/// The planar "endpoints straddle the other segment's plane" test is necessary
/// but not sufficient on a sphere: two great circles meet at a pair of
/// antipodal points and the straddle test holds at either, so an arc on the far
/// side of the sphere would otherwise report a false intersection.
pub(crate) fn great_circle_segments_intersect(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> bool {
    let normal_a = a0.cross(&a1);
    let normal_b = b0.cross(&b1);

    let side = |normal: Vec3, v: Vec3| normal.dot(&v);

    let b0_side = side(normal_a, b0);
    let b1_side = side(normal_a, b1);
    let a0_side = side(normal_b, a0);
    let a1_side = side(normal_b, a1);

    if b0_side * b1_side > 0.0 || a0_side * a1_side > 0.0 {
        return false;
    }

    let line = normal_a.cross(&normal_b);
    if line.magnitude() < 1e-15 {
        // Coincident or degenerate great circles: no isolated crossing point.
        return false;
    }
    let forward = line.normalize();
    let backward = Vec3::new(-forward.x, -forward.y, -forward.z);

    (point_on_arc(forward, a0, a1, normal_a) && point_on_arc(forward, b0, b1, normal_b))
        || (point_on_arc(backward, a0, a1, normal_a) && point_on_arc(backward, b0, b1, normal_b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_of_orthogonal_unit_vectors_has_unit_magnitude() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        let y = Vec3::new(0.0, 1.0, 0.0);
        let z = x.cross(&y);
        assert!((z.magnitude() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn dot_of_orthogonal_unit_vectors_is_zero() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        let y = Vec3::new(0.0, 1.0, 0.0);
        assert!(x.dot(&y).abs() < 1e-15);
    }

    #[test]
    fn normalize_scales_to_unit_length() {
        let v = Vec3::new(3.0, 4.0, 0.0).normalize();
        assert!((v.magnitude() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn from_latlon_round_trips_to_correct_octant_signs() {
        // North pole -> +z. Equator/prime meridian -> +x. 90E equator -> +y.
        let north_pole = Vec3::from_latlon(LatLon::new(90.0, 0.0));
        assert!(north_pole.z > 0.99);

        let prime_equator = Vec3::from_latlon(LatLon::new(0.0, 0.0));
        assert!(prime_equator.x > 0.99);

        let east_equator = Vec3::from_latlon(LatLon::new(0.0, 90.0));
        assert!(east_equator.y > 0.99);
    }

    #[test]
    fn root_trixels_are_all_unit_vectors() {
        for (v0, v1, v2) in root_trixels() {
            for v in [v0, v1, v2] {
                assert!((v.magnitude() - 1.0).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn root_trixels_are_ccw_oriented_outward_facing_triangles() {
        for (v0, v1, v2) in root_trixels() {
            let centroid = v0 + v1 + v2;
            let normal = (v1 - v0).cross(&(v2 - v0));
            assert!(
                normal.dot(&centroid) > 0.0,
                "expected outward-facing (CCW) triangle, got inward-facing"
            );
        }
    }

    #[test]
    fn root_trixels_share_edges_with_adjacent_faces_in_same_hemisphere() {
        // S0=(v1,v5,v2), S1=(v2,v5,v3): S0's v2 edge-partner should equal S1's v2.
        let roots = root_trixels();
        let (s0_v0, _s0_v1, s0_v2) = roots[0];
        let (s1_v0, _s1_v1, _s1_v2) = roots[1];
        assert_eq!(s0_v2, s1_v0);
        // All 4 south faces share the south pole vertex v5 as their middle vertex.
        let south_pole_candidates: Vec<Vec3> = roots[0..4].iter().map(|&(_, v1, _)| v1).collect();
        for v in &south_pole_candidates[1..] {
            assert_eq!(*v, south_pole_candidates[0]);
        }
        let _ = s0_v0;
    }

    #[test]
    fn point_in_spherical_triangle_is_true_for_centroid() {
        let (v0, v1, v2) = root_trixels()[0];
        let centroid = (v0 + v1 + v2).normalize();
        assert!(point_in_spherical_triangle(centroid, (v0, v1, v2)));
    }

    #[test]
    fn point_in_spherical_triangle_is_false_for_antipodal_point() {
        let (v0, v1, v2) = root_trixels()[0];
        let centroid = (v0 + v1 + v2).normalize();
        let antipode = -centroid;
        assert!(!point_in_spherical_triangle(antipode, (v0, v1, v2)));
    }

    #[test]
    fn great_circle_segments_intersect_is_false_for_antipodal_arcs() {
        // Two short arcs on opposite sides of the sphere. Their great circles do
        // cross, so each arc's endpoints straddle the other's plane, but the
        // crossings are both far away — the arcs themselves never meet.
        let ll = |lat: f64, lon: f64| Vec3::from_latlon(LatLon::new(lat, lon));
        let a0 = ll(-2.0, 179.0);
        let a1 = ll(2.0, 179.0);
        let b0 = ll(0.0, 177.0);
        let b1 = ll(0.0, 181.0);
        assert!(
            great_circle_segments_intersect(a0, a1, b0, b1),
            "control: these arcs really do cross"
        );

        let c0 = ll(-2.0, -1.0);
        let c1 = ll(2.0, -1.0);
        assert!(
            !great_circle_segments_intersect(c0, c1, b0, b1),
            "arc antipodal to the crossing region must not report an intersection"
        );
    }

    #[test]
    fn great_circle_segments_intersect_detects_crossing_arcs() {
        // Two arcs crossing near the equator/prime-meridian region.
        let a0 = Vec3::from_latlon(LatLon::new(-10.0, 0.0));
        let a1 = Vec3::from_latlon(LatLon::new(10.0, 0.0));
        let b0 = Vec3::from_latlon(LatLon::new(0.0, -10.0));
        let b1 = Vec3::from_latlon(LatLon::new(0.0, 10.0));
        assert!(great_circle_segments_intersect(a0, a1, b0, b1));
    }

    #[test]
    fn great_circle_segments_intersect_is_false_for_disjoint_arcs() {
        let a0 = Vec3::from_latlon(LatLon::new(10.0, 0.0));
        let a1 = Vec3::from_latlon(LatLon::new(20.0, 0.0));
        let b0 = Vec3::from_latlon(LatLon::new(-20.0, 90.0));
        let b1 = Vec3::from_latlon(LatLon::new(-10.0, 90.0));
        assert!(!great_circle_segments_intersect(a0, a1, b0, b1));
    }
}
