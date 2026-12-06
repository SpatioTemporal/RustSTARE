//! Semantic properties for non-convex spherical polygon coverage.

use stare_core::{from_latlon_to_sid, LatLon, MAX_LEVEL};
use stare_geometry::{convex_boundary, polygon_boundary, ConvexPolygon};
use stare_ranges::SidRangeSet;

fn l_shape() -> Vec<LatLon> {
    vec![
        LatLon::new(0.0, 0.0),
        LatLon::new(0.0, 4.0),
        LatLon::new(1.0, 4.0),
        LatLon::new(1.0, 1.0),
        LatLon::new(3.0, 1.0),
        LatLon::new(3.0, 0.0),
    ]
}

fn covers(cover: &SidRangeSet, sid: u64) -> bool {
    cover
        .intervals()
        .iter()
        .any(|&(lo, hi)| lo <= sid && sid <= hi)
}

#[test]
fn l_shape_boundary_contains_inside_points_and_excludes_the_notch() {
    let vertices = l_shape();
    let cover = polygon_boundary(&vertices, 10).unwrap();

    for lat in [0.25, 0.75, 2.0, 2.5] {
        for lon in [0.25, 0.75, 3.25] {
            let sid = from_latlon_to_sid(lat, lon, MAX_LEVEL).unwrap();
            if lat < 1.0 || lon < 1.0 {
                assert!(
                    covers(&cover, sid),
                    "inside point ({lat}, {lon}) was not covered"
                );
            }
        }
    }

    let notch = from_latlon_to_sid(2.0, 2.0, MAX_LEVEL).unwrap();
    assert!(!covers(&cover, notch), "L-shape notch was covered");
}

fn regular_square() -> Vec<LatLon> {
    vec![
        LatLon::new(30.0, -120.0),
        LatLon::new(30.0, -110.0),
        LatLon::new(40.0, -110.0),
        LatLon::new(40.0, -120.0),
    ]
}

#[test]
fn clockwise_polygon_matches_its_reverse() {
    let forward = regular_square();
    let mut reverse = forward.clone();
    reverse.reverse();
    for level in [4, 6, 8, 10] {
        assert_eq!(
            polygon_boundary(&forward, level).unwrap(),
            polygon_boundary(&reverse, level).unwrap()
        );
    }
}

#[test]
fn convex_parity_is_exact_for_levels_four_through_ten() {
    let triangle = vec![
        LatLon::new(30.0, -120.0),
        LatLon::new(30.0, -110.0),
        LatLon::new(40.0, -115.0),
    ];
    let dodecagon: Vec<_> = (0..12)
        .map(|i| {
            let angle = std::f64::consts::TAU * i as f64 / 12.0;
            LatLon::new(35.0 + 3.0 * angle.sin(), -115.0 + 3.0 * angle.cos())
        })
        .collect();
    for level in 4..=10 {
        for vertices in [&triangle, &regular_square(), &dodecagon] {
            let polygon = ConvexPolygon::new(vertices.clone()).unwrap();
            assert_eq!(
                polygon_boundary(vertices, level).unwrap(),
                convex_boundary(&polygon, level).unwrap()
            );
        }
    }
}

#[test]
fn polygon_rejects_non_adjacent_repeated_vertices() {
    let ring = regular_square();
    let expected = polygon_boundary(&ring, 8).unwrap();
    let mut with_duplicates = ring.clone();
    with_duplicates.insert(2, ring[1]);
    with_duplicates.push(ring[0]);
    assert_eq!(polygon_boundary(&with_duplicates, 8).unwrap(), expected);

    let mut repeated_first = ring.clone();
    repeated_first.insert(3, ring[0]);
    assert!(polygon_boundary(&repeated_first, 8).is_err());

    let mut repeated_interior = ring.clone();
    repeated_interior.push(ring[1]);
    assert!(polygon_boundary(&repeated_interior, 8).is_err());
}

