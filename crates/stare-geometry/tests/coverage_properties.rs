//! Semantic properties of hull coverage, checked without reference to any other
//! implementation.
//!
//! These are the ground truth layer. C++ parity (see `reference_hulls.rs`) is a
//! strong signal but not an oracle: where these properties and C++ disagree,
//! these properties win and the disagreement is a finding about C++.
//!
//! Insideness is recomputed here from the polygon definition rather than reused
//! from `stare-geometry`, so a bug in the library's own constraint construction
//! cannot make these tests vacuously pass.

use stare_core::{
    from_latlon_to_sid, sid_descendant_range, sid_to_latlon, LatLon, Level, MAX_LEVEL,
};
use stare_geometry::{convex_boundary, convex_interior, ConvexPolygon, Vec3};

const PI: f64 = std::f64::consts::PI;

/// Point at `bearing_deg` and angular distance `radius_deg` from a centre.
fn offset(lat_c: f64, lon_c: f64, radius_deg: f64, bearing_deg: f64) -> LatLon {
    let (lat1, lon1) = (lat_c.to_radians(), lon_c.to_radians());
    let (d, b) = (radius_deg.to_radians(), bearing_deg.to_radians());
    let lat2 = (lat1.sin() * d.cos() + lat1.cos() * d.sin() * b.cos()).asin();
    let lon2 = lon1 + (b.sin() * d.sin() * lat1.cos()).atan2(d.cos() - lat1.sin() * lat2.sin());
    let mut lon = lon2.to_degrees();
    while lon > 180.0 {
        lon -= 360.0;
    }
    while lon < -180.0 {
        lon += 360.0;
    }
    LatLon::new(lat2.to_degrees(), lon)
}

struct Shape {
    name: &'static str,
    lat: f64,
    lon: f64,
    radius: f64,
    sides: usize,
}

const SHAPES: [Shape; 4] = [
    Shape {
        name: "midlat",
        lat: 30.0,
        lon: 45.0,
        radius: 5.0,
        sides: 6,
    },
    Shape {
        name: "dateline",
        lat: 0.0,
        lon: 179.0,
        radius: 8.0,
        sides: 5,
    },
    Shape {
        name: "north_polar",
        lat: 85.0,
        lon: 0.0,
        radius: 10.0,
        sides: 7,
    },
    Shape {
        name: "south_mid",
        lat: -45.0,
        lon: -120.0,
        radius: 12.0,
        sides: 4,
    },
];

impl Shape {
    /// Counter-clockwise vertices, matching `ConvexPolygon`'s documented order.
    fn vertices(&self) -> Vec<LatLon> {
        (0..self.sides)
            .map(|i| {
                let frac = i as f64 / self.sides as f64;
                offset(self.lat, self.lon, self.radius, -360.0 * frac)
            })
            .collect()
    }

    fn polygon(&self) -> ConvexPolygon {
        ConvexPolygon::new(self.vertices()).unwrap()
    }

    /// Edge half-space normals, derived here from the vertices rather than
    /// borrowed from the library.
    fn normals(&self) -> Vec<Vec3> {
        let pts: Vec<Vec3> = self
            .vertices()
            .iter()
            .map(|&v| Vec3::from_latlon(v))
            .collect();
        let n = pts.len();
        (0..n)
            .map(|i| {
                let c = pts[i].cross(&pts[(i + 1) % n]);
                let m = c.magnitude();
                Vec3::new(c.x / m, c.y / m, c.z / m)
            })
            .collect()
    }

    /// Signed distance to the polygon: >= 0 inside, negative outside.
    fn margin(&self, p: Vec3) -> f64 {
        self.normals()
            .iter()
            .map(|n| n.dot(&p))
            .fold(f64::INFINITY, f64::min)
    }

    /// Points comfortably inside, sampled well within the inradius.
    fn interior_samples(&self) -> Vec<LatLon> {
        let inradius = self.radius * (PI / self.sides as f64).cos();
        let mut out = vec![LatLon::new(self.lat, self.lon)];
        for ring in [0.3, 0.6, 0.85] {
            for step in 0..12 {
                out.push(offset(
                    self.lat,
                    self.lon,
                    inradius * ring,
                    30.0 * step as f64,
                ));
            }
        }
        out
    }
}

/// Angular radius of a trixel at `level`, generously over-estimated, expressed
/// as a sine so it compares directly against `Shape::margin`.
///
/// A trixel that genuinely touches the polygon can have points at most its own
/// angular size outside the polygon's constraint planes. The bound is loose at
/// coarse levels, so gross over-coverage is only caught from about level 6 down.
fn trixel_margin_bound(level: Level) -> f64 {
    (2.0 * PI / f64::powi(2.0, level as i32))
        .min(PI / 2.0)
        .sin()
}

