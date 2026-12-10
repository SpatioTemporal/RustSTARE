// SPDX-License-Identifier: GPL-2.0-only
// Copyright (C) 2000 Peter Z. Kunszt, Alex S. Szalay, Aniruddha R. Thakar
// The Johns Hopkins University
// Copyright (C) 2019 Rilee Systems Technologies LLC
// Copyright (C) 2026 Niklas Griessbaum
// Modified Rust implementation, 2026-12-05. See THIRD_PARTY_NOTICES.md.

use crate::{LatLon, Level, Sid, MAX_LEVEL};

const CONTAINMENT_EPSILON: f64 = 5.0e-19;
const ROTATION_ANGLE: f64 = std::f64::consts::FRAC_PI_4 - 12.0e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Vec3 {
    x: f64,
    y: f64,
    z: f64,
}

impl Vec3 {
    fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    fn from_latlon(lat: f64, lon: f64) -> Self {
        let latitude = lat.to_radians();
        let longitude = lon.to_radians();
        Self::new(
            latitude.cos() * longitude.cos(),
            latitude.cos() * longitude.sin(),
            latitude.sin(),
        )
    }

    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    fn magnitude(self) -> f64 {
        self.dot(self).sqrt()
    }

    fn normalize(self) -> Self {
        let magnitude = self.magnitude();
        Self::new(self.x / magnitude, self.y / magnitude, self.z / magnitude)
    }

    fn to_latlon(self) -> LatLon {
        let unit = self.normalize();
        let latitude = unit.z.asin();
        let latitude_cosine = latitude.cos();
        let longitude = if latitude_cosine.abs() > CONTAINMENT_EPSILON {
            if unit.y.abs() > CONTAINMENT_EPSILON {
                let cosine = (unit.x / latitude_cosine).clamp(-1.0, 1.0);
                let angle = cosine.acos().to_degrees();
                if unit.y < 0.0 {
                    360.0 - angle
                } else {
                    angle
                }
            } else if unit.x < 0.0 {
                180.0
            } else {
                0.0
            }
        } else {
            0.0
        };
        LatLon::new(latitude.to_degrees(), longitude)
    }
}

impl std::ops::Add for Vec3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl std::ops::Sub for Vec3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl std::ops::Mul<f64> for Vec3 {
    type Output = Self;

    fn mul(self, scalar: f64) -> Self {
        Self::new(self.x * scalar, self.y * scalar, self.z * scalar)
    }
}

fn rotate(vector: Vec3, axis: Vec3, angle: f64) -> Vec3 {
    let sin = angle.sin();
    let cos = angle.cos();
    vector * cos + axis.cross(vector) * sin + axis * (axis.dot(vector) * (1.0 - cos))
}

fn root_trixels() -> [(Vec3, Vec3, Vec3); 8] {
    let axis = Vec3::new(0.5, 0.5, 0.0).normalize();
    let x = rotate(Vec3::new(1.0, 0.0, 0.0), axis, ROTATION_ANGLE).normalize();
    let y = rotate(Vec3::new(0.0, 1.0, 0.0), axis, ROTATION_ANGLE).normalize();
    let z = rotate(Vec3::new(0.0, 0.0, 1.0), axis, ROTATION_ANGLE).normalize();
    let neg = |value: Vec3| Vec3::new(-value.x, -value.y, -value.z);

    [
        (x, neg(z), y),
        (y, neg(z), neg(x)),
        (neg(x), neg(z), neg(y)),
        (neg(y), neg(z), x),
        (x, z, neg(y)),
        (neg(y), z, neg(x)),
        (neg(x), z, y),
        (y, z, x),
    ]
}

fn subdivide((v0, v1, v2): (Vec3, Vec3, Vec3)) -> [(Vec3, Vec3, Vec3); 4] {
    let w0 = (v1 + v2).normalize();
    let w1 = (v0 + v2).normalize();
    let w2 = (v0 + v1).normalize();
    [(v0, w2, w1), (v1, w0, w2), (v2, w1, w0), (w0, w1, w2)]
}