#[test]
fn polygon_errors_for_degenerate_wide_self_intersecting_and_bad_level() {
    assert!(polygon_boundary(&[LatLon::new(0.0, 0.0); 2], 8).is_err());
    assert!(polygon_boundary(
        &[LatLon::new(0.0, 0.0), LatLon::new(f64::NAN, 1.0), LatLon::new(1.0, 1.0)],
        8
    )
    .is_err());
    assert!(polygon_boundary(
        &[
            LatLon::new(0.0, 0.0),
            LatLon::new(0.0, 120.0),
            LatLon::new(0.0, -120.0),
        ],
        8
    )
    .is_err());
    assert!(polygon_boundary(
        &[
            LatLon::new(0.0, 0.0),
            LatLon::new(2.0, 2.0),
            LatLon::new(0.0, 2.0),
            LatLon::new(2.0, 0.0),
        ],
        8
    )
    .is_err());
    assert!(polygon_boundary(&regular_square(), MAX_LEVEL + 1).is_err());
}

#[derive(Clone, Copy)]
struct Point2 {
    x: f64,
    y: f64,
}

type Point3 = (f64, f64, f64);

fn winding_contains(ring: &[Point2], point: Point2) -> bool {
    let mut winding = 0i32;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        if a.y <= point.y {
            if b.y > point.y && (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x) > 0.0 {
                winding += 1;
            }
        } else if b.y <= point.y
            && (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x) < 0.0
        {
            winding -= 1;
        }
    }
    winding != 0
}

