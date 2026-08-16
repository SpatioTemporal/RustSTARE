use std::collections::BTreeSet;

pub use stare_core::{LatLon, Level, Sid, DEFAULT_LEVEL};
pub use stare_geometry::{
    convex_hull_to_sids, convex_hull_to_sids_at_level, nonconvex_hull_to_sids,
    nonconvex_hull_to_sids_at_level, sids_to_convex_hull, sids_to_nonconvex_hull, ConvexHull,
    NonConvexHull, Region,
};

pub mod aggregation;

pub struct IndexConfig {
    pub default_level: Level,
    pub samples_per_dim: usize,
}

impl Default for IndexConfig {
    fn default() -> Self {
        Self {
            default_level: DEFAULT_LEVEL,
            samples_per_dim: 32,
        }
    }
}

pub fn region_to_sids_at_level_with_samples(
    region: &Region,
    level: Level,
    samples_per_dim: usize,
) -> Result<Vec<Sid>, String> {
    let mut unique = BTreeSet::new();

    for polygon in &region.polygons {
        let sids = stare_geometry::convex_hull_to_sids_at_level_with_samples(
            polygon,
            level,
            samples_per_dim,
        )?;
        for sid in sids {
            unique.insert(sid);
        }
    }

    if unique.is_empty() {
        return Err("region produced no SIDs".to_string());
    }

    Ok(unique.into_iter().collect())
}

pub fn region_to_sids_at_level(region: &Region, level: Level) -> Result<Vec<Sid>, String> {
    // Keep the default region sampling density conservative enough to remain performant
    // when the underlying STARE conversion is implemented through FFI.
    region_to_sids_at_level_with_samples(region, level, 16)
}

pub fn region_to_sids(region: &Region) -> Result<Vec<Sid>, String> {
    region_to_sids_at_level(region, DEFAULT_LEVEL)
}

pub fn sids_to_region(sids: &[Sid]) -> Result<Region, String> {
    if sids.is_empty() {
        return Err("cannot convert empty SID set to a region".to_string());
    }

    let hull = sids_to_convex_hull(sids)?;
    Ok(Region { polygons: vec![hull] })
}

#[cfg(test)]
mod tests {
    use super::{
        region_to_sids, region_to_sids_at_level, region_to_sids_at_level_with_samples,
        sids_to_region, Region,
    };
    use stare_core::LatLon;
    use stare_geometry::{
        nonconvex_hull_to_sids, sids_to_nonconvex_hull, ConvexHull, NonConvexHull,
    };

    #[test]
    fn region_round_trip_produces_nonempty_sids() {
        let region = Region {
            polygons: vec![ConvexHull::new(vec![
                LatLon::new(0.0, 0.0),
                LatLon::new(0.0, 10.0),
                LatLon::new(10.0, 10.0),
                LatLon::new(10.0, 0.0),
            ])],
        };

        let sids = region_to_sids(&region).unwrap();
        assert!(!sids.is_empty());

        let roundtrip = sids_to_region(&sids).unwrap();
        assert_eq!(roundtrip.polygons.len(), 1);
    }

    #[test]
    fn nonconvex_hull_round_trip_produces_nonempty_sids() {
        let hull = NonConvexHull::new(vec![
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

        let sids = nonconvex_hull_to_sids(&hull).unwrap();
        assert!(!sids.is_empty());

        let roundtrip = sids_to_nonconvex_hull(&sids).unwrap();
        assert_eq!(roundtrip.polygons.len(), 1);
    }

    #[test]
    fn region_conversion_supports_explicit_level_selection() {
        let region = Region {
            polygons: vec![ConvexHull::new(vec![
                LatLon::new(0.0, 0.0),
                LatLon::new(0.0, 10.0),
                LatLon::new(10.0, 10.0),
                LatLon::new(10.0, 0.0),
            ])],
        };

        let sids_12 = region_to_sids_at_level(&region, 12).unwrap();
        let sids_8 = region_to_sids_at_level(&region, 8).unwrap();
        assert!(!sids_12.is_empty());
        assert!(!sids_8.is_empty());
        assert_ne!(sids_12, sids_8);
    }

    #[test]
    fn region_conversion_supports_configurable_sampling_density() {
        let region = Region {
            polygons: vec![ConvexHull::new(vec![
                LatLon::new(0.0, 0.0),
                LatLon::new(0.0, 10.0),
                LatLon::new(10.0, 10.0),
                LatLon::new(10.0, 0.0),
            ])],
        };

        let coarse = region_to_sids_at_level_with_samples(&region, 12, 8).unwrap();
        let fine = region_to_sids_at_level_with_samples(&region, 12, 32).unwrap();
        assert!(!coarse.is_empty());
        assert!(!fine.is_empty());
        assert!(fine.len() >= coarse.len());
    }
}