/// Expands a cover's intervals to `MAX_LEVEL` so they can be compared against
/// full-resolution SIDs.
///
/// A cover at level L holds level-L trixel SIDs, and `sid_descendant_range` is a
/// singleton at a SID's own level, so cover endpoints are not directly
/// comparable to what `from_latlon_to_sid` returns — those always carry the full
/// level-27 path. The two have to be reconciled at a common resolution.
fn expand_to_max_level(cover: &stare_ranges::SidRangeSet) -> Vec<(u64, u64)> {
    cover
        .intervals()
        .iter()
        .map(|&(lo, hi)| {
            (
                sid_descendant_range(lo, MAX_LEVEL).0,
                sid_descendant_range(hi, MAX_LEVEL).1,
            )
        })
        .collect()
}

fn covers(cover: &stare_ranges::SidRangeSet, sid: u64) -> bool {
    expand_to_max_level(cover)
        .iter()
        .any(|&(lo, hi)| lo <= sid && sid <= hi)
}

/// Representative full-resolution SIDs drawn from inside each covered interval.
fn sample_covered_sids(cover: &stare_ranges::SidRangeSet) -> Vec<u64> {
    let mut out = Vec::new();
    for (lo, hi) in expand_to_max_level(cover) {
        out.push(lo);
        out.push(hi);
        out.push(lo + (hi - lo) / 2);
    }
    out
}

#[test]
fn boundary_cover_contains_every_interior_point() {
    // Under-coverage silently drops data, so this is the property that matters
    // most for a chunk-manifest query path.
    for shape in &SHAPES {
        let polygon = shape.polygon();
        for level in [4u8, 6, 8, 10] {
            let cover = convex_boundary(&polygon, level).unwrap();
            for p in shape.interior_samples() {
                let sid = from_latlon_to_sid(p.lat_degrees, p.lon_degrees, MAX_LEVEL).unwrap();
                assert!(
                    covers(&cover, sid),
                    "{} level {}: interior point ({:.4}, {:.4}) not covered",
                    shape.name,
                    level,
                    p.lat_degrees,
                    p.lon_degrees
                );
            }
        }
    }
}

#[test]
fn boundary_cover_contains_nothing_far_outside_the_polygon() {
    // Catches over-coverage such as covering the antipodal region, without
    // consulting any reference implementation.
    for shape in &SHAPES {
        let polygon = shape.polygon();
        for level in [4u8, 6, 8, 10] {
            let cover = convex_boundary(&polygon, level).unwrap();
            let bound = trixel_margin_bound(level);
            for sid in sample_covered_sids(&cover) {
                let ll = sid_to_latlon(sid).unwrap();
                let margin = shape.margin(Vec3::from_latlon(ll));
                assert!(
                    margin >= -bound,
                    "{} level {}: covered point ({:.4}, {:.4}) sits {:.4} outside the \
                     polygon, exceeding the {:.4} bound for a trixel at this level",
                    shape.name,
                    level,
                    ll.lat_degrees,
                    ll.lon_degrees,
                    -margin,
                    bound
                );
            }
        }
    }
}

#[test]
fn interior_cover_contains_only_points_inside_the_polygon() {
    for shape in &SHAPES {
        let polygon = shape.polygon();
        for level in [6u8, 8, 10] {
            let cover = convex_interior(&polygon, level).unwrap();
            for sid in sample_covered_sids(&cover) {
                let ll = sid_to_latlon(sid).unwrap();
                assert!(
                    shape.margin(Vec3::from_latlon(ll)) >= 0.0,
                    "{} level {}: interior cover includes ({:.4}, {:.4}), outside the polygon",
                    shape.name,
                    level,
                    ll.lat_degrees,
                    ll.lon_degrees
                );
            }
        }
    }
}

#[test]
fn interior_cover_is_contained_in_boundary_cover() {
    for shape in &SHAPES {
        let polygon = shape.polygon();
        for level in [4u8, 6, 8, 10] {
            let interior = convex_interior(&polygon, level).unwrap();
            let boundary = convex_boundary(&polygon, level).unwrap();
            for sid in sample_covered_sids(&interior) {
                assert!(
                    covers(&boundary, sid),
                    "{} level {}: sid {:#x} in interior cover but not boundary cover",
                    shape.name,
                    level,
                    sid
                );
            }
        }
    }
}

#[test]
fn finer_boundary_cover_refines_coarser_one() {
    // Subdividing cannot introduce area: everything covered at level L+1 must
    // already have been covered at level L.
    for shape in &SHAPES {
        let polygon = shape.polygon();
        for level in [4u8, 6, 8] {
            let coarse = convex_boundary(&polygon, level).unwrap();
            let fine = convex_boundary(&polygon, level + 1).unwrap();
            for sid in sample_covered_sids(&fine) {
                let ll = sid_to_latlon(sid).unwrap();
                let coarse_sid =
                    from_latlon_to_sid(ll.lat_degrees, ll.lon_degrees, MAX_LEVEL).unwrap();
                assert!(
                    covers(&coarse, coarse_sid),
                    "{} level {}->{}: point ({:.4}, {:.4}) covered at the finer level \
                     but not the coarser one",
                    shape.name,
                    level,
                    level + 1,
                    ll.lat_degrees,
                    ll.lon_degrees
                );
            }
        }
    }
}