fn gnomonic_ring(vertices: &[LatLon]) -> (Vec<Point2>, Point3, Point3, Point3) {
    let mut mean = vertices
        .iter()
        .fold((0.0, 0.0, 0.0), |a, v| {
            let lat = v.lat_degrees.to_radians();
            let lon = v.lon_degrees.to_radians();
            (
                a.0 + lat.cos() * lon.cos(),
                a.1 + lat.cos() * lon.sin(),
                a.2 + lat.sin(),
            )
        });
    let mag = (mean.0 * mean.0 + mean.1 * mean.1 + mean.2 * mean.2).sqrt();
    mean = (mean.0 / mag, mean.1 / mag, mean.2 / mag);
    let ex = {
        let c = (0.0_f64, 0.0_f64, 1.0_f64);
        let n = (
            c.1 * mean.2 - c.2 * mean.1,
            c.2 * mean.0 - c.0 * mean.2,
            c.0 * mean.1 - c.1 * mean.0,
        );
        let m = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt();
        if m < 1e-12 {
            let n = (0.0_f64, 1.0_f64, 0.0_f64);
            let c = (
                n.1 * mean.2 - n.2 * mean.1,
                n.2 * mean.0 - n.0 * mean.2,
                n.0 * mean.1 - n.1 * mean.0,
            );
            let m = (c.0 * c.0 + c.1 * c.1 + c.2 * c.2).sqrt();
            (c.0 / m, c.1 / m, c.2 / m)
        } else {
            (n.0 / m, n.1 / m, n.2 / m)
        }
    };
    let ey = (
        mean.1 * ex.2 - mean.2 * ex.1,
        mean.2 * ex.0 - mean.0 * ex.2,
        mean.0 * ex.1 - mean.1 * ex.0,
    );
    let project = |v: &LatLon| {
        let lat = v.lat_degrees.to_radians();
        let lon = v.lon_degrees.to_radians();
        let p = (lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
        let denom = p.0 * mean.0 + p.1 * mean.1 + p.2 * mean.2;
        Point2 {
            x: (p.0 * ex.0 + p.1 * ex.1 + p.2 * ex.2) / denom,
            y: (p.0 * ey.0 + p.1 * ey.1 + p.2 * ey.2) / denom,
        }
    };
    (
        vertices.iter().map(project).collect(),
        mean,
        ex,
        ey,
    )
}

fn random_latlon_in_box(rng: &mut u64, lat_min: f64, lat_max: f64, lon_min: f64, lon_max: f64) -> LatLon {
    let mut next = |min: f64, max: f64| {
        *rng ^= *rng << 7;
        *rng ^= *rng >> 9;
        min + (*rng as f64 / u64::MAX as f64) * (max - min)
    };
    LatLon::new(next(lat_min, lat_max), next(lon_min, lon_max))
}

type TestShape = (&'static str, Vec<LatLon>, (f64, f64, f64, f64));

fn nonconvex_shapes() -> [TestShape; 5] {
    let star: Vec<_> = (0..10)
        .map(|i| {
            let angle = std::f64::consts::TAU * i as f64 / 10.0;
            let radius = if i % 2 == 0 { 2.0 } else { 0.8 };
            LatLon::new(20.0 + radius * angle.sin(), -30.0 + radius * angle.cos())
        })
        .collect();
    [
        ("l_shape", l_shape(), (-1.0, 4.0, -1.0, 5.0)),
        (
            "arrowhead",
            vec![
                LatLon::new(-2.0, -2.0),
                LatLon::new(-2.0, 1.0),
                LatLon::new(-3.0, 1.0),
                LatLon::new(0.0, 4.0),
                LatLon::new(3.0, 1.0),
                LatLon::new(2.0, 1.0),
                LatLon::new(2.0, -2.0),
            ],
            (-3.5, 3.5, -2.5, 4.5),
        ),
        ("five_point_star", star, (17.5, 22.5, -32.5, -27.5)),
        (
            "antimeridian",
            vec![
                LatLon::new(-2.0, 178.0),
                LatLon::new(-2.0, -178.0),
                LatLon::new(-1.0, -178.0),
                LatLon::new(-1.0, -179.0),
                LatLon::new(2.0, -179.0),
                LatLon::new(2.0, 178.0),
            ],
            (-2.5, 2.5, 177.5, 182.5),
        ),
        (
            "near_pole",
            vec![
                LatLon::new(89.0, -10.0),
                LatLon::new(89.2, 0.0),
                LatLon::new(89.0, 10.0),
                LatLon::new(89.5, 20.0),
                LatLon::new(89.8, 0.0),
            ],
            (89.0, 90.0, -20.0, 20.0),
        ),
    ]
}

#[test]
fn semantic_winding_oracle_has_no_false_negatives_for_nonconvex_shapes() {
    let mut rng = 0x1234_5678_u64;
    for (name, shape, bounds) in &nonconvex_shapes() {
        let &(lat_min, lat_max, lon_min, lon_max) = bounds;
        let (ring, mean, ex, ey) = gnomonic_ring(shape);
        for level in [4u8, 8, 12] {
            let cover = polygon_boundary(shape, level).unwrap();
            let mut inside = 0;
            for _ in 0..100_000 {
                let point = random_latlon_in_box(&mut rng, lat_min, lat_max, lon_min, lon_max);
                let lat = point.lat_degrees.to_radians();
                let lon = point.lon_degrees.to_radians();
                let p = (lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
                let denom = p.0 * mean.0 + p.1 * mean.1 + p.2 * mean.2;
                let pp = Point2 {
                    x: (p.0 * ex.0 + p.1 * ex.1 + p.2 * ex.2) / denom,
                    y: (p.0 * ey.0 + p.1 * ey.1 + p.2 * ey.2) / denom,
                };
                if winding_contains(&ring, pp) {
                    let sid = from_latlon_to_sid(point.lat_degrees, point.lon_degrees, MAX_LEVEL)
                        .unwrap();
                    assert!(
                        covers(&cover, sid),
                        "{name} level {level}: inside point ({}, {}) was not covered",
                        point.lat_degrees,
                        point.lon_degrees
                    );
                    inside += 1;
                    if inside == 2000 {
                        break;
                    }
                }
            }
            assert_eq!(inside, 2000, "{name} level {level}: too few inside samples");
        }
    }
}

#[test]
fn polygon_cover_excludes_points_far_outside_every_edge() {
    let mut rng = 0x9876_5432_u64;
    for (name, shape, bounds) in &nonconvex_shapes() {
        let &(lat_min, lat_max, lon_min, lon_max) = bounds;
        let (ring, mean, ex, ey) = gnomonic_ring(shape);
        let vertices: Vec<Point3> = shape
            .iter()
            .map(|point| {
                let lat = point.lat_degrees.to_radians();
                let lon = point.lon_degrees.to_radians();
                (lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin())
            })
            .collect();
        let normals: Vec<Point3> = (0..vertices.len())
            .map(|i| {
                let a = vertices[i];
                let b = vertices[(i + 1) % vertices.len()];
                let n = (
                    a.1 * b.2 - a.2 * b.1,
                    a.2 * b.0 - a.0 * b.2,
                    a.0 * b.1 - a.1 * b.0,
                );
                let length = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt();
                assert!(length > 0.0);
                (n.0 / length, n.1 / length, n.2 / length)
            })
            .collect();
        for level in [4u8, 8, 12] {
            let cover = polygon_boundary(shape, level).unwrap();
            let radius = std::f64::consts::FRAC_PI_2 / 2.0_f64.powi(level as i32);
            let margin = (6.0 * radius).to_degrees();
            let mut outside = 0;
            for _ in 0..100_000 {
                let point = random_latlon_in_box(
                    &mut rng,
                    (lat_min - margin).max(-90.0),
                    (lat_max + margin).min(90.0),
                    (lon_min - margin).max(-180.0),
                    (lon_max + margin).min(360.0),
                );
                let lat = point.lat_degrees.to_radians();
                let lon = point.lon_degrees.to_radians();
                let p = (lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
                let denom = p.0 * mean.0 + p.1 * mean.1 + p.2 * mean.2;
                if denom <= 0.0 {
                    continue;
                }
                let projected = Point2 {
                    x: (p.0 * ex.0 + p.1 * ex.1 + p.2 * ex.2) / denom,
                    y: (p.0 * ey.0 + p.1 * ey.1 + p.2 * ey.2) / denom,
                };
                let dot = |a: Point3, b: Point3| a.0 * b.0 + a.1 * b.1 + a.2 * b.2;
                let angle = |a: Point3, b: Point3| dot(a, b).clamp(-1.0, 1.0).acos();
                let far_from_all_edges = normals.iter().enumerate().all(|(i, &n)| {
                    let a = vertices[i];
                    let b = vertices[(i + 1) % vertices.len()];
                    let pn = dot(p, n);
                    let projected = (p.0 - pn * n.0, p.1 - pn * n.1, p.2 - pn * n.2);
                    let length = dot(projected, projected).sqrt();
                    let distance = if length <= f64::EPSILON {
                        std::f64::consts::FRAC_PI_2
                    } else {
                        let q = (
                            projected.0 / length,
                            projected.1 / length,
                            projected.2 / length,
                        );
                        let on_arc = angle(a, q) + angle(q, b) <= angle(a, b) + 1e-10;
                        if on_arc {
                            pn.abs().clamp(0.0, 1.0).asin()
                        } else {
                            angle(p, a).min(angle(p, b))
                        }
                    };
                    distance > 3.0 * radius
                });
                if !winding_contains(&ring, projected) && far_from_all_edges {
                    let sid = from_latlon_to_sid(point.lat_degrees, point.lon_degrees, MAX_LEVEL)
                        .unwrap();
                    assert!(
                        !covers(&cover, sid),
                        "{name} level {level}: distant point ({}, {}) was covered",
                        point.lat_degrees,
                        point.lon_degrees
                    );
                    outside += 1;
                    if outside == 2000 {
                        break;
                    }
                }
            }
            assert_eq!(
                outside, 2000,
                "{name} level {level}: too few distant samples"
            );
        }
    }
}