fn root_sid(index: usize) -> Sid {
    let hemisphere = (index / 4) as Sid;
    let chunk = (index % 4) as Sid;
    (hemisphere << 61) | (chunk << 59) | 1
}

fn root_index_from_sid(sid: Sid) -> usize {
    let hemisphere = ((sid >> 61) & 1) as usize;
    let chunk = ((sid >> 59) & 0b11) as usize;
    hemisphere * 4 + chunk
}

fn edge_quality(point: Vec3, trixel: (Vec3, Vec3, Vec3)) -> f64 {
    let (v0, v1, v2) = trixel;
    v0.cross(v1)
        .dot(point)
        .min(v1.cross(v2).dot(point))
        .min(v2.cross(v0).dot(point))
}

fn contains(point: Vec3, trixel: (Vec3, Vec3, Vec3)) -> bool {
    edge_quality(point, trixel) >= -CONTAINMENT_EPSILON
}

fn contains_barycentric(point: Vec3, trixel: (Vec3, Vec3, Vec3)) -> bool {
    let (a, b, c) = trixel;
    let v0 = b - a;
    let v1 = c - a;
    let v2 = point - a;
    let d00 = v0.dot(v0);
    let d01 = v0.dot(v1);
    let d11 = v1.dot(v1);
    let d20 = v2.dot(v0);
    let d21 = v2.dot(v1);
    let inverse_denominator = 1.0 / (d00 * d11 - d01 * d01);
    let v = (d11 * d20 - d01 * d21) * inverse_denominator;
    let w = (d00 * d21 - d01 * d20) * inverse_denominator;
    let u = 1.0 - v - w;
    (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) && (0.0..=1.0).contains(&w)
}

fn select_trixel(point: Vec3, candidates: &[(Vec3, Vec3, Vec3)]) -> usize {
    if let Some(index) = candidates
        .iter()
        .position(|&trixel| contains(point, trixel))
    {
        return index;
    }

    if let Some(index) = candidates
        .iter()
        .position(|&trixel| contains_barycentric(point, trixel))
    {
        return index;
    }

    candidates
        .iter()
        .enumerate()
        .map(|(index, &trixel)| (index, edge_quality(point, trixel)))
        .max_by(|left, right| {
            left.1
                .total_cmp(&right.1)
                .then_with(|| right.0.cmp(&left.0))
        })
        .map(|(index, _)| index)
        .expect("HTM candidate list must not be empty")
}

pub(crate) fn native_sid_from_latlon(lat: f64, lon: f64, level: Level) -> Result<Sid, String> {
    if level > MAX_LEVEL {
        return Err(format!("level must be in [0, {MAX_LEVEL}], got {level}"));
    }

    let point = Vec3::from_latlon(lat, lon).normalize();
    let roots = root_trixels();
    let root_index = select_trixel(point, &roots);
    let mut trixel = roots[root_index];
    let mut sid = root_sid(root_index) & !0x1f;

    for path_level in 2..=MAX_LEVEL as u32 + 1 {
        let children = subdivide(trixel);
        let child_index = select_trixel(point, &children);
        let bit = 61 - 2 * path_level;
        sid |= (child_index as Sid) << bit;
        trixel = children[child_index];
    }

    Ok(sid | level as Sid)
}

/// The three corners of the trixel that `sid` names at its own level, as (lat, lon) in degrees,
/// in the counter-clockwise order of the HTM subdivision.
pub(crate) fn native_vertices_from_sid(sid: Sid) -> [LatLon; 3] {
    let level = (sid & 0x1f) as u32;
    let mut trixel = root_trixels()[root_index_from_sid(sid)];

    for path_level in 2..=level + 1 {
        let bit = 61 - 2 * path_level;
        let child_index = ((sid >> bit) & 0b11) as usize;
        trixel = subdivide(trixel)[child_index];
    }

    [trixel.0.to_latlon(), trixel.1.to_latlon(), trixel.2.to_latlon()]
}

