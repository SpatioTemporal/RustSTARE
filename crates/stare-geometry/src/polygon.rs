//! Great-circle polygon coverage by planar triangulation and convex boundaries.

use crate::{convex_boundary, ConvexPolygon, Vec3};
use stare_core::{LatLon, Level, MAX_LEVEL};
use stare_ranges::SidRangeSet;

#[derive(Clone, Copy)]
struct Point2 {
    x: f64,
    y: f64,
}

fn cross2(a: Point2, b: Point2, c: Point2) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn point_in_triangle(a: Point2, b: Point2, c: Point2, p: Point2) -> bool {
    let ab = cross2(a, b, p);
    let bc = cross2(b, c, p);
    let ca = cross2(c, a, p);
    let eps = 1e-12;
    (ab >= -eps && bc >= -eps && ca >= -eps)
        || (ab <= eps && bc <= eps && ca <= eps)
}

fn segments_intersect_properly(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    let ab_c = cross2(a, b, c);
    let ab_d = cross2(a, b, d);
    let cd_a = cross2(c, d, a);
    let cd_b = cross2(c, d, b);
    ab_c * ab_d < -1e-12 && cd_a * cd_b < -1e-12
}

fn ring_is_self_intersecting(ring: &[Point2]) -> bool {
    let n = ring.len();
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let c = ring[j];
            let d = ring[(j + 1) % n];
            if segments_intersect_properly(a, b, c, d) {
                return true;
            }
        }
    }
    false
}

fn signed_area(ring: &[Point2]) -> f64 {
    ring.iter()
        .enumerate()
        .map(|(i, p)| p.x * ring[(i + 1) % ring.len()].y - p.y * ring[(i + 1) % ring.len()].x)
        .sum::<f64>()
        / 2.0
}

fn ear_clip(
    mut ring: Vec<Point2>,
    mut indices: Vec<usize>,
) -> Result<Vec<(usize, usize, usize)>, String> {
    if signed_area(&ring).abs() < 1e-12 {
        return Err("polygon has no area".to_string());
    }

    let mut ccw = ring.clone();
    if signed_area(&ccw) < 0.0 {
        ccw.reverse();
        indices.reverse();
    }
    ring = ccw;

    let mut triangles = Vec::new();
    while ring.len() > 3 {
        let mut ear = None;
        for i in 0..ring.len() {
            let prev = ring[(i + ring.len() - 1) % ring.len()];
            let cur = ring[i];
            let next = ring[(i + 1) % ring.len()];
            let area = cross2(prev, cur, next);
            if area <= 1e-12 {
                continue;
            }
            let contains_vertex = ring.iter().enumerate().any(|(j, &p)| {
                j != i
                    && j != (i + ring.len() - 1) % ring.len()
                    && j != (i + 1) % ring.len()
                    && point_in_triangle(prev, cur, next, p)
            });
            if !contains_vertex {
                ear = Some(i);
                break;
            }
        }
        let i = ear.ok_or_else(|| "ear clipping found no ear".to_string())?;
        triangles.push((
            indices[(i + indices.len() - 1) % indices.len()],
            indices[i],
            indices[(i + 1) % indices.len()],
        ));
        ring.remove(i);
        indices.remove(i);
    }
    triangles.push((indices[0], indices[1], indices[2]));
    Ok(triangles)
}

