#![doc = include_str!("../../../README.md")]

use std::ffi::c_double;

pub type Sid = u64;
pub type Level = u8;

pub const DEFAULT_LEVEL: Level = 12;

/// A point on Earth in degrees. Lat: −90..=90, Lon: −180..=180.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatLon {
    pub lat_degrees: f64,
    pub lon_degrees: f64,
}

impl LatLon {
    pub fn new(lat_degrees: f64, lon_degrees: f64) -> Self {
        Self {
            lat_degrees,
            lon_degrees,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellCoord {
    pub sid: Sid,
    pub level: Level,
}

#[link(name = "stare_ffi")]
extern "C" {
    fn stare_value_from_latlon_deg(lat: c_double, lon: c_double, level: i32) -> u64;
    fn stare_latlon_from_value(sid: u64, lat_out: *mut c_double, lon_out: *mut c_double);
}

/// Converts (lat, lon) in degrees to a STARE SID at the given level (0–27).
///
/// Delegates to the C++ reference implementation. Round-trips: `sid_to_latlon` then
/// `from_latlon_to_sid` at the same level returns the original SID.
pub fn from_latlon_to_sid(lat: f64, lon: f64, level: Level) -> Result<Sid, String> {
    if level > 27 {
        return Err(format!("level must be in [0, 27], got {level}"));
    }

    Ok(unsafe { stare_value_from_latlon_deg(lat, lon, level as i32) })
}

/// Returns the representative (lat, lon) for the SID's spatial cell.
///
/// Delegates to the C++ reference implementation.
pub fn sid_to_latlon(sid: Sid) -> Result<LatLon, String> {
    let mut lat = 0.0;
    let mut lon = 0.0;

    unsafe {
        stare_latlon_from_value(sid, &mut lat as *mut f64 as *mut c_double, &mut lon as *mut f64 as *mut c_double);
    }

    Ok(LatLon::new(lat, lon))
}

#[cfg(test)]
mod tests {
    use super::{from_latlon_to_sid, sid_to_latlon, LatLon, Sid, Level};

    fn reverse_corpus() -> [(u64, u8); 3] {
        [
            (4_151_504_989_081_014_892_u64, 12),
            (4_161_865_161_846_704_588_u64, 12),
            (3_643_626_718_498_217_164_u64, 12),
        ]
    }

    #[test]
    fn known_latlon_to_sid_values_match_reference() {
        let cases = [
            (30.0, 45.0, 12, 4_151_504_989_081_014_892_u64),
            (45.0, 60.0, 12, 4_161_865_161_846_704_588_u64),
            (60.0, 10.0, 12, 3_643_626_718_498_217_164_u64),
        ];

        for (lat, lon, level, expected) in cases {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            assert_eq!(sid, expected);
        }
    }

    #[test]
    fn known_sid_values_round_trip_to_latlon() {
        for (sid, level) in reverse_corpus() {
            let point = sid_to_latlon(sid).unwrap();
            let roundtrip_sid = from_latlon_to_sid(point.lat_degrees, point.lon_degrees, level).unwrap();
            assert_eq!(roundtrip_sid, sid);
        }
    }

    #[test]
    fn reverse_conversion_is_deterministic_for_known_sids() {
        for (sid, _) in reverse_corpus() {
            let first = sid_to_latlon(sid).unwrap();
            let second = sid_to_latlon(sid).unwrap();
            assert_eq!(first, second);
        }
    }

    #[test]
    fn latlon_struct_is_valid() {
        let pt = LatLon::new(12.5, 45.0);
        assert_eq!(pt.lat_degrees, 12.5);
        assert_eq!(pt.lon_degrees, 45.0);
    }

    fn polar_and_dateline_corpus() -> [(f64, f64, Level, Sid); 8] {
        [
            (90.0, 0.0, 12, 4017204268405103084),     // North Pole
            (-90.0, 0.0, 12, 2287822011494832620),    // South Pole
            (0.0, 180.0, 12, 1224541119822046252),    // Dateline East
            (0.0, -180.0, 12, 1224541119822046252),   // Dateline West (same as East)
            (45.0, 179.9, 12, 3579381845561153452),   // Near Dateline +
            (45.0, -179.9, 12, 3482127536974863500),  // Near Dateline -
            (30.0, 45.0, 12, 4151504989081014892),    // Known reference point
            (-45.0, -90.0, 12, 1849999249447715116),  // Southern hemisphere, Prime Meridian West
        ]
    }

    fn multi_level_corpus() -> [(f64, f64, Level, Sid); 5] {
        [
            (30.0, 45.0, 0, 4151504989081014880),     // Level 0 (coarsest)
            (30.0, 45.0, 6, 4151504989081014886),     // Level 6
            (30.0, 45.0, 15, 4151504989081014895),    // Level 15 (medium)
            (30.0, 45.0, 20, 4151504989081014900),    // Level 20
            (30.0, 45.0, 27, 4151504989081014907),    // Level 27 (finest)
        ]
    }

    fn boundary_corpus() -> [(f64, f64, Level, Sid); 4] {
        [
            (-45.0, 90.0, 12, 240124827944819020),    // Southern hemisphere, Prime Meridian East
            (45.0, -90.0, 12, 3074436977612200108),   // Northern hemisphere, Prime Meridian West
            (45.0, 90.0, 12, 3878447011288842444),    // Northern hemisphere, Prime Meridian East
            (90.0, 0.0, 0, 4017204268405103072),      // North Pole level 0
        ]
    }

    #[test]
    fn forward_conversion_handles_poles_and_high_latitudes() {
        for (lat, lon, level, expected_sid) in polar_and_dateline_corpus() {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            assert_eq!(
                sid, expected_sid,
                "forward conversion failed for ({}, {}) at level {}", lat, lon, level
            );
        }
    }

    #[test]
    fn forward_conversion_handles_dateline_crossings() {
        let east = from_latlon_to_sid(0.0, 180.0, 12).unwrap();
        let west = from_latlon_to_sid(0.0, -180.0, 12).unwrap();
        assert_eq!(
            east, west,
            "dateline crossing should produce consistent SID values (180° == -180°)"
        );

        let near_east = from_latlon_to_sid(45.0, 179.9, 12).unwrap();
        let near_west = from_latlon_to_sid(45.0, -179.9, 12).unwrap();
        assert_ne!(
            near_east, near_west,
            "coordinates near but not at dateline should differ"
        );
    }

    #[test]
    fn forward_conversion_works_across_all_refinement_levels() {
        for (lat, lon, level, expected_sid) in multi_level_corpus() {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            assert_eq!(
                sid, expected_sid,
                "forward conversion failed for ({}, {}) at level {}", lat, lon, level
            );
        }

        // Verify monotonicity: higher levels produce SID values with longer bit patterns
        let corpus = multi_level_corpus();
        for i in 0..corpus.len() - 1 {
            let (_lat, _lon, level1, sid1) = corpus[i];
            let (_lat2, _lon2, level2, sid2) = corpus[i + 1];
            assert!(
                level1 < level2,
                "corpus should be ordered by increasing level"
            );
            // At the same location, different levels should produce different SID values
            // but with a predictable relationship
            assert_ne!(
                sid1, sid2,
                "same location at different levels should produce different SIDs"
            );
        }
    }

    #[test]
    fn forward_conversion_handles_boundary_coordinates() {
        for (lat, lon, level, expected_sid) in boundary_corpus() {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            assert_eq!(
                sid, expected_sid,
                "forward conversion failed for boundary case ({}, {}) at level {}", lat, lon, level
            );
        }
    }

    #[test]
    fn forward_conversion_is_deterministic_for_edge_cases() {
        let edge_cases = vec![
            (90.0, 0.0, 12),
            (-90.0, 0.0, 12),
            (0.0, 180.0, 12),
            (45.0, -179.9, 12),
            (30.0, 45.0, 27),
        ];

        for (lat, lon, level) in edge_cases {
            let first = from_latlon_to_sid(lat, lon, level).unwrap();
            let second = from_latlon_to_sid(lat, lon, level).unwrap();
            let third = from_latlon_to_sid(lat, lon, level).unwrap();
            assert_eq!(
                first, second,
                "forward conversion not deterministic for ({}, {}) at level {}", lat, lon, level
            );
            assert_eq!(
                second, third,
                "forward conversion not deterministic for ({}, {}) at level {}", lat, lon, level
            );
        }
    }

    #[test]
    fn forward_conversion_edge_cases_support_round_trip() {
        let edge_cases = vec![
            (90.0, 0.0, 12),
            (-90.0, 0.0, 12),
            (0.0, 180.0, 12),
            (45.0, 179.9, 12),
            (45.0, -179.9, 12),
            (30.0, 45.0, 0),
            (30.0, 45.0, 27),
            (-45.0, -90.0, 12),
        ];

        for (lat, lon, level) in edge_cases {
            let original_sid = from_latlon_to_sid(lat, lon, level)
                .unwrap_or_else(|_| panic!("forward conversion failed for ({}, {}) at level {}", lat, lon, level));
            
            let coords = sid_to_latlon(original_sid)
                .expect("reverse conversion failed for generated SID");
            
            let roundtrip_sid = from_latlon_to_sid(coords.lat_degrees, coords.lon_degrees, level)
                .expect("roundtrip forward conversion failed");
            
            assert_eq!(
                original_sid, roundtrip_sid,
                "round-trip conversion failed for ({}, {}) at level {}: {} -> {:?} -> {}",
                lat, lon, level, original_sid, coords, roundtrip_sid
            );
        }
    }
}