pub(crate) fn native_latlon_from_sid(sid: Sid) -> LatLon {
    let mut trixel = root_trixels()[root_index_from_sid(sid)];

    for path_level in 2..=MAX_LEVEL as u32 + 1 {
        let bit = 61 - 2 * path_level;
        let child_index = ((sid >> bit) & 0b11) as usize;
        trixel = subdivide(trixel)[child_index];
    }

    let center = (trixel.0 + trixel.1 + trixel.2).normalize();
    center.to_latlon()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1.0e-12;

    fn close(left: f64, right: f64) -> bool {
        (left - right).abs() <= EPSILON
    }

    #[test]
    fn vertices_of_a_sid_contain_its_centre_and_follow_its_level() {
        for level in [0u32, 4, 10, 20] {
            let sid = native_sid_from_latlon(34.0, -120.0, level as Level).unwrap();
            let [a, b, c] = native_vertices_from_sid(sid);
            let trixel = (
                Vec3::from_latlon(a.lat_degrees, a.lon_degrees).normalize(),
                Vec3::from_latlon(b.lat_degrees, b.lon_degrees).normalize(),
                Vec3::from_latlon(c.lat_degrees, c.lon_degrees).normalize(),
            );
            let centre = native_latlon_from_sid(sid);
            let p = Vec3::from_latlon(centre.lat_degrees, centre.lon_degrees).normalize();
            assert!(contains(p, trixel), "level {level}: centre outside its own trixel");
            // Each level halves the edge; the level-0 edge is 90 degrees.
            let edge = trixel.0.dot(trixel.1).clamp(-1.0, 1.0).acos().to_degrees();
            let expected = 90.0 / 2f64.powi(level as i32);
            assert!((edge / expected - 1.0).abs() < 0.6, "level {level}: edge {edge} vs ~{expected}");
        }
    }

    #[test]
    fn latlon_unit_vectors_match_cardinal_axes() {
        let prime = Vec3::from_latlon(0.0, 0.0);
        let east = Vec3::from_latlon(0.0, 90.0);
        let north = Vec3::from_latlon(90.0, 0.0);

        assert!(close(prime.x, 1.0) && close(prime.y, 0.0) && close(prime.z, 0.0));
        assert!(close(east.x, 0.0) && close(east.y, 1.0) && close(east.z, 0.0));
        assert!(close(north.x, 0.0) && close(north.y, 0.0) && close(north.z, 1.0));
    }

    #[test]
    fn rotated_roots_are_unit_ccw_triangles() {
        for (v0, v1, v2) in root_trixels() {
            assert!(close(v0.magnitude(), 1.0));
            assert!(close(v1.magnitude(), 1.0));
            assert!(close(v2.magnitude(), 1.0));
            let center = (v0 + v1 + v2).normalize();
            assert!(v0.cross(v1).dot(center) >= -CONTAINMENT_EPSILON);
            assert!(v1.cross(v2).dot(center) >= -CONTAINMENT_EPSILON);
            assert!(v2.cross(v0).dot(center) >= -CONTAINMENT_EPSILON);
        }
    }

    #[test]
    fn subdividing_a_root_produces_four_unit_trixels() {
        for child in subdivide(root_trixels()[0]) {
            for vertex in [child.0, child.1, child.2] {
                assert!(close(vertex.magnitude(), 1.0));
            }
        }
    }

    #[test]
    fn root_sid_prefixes_match_stare_layout() {
        assert_eq!(root_sid(0), 1);
        assert_eq!(root_sid(3), (3_u64 << 59) | 1);
        assert_eq!(root_sid(4), (1_u64 << 61) | 1);
        assert_eq!(root_sid(7), (1_u64 << 61) | (3_u64 << 59) | 1);
    }
}