/// Returns the position-span cover of trixels intersecting a simple spherical polygon.
pub fn polygon_boundary(
    vertices: &[LatLon],
    target_level: Level,
) -> Result<SidRangeSet, String> {
    if target_level > MAX_LEVEL {
        return Err(format!(
            "level must be in [0, {MAX_LEVEL}], got {target_level}"
        ));
    }
    if vertices.iter().any(|v| {
        !v.lat_degrees.is_finite()
            || !v.lon_degrees.is_finite()
            || v.lat_degrees < -90.0
            || v.lat_degrees > 90.0
            || v.lon_degrees < -180.0
            || v.lon_degrees > 360.0
    }) {
        return Err("polygon contains an invalid latitude or longitude".to_string());
    }

    let same_point = |p: Vec3, q: Vec3| {
        (q.x - p.x).abs() <= 1e-12 && (q.y - p.y).abs() <= 1e-12 && (q.z - p.z).abs() <= 1e-12
    };
    let mut distinct = Vec::<Vec3>::new();
    for &vertex in vertices {
        let p = Vec3::from_latlon(vertex);
        if !distinct.last().is_some_and(|&q| same_point(p, q)) {
            distinct.push(p);
        }
    }
    if distinct.len() >= 2 && same_point(distinct[0], distinct[distinct.len() - 1]) {
        distinct.pop();
    }
    if distinct.len() < 3 {
        return Err("polygon requires at least 3 distinct vertices".to_string());
    }
    for i in 0..distinct.len() {
        if distinct[i + 1..]
            .iter()
            .any(|&p| same_point(distinct[i], p))
        {
            return Err("polygon ring has a repeated non-adjacent vertex".to_string());
        }
    }

    let mut mean = distinct[0];
    for &p in &distinct[1..] {
        mean = mean + p;
    }
    if mean.magnitude() < 1e-12 {
        return Err("polygon spans > 180 degrees".to_string());
    }
    let mean = mean.normalize();
    if distinct.iter().any(|p| mean.dot(p) <= 1e-12) {
        return Err("polygon spans > 180 degrees".to_string());
    }

    let z = Vec3::new(0.0, 0.0, 1.0);
    let mut ex = z.cross(&mean);
    if ex.magnitude() < 1e-12 {
        ex = Vec3::new(0.0, 1.0, 0.0).cross(&mean);
    }
    ex = ex.normalize();
    let ey = mean.cross(&ex).normalize();

    let projected: Vec<Point2> = distinct
        .iter()
        .map(|p| {
            let denom = mean.dot(p);
            Point2 {
                x: ex.dot(p) / denom,
                y: ey.dot(p) / denom,
            }
        })
        .collect();

    let mut projected_clean = Vec::<Point2>::new();
    for &point in &projected {
        if let (Some(&prev), Some(prev_prev)) =
            (projected_clean.last(), projected_clean.iter().rev().nth(1).copied())
        {
            if cross2(prev_prev, prev, point).abs() <= 1e-12 {
                projected_clean.pop();
            }
        }
        projected_clean.push(point);
    }
    while projected_clean.len() >= 3 {
        let n = projected_clean.len();
        let area = cross2(
            projected_clean[n - 1],
            projected_clean[0],
            projected_clean[1],
        );
        if area.abs() <= 1e-12 {
            projected_clean.remove(0);
        } else {
            break;
        }
    }

    if ring_is_self_intersecting(&projected_clean) {
        return Err("polygon ring self-intersects".to_string());
    }

    let clean_indices: Vec<usize> = projected_clean
        .iter()
        .map(|p| {
            projected
                .iter()
                .position(|q| (q.x - p.x).abs() <= 1e-12 && (q.y - p.y).abs() <= 1e-12)
                .unwrap()
        })
        .collect();
    let triangles = ear_clip(projected_clean, clean_indices)?;
    let mut union = SidRangeSet::empty();
    for (ia, ib, ic) in triangles {
        let original = [distinct[ia], distinct[ib], distinct[ic]];
        let vertices = original
            .iter()
            .map(|p| {
                let lat = p.z.asin().to_degrees();
                let lon = p.y.atan2(p.x).to_degrees();
                LatLon::new(lat, lon)
            })
            .collect();
        let triangle = ConvexPolygon::new(vertices)
            .map_err(|e| format!("triangle could not form convex polygon: {e}"))?;
        let piece = convex_boundary(&triangle, target_level)?;
        union = SidRangeSet::union(&union, &piece);
    }

    Ok(union)
}
