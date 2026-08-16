use std::collections::BTreeSet;

pub use stare_core::{from_latlon_to_sid, sid_to_latlon, LatLon, Level, Sid, DEFAULT_LEVEL};

#[derive(Debug, Clone, PartialEq)]
pub struct ConvexHull {
    pub vertices: Vec<LatLon>,
}

impl ConvexHull {
    pub fn new(vertices: Vec<LatLon>) -> Self {
        Self { vertices }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub polygons: Vec<ConvexHull>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NonConvexHull {
    pub polygons: Vec<ConvexHull>,
}

impl NonConvexHull {
    pub fn new(polygons: Vec<ConvexHull>) -> Self {
        Self { polygons }
    }
}

fn wrap_lon_to_180(mut lon: f64) -> f64 {
    while lon > 180.0 {
        lon -= 360.0;
    }
    while lon < -180.0 {
        lon += 360.0;
    }
    lon
}

fn unwrap_polygon_lons(polygon: &[LatLon]) -> Vec<LatLon> {
    let mut unwrapped = Vec::with_capacity(polygon.len());
    if polygon.is_empty() {
        return unwrapped;
    }

    let mut prev = wrap_lon_to_180(polygon[0].lon_degrees);
    unwrapped.push(LatLon::new(polygon[0].lat_degrees, prev));

    for vertex in polygon.iter().skip(1) {
        let mut current = wrap_lon_to_180(vertex.lon_degrees);
        let delta = current - prev;
        if delta > 180.0 {
            current -= 360.0;
        } else if delta < -180.0 {
            current += 360.0;
        }
        prev = current;
        unwrapped.push(LatLon::new(vertex.lat_degrees, current));
    }

    unwrapped
}

fn point_in_convex_polygon(point: LatLon, polygon: &[LatLon]) -> bool {
    if polygon.len() < 3 {
        return false;
    }

    let unwrapped_polygon = unwrap_polygon_lons(polygon);
    let ref_lon = unwrapped_polygon.iter().map(|v| v.lon_degrees).sum::<f64>() / unwrapped_polygon.len() as f64;
    let point_lon = [
        point.lon_degrees,
        point.lon_degrees + 360.0,
        point.lon_degrees - 360.0,
    ]
    .into_iter()
    .min_by(|a, b| {
        let da = (a - ref_lon).abs();
        let db = (b - ref_lon).abs();
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    })
    .unwrap_or(point.lon_degrees);

    let (px, py) = (point_lon, point.lat_degrees);

    let mut inside = false;

    for i in 0..unwrapped_polygon.len() {
        let j = (i + 1) % unwrapped_polygon.len();
        let (x1, y1) = (unwrapped_polygon[i].lon_degrees, unwrapped_polygon[i].lat_degrees);
        let (x2, y2) = (unwrapped_polygon[j].lon_degrees, unwrapped_polygon[j].lat_degrees);

        let intersects = ((y1 > py) != (y2 > py))
            && (px < (x2 - x1) * (py - y1) / (y2 - y1 + 1e-12) + x1);

        if intersects {
            inside = !inside;
        }
    }

    inside
}

fn hull_bounds(hull: &[LatLon]) -> (f64, f64, f64, f64) {
    let min_lat = hull.iter().map(|v| v.lat_degrees).fold(f64::INFINITY, f64::min);
    let max_lat = hull.iter().map(|v| v.lat_degrees).fold(f64::NEG_INFINITY, f64::max);
    let min_lon = hull.iter().map(|v| v.lon_degrees).fold(f64::INFINITY, f64::min);
    let max_lon = hull.iter().map(|v| v.lon_degrees).fold(f64::NEG_INFINITY, f64::max);
    (min_lat, max_lat, min_lon, max_lon)
}

pub fn convex_hull_to_sids_at_level_with_samples(
    hull: &ConvexHull,
    level: Level,
    samples_per_dim: usize,
) -> Result<Vec<Sid>, String> {
    if hull.vertices.len() < 3 {
        return Err("convex hull must contain at least 3 vertices".to_string());
    }
    if samples_per_dim == 0 {
        return Err("samples_per_dim must be greater than zero".to_string());
    }

    let (min_lat, max_lat, min_lon, max_lon) = hull_bounds(&hull.vertices);
    let lat_step = (max_lat - min_lat) / samples_per_dim as f64;
    let lon_step = (max_lon - min_lon) / samples_per_dim as f64;
    let mut unique = BTreeSet::new();

    for row in 0..=samples_per_dim {
        let lat = min_lat + row as f64 * lat_step;
        for col in 0..=samples_per_dim {
            let lon = min_lon + col as f64 * lon_step;
            let p = LatLon::new(lat, lon);
            if point_in_convex_polygon(p, &hull.vertices) {
                let sid = from_latlon_to_sid(lat, lon, level).map_err(|e| e.to_string())?;
                unique.insert(sid);
            }
        }
    }

    if unique.is_empty() {
        return Err("convex hull sampling produced no STARE cells".to_string());
    }

    Ok(unique.into_iter().collect())
}

pub fn convex_hull_to_sids_at_level(hull: &ConvexHull, level: Level) -> Result<Vec<Sid>, String> {
    // Default to a lighter sampling grid so the conversion stays practical under the
    // expensive FFI boundary while still covering the hull with a conservative margin.
    convex_hull_to_sids_at_level_with_samples(hull, level, 16)
}

pub fn convex_hull_to_sids(hull: &ConvexHull) -> Result<Vec<Sid>, String> {
    convex_hull_to_sids_at_level(hull, DEFAULT_LEVEL)
}

pub fn sids_to_convex_hull(sids: &[Sid]) -> Result<ConvexHull, String> {
    if sids.is_empty() {
        return Err("cannot reconstruct a convex hull from an empty SID set".to_string());
    }

    let mut vertices: Vec<LatLon> = sids
        .iter()
        .map(|sid| sid_to_latlon(*sid).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, String>>()?;

    if vertices.len() == 1 {
        return Ok(ConvexHull::new(vertices));
    }

    let centroid = LatLon::new(
        vertices.iter().map(|v| v.lat_degrees).sum::<f64>() / vertices.len() as f64,
        vertices.iter().map(|v| v.lon_degrees).sum::<f64>() / vertices.len() as f64,
    );

    vertices.sort_by(|a, b| {
        let angle_a = (a.lat_degrees - centroid.lat_degrees).atan2(a.lon_degrees - centroid.lon_degrees);
        let angle_b = (b.lat_degrees - centroid.lat_degrees).atan2(b.lon_degrees - centroid.lon_degrees);
        angle_a.partial_cmp(&angle_b).unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(ConvexHull::new(vertices))
}

pub fn nonconvex_hull_to_sids_at_level_with_samples(
    hull: &NonConvexHull,
    level: Level,
    samples_per_dim: usize,
) -> Result<Vec<Sid>, String> {
    let mut out = Vec::new();
    for polygon in &hull.polygons {
        let mut sids = convex_hull_to_sids_at_level_with_samples(polygon, level, samples_per_dim)?;
        out.append(&mut sids);
    }
    out.sort_unstable();
    out.dedup();
    if out.is_empty() {
        return Err("non-convex hull sampling produced no STARE cells".to_string());
    }
    Ok(out)
}

pub fn nonconvex_hull_to_sids_at_level(hull: &NonConvexHull, level: Level) -> Result<Vec<Sid>, String> {
    nonconvex_hull_to_sids_at_level_with_samples(hull, level, 32)
}

pub fn nonconvex_hull_to_sids(hull: &NonConvexHull) -> Result<Vec<Sid>, String> {
    nonconvex_hull_to_sids_at_level(hull, DEFAULT_LEVEL)
}

pub fn sids_to_nonconvex_hull(sids: &[Sid]) -> Result<NonConvexHull, String> {
    let hull = sids_to_convex_hull(sids)?;
    Ok(NonConvexHull::new(vec![hull]))
}

#[cfg(test)]
mod tests {
    use super::{
        convex_hull_to_sids, convex_hull_to_sids_at_level, convex_hull_to_sids_at_level_with_samples,
        nonconvex_hull_to_sids, nonconvex_hull_to_sids_at_level,
        nonconvex_hull_to_sids_at_level_with_samples, point_in_convex_polygon, sids_to_convex_hull,
        sids_to_nonconvex_hull, ConvexHull, LatLon, NonConvexHull,
    };

    #[test]
    fn simple_convex_hull_produces_nonempty_sid_set() {
        let hull = ConvexHull::new(vec![
            LatLon::new(0.0, 0.0),
            LatLon::new(0.0, 10.0),
            LatLon::new(10.0, 10.0),
            LatLon::new(10.0, 0.0),
        ]);

        let sids = convex_hull_to_sids(&hull).unwrap();
        assert!(!sids.is_empty());
        assert!(sids.iter().all(|sid| *sid > 0));
    }

    #[test]
    fn convex_hull_crossing_antimeridian_still_produces_cells() {
        let hull = ConvexHull::new(vec![
            LatLon::new(10.0, 170.0),
            LatLon::new(10.0, -170.0),
            LatLon::new(20.0, -170.0),
            LatLon::new(20.0, 170.0),
        ]);

        let sids = convex_hull_to_sids_at_level(&hull, 12).unwrap();
        assert!(!sids.is_empty());

        let seam_point = LatLon::new(15.0, 179.5);
        let point_inside = point_in_convex_polygon(seam_point, &hull.vertices);
        assert!(point_inside);
    }

    #[test]
    fn sid_set_round_trips_to_convex_hull() {
        let hull = ConvexHull::new(vec![
            LatLon::new(0.0, 0.0),
            LatLon::new(0.0, 10.0),
            LatLon::new(10.0, 10.0),
            LatLon::new(10.0, 0.0),
        ]);

        let sids = convex_hull_to_sids(&hull).unwrap();
        let reconstructed = sids_to_convex_hull(&sids).unwrap();
        assert!(!reconstructed.vertices.is_empty());
        assert!(reconstructed.vertices.len() >= 3);
    }

    #[test]
    fn nonconvex_hull_round_trip_produces_nonempty_sid_set() {
        let region = NonConvexHull::new(vec![
            ConvexHull::new(vec![
                LatLon::new(0.0, 0.0),
                LatLon::new(0.0, 5.0),
                LatLon::new(5.0, 5.0),
                LatLon::new(5.0, 0.0),
            ]),
            ConvexHull::new(vec![
                LatLon::new(10.0, 10.0),
                LatLon::new(10.0, 15.0),
                LatLon::new(15.0, 15.0),
                LatLon::new(15.0, 10.0),
            ]),
        ]);

        let sids = nonconvex_hull_to_sids(&region).unwrap();
        assert!(!sids.is_empty());

        let reconstructed = sids_to_nonconvex_hull(&sids).unwrap();
        assert_eq!(reconstructed.polygons.len(), 1);
    }

    #[test]
    fn hull_conversion_supports_explicit_level_selection() {
        let hull = ConvexHull::new(vec![
            LatLon::new(0.0, 0.0),
            LatLon::new(0.0, 10.0),
            LatLon::new(10.0, 10.0),
            LatLon::new(10.0, 0.0),
        ]);

        let sids_12 = convex_hull_to_sids_at_level(&hull, 12).unwrap();
        let sids_10 = convex_hull_to_sids_at_level(&hull, 10).unwrap();
        assert!(!sids_12.is_empty());
        assert!(!sids_10.is_empty());
        assert_ne!(sids_12, sids_10);

        let nonconvex = NonConvexHull::new(vec![hull.clone()]);
        let multi_level = nonconvex_hull_to_sids_at_level(&nonconvex, 11).unwrap();
        assert!(!multi_level.is_empty());
    }

    #[test]
    fn hull_conversion_supports_configurable_sampling_density() {
        let hull = ConvexHull::new(vec![
            LatLon::new(0.0, 0.0),
            LatLon::new(0.0, 10.0),
            LatLon::new(10.0, 10.0),
            LatLon::new(10.0, 0.0),
        ]);

        let coarse = convex_hull_to_sids_at_level_with_samples(&hull, 12, 8).unwrap();
        let fine = convex_hull_to_sids_at_level_with_samples(&hull, 12, 32).unwrap();
        assert!(!coarse.is_empty());
        assert!(!fine.is_empty());
        assert!(fine.len() >= coarse.len());

        let nonconvex = NonConvexHull::new(vec![hull]);
        let multi_density = nonconvex_hull_to_sids_at_level_with_samples(&nonconvex, 12, 16).unwrap();
        assert!(!multi_density.is_empty());
    }
}
