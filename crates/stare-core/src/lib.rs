#![doc = include_str!("../../../README.md")]

use std::ffi::c_double;

pub type Sid = u64;
pub type Level = u8;

pub const DEFAULT_LEVEL: Level = 12;

/// Represents a point on Earth as latitude and longitude coordinates.
///
/// Latitude and longitude are expressed in degrees, with:
/// - Latitude ranging from -90° (South Pole) to +90° (North Pole)
/// - Longitude ranging from -180° to +180°
///
/// This struct is used to represent the reference point of a STARE spatial index cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatLon {
    /// Latitude in degrees
    pub lat_degrees: f64,
    /// Longitude in degrees
    pub lon_degrees: f64,
}

impl LatLon {
    /// Creates a new LatLon coordinate.
    ///
    /// # Arguments
    /// * `lat_degrees` - Latitude in degrees (-90 to +90)
    /// * `lon_degrees` - Longitude in degrees (-180 to +180)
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

/// Converts latitude and longitude coordinates to a STARE Spatial Index (SID) at a given level.
///
/// The SID represents the hierarchical spatial index cell containing the point. The level parameter
/// determines the granularity: higher levels produce smaller cells with more precise spatial coverage.
///
/// # Arguments
/// * `lat` - Latitude in degrees
/// * `lon` - Longitude in degrees
/// * `level` - Refinement level (0-27); must be ≤ 27
///
/// # Returns
/// * `Ok(Sid)` - The STARE spatial index value for this point at the given level
/// * `Err(String)` - If level exceeds 27
///
/// # Behavior
/// This function delegates to the C++ STARE reference implementation to ensure semantic consistency.
/// The returned SID can be converted back to lat/lon coordinates via [`sid_to_latlon`], and
/// converting the resulting coordinates forward again at the same level produces the original SID
/// (round-trip guarantee).
///
/// # Examples
/// ```ignore
/// use stare_core::from_latlon_to_sid;
///
/// let sid = from_latlon_to_sid(30.0, 45.0, 12)?;
/// assert_eq!(sid, 4_151_504_989_081_014_892);
/// # Ok::<(), String>(())
/// ```
pub fn from_latlon_to_sid(lat: f64, lon: f64, level: Level) -> Result<Sid, String> {
    if level > 27 {
        return Err(format!("level must be in [0, 27], got {level}"));
    }

    Ok(unsafe { stare_value_from_latlon_deg(lat, lon, level as i32) })
}

/// Converts a STARE Spatial Index (SID) to latitude and longitude coordinates.
///
/// Returns the representative lat/lon point for the spatial index cell identified by the SID.
/// This function implements the reverse conversion path and is guaranteed to:
/// - Return deterministic results: calling `sid_to_latlon` multiple times with the same SID
///   produces identical coordinates
/// - Support round-tripping: converting a SID to LatLon and then back to SID at the original
///   level always produces the original SID value
///
/// # Arguments
/// * `sid` - A STARE spatial index value (typically produced by [`from_latlon_to_sid`])
///
/// # Returns
/// * `Ok(LatLon)` - The representative coordinates for this SID
/// * `Err(String)` - If the conversion fails (rare; typically only if the SID is corrupted)
///
/// # Behavior
/// This function delegates to the C++ STARE reference implementation. The coordinate returned
/// represents the canonical reference point of the SID's spatial cell.
///
/// # Round-Trip Contract
/// For any SID produced by `from_latlon_to_sid(lat, lon, level)`:
/// ```ignore
/// use stare_core::{from_latlon_to_sid, sid_to_latlon};
///
/// let original_sid = from_latlon_to_sid(30.0, 45.0, 12)?;
/// let coords = sid_to_latlon(original_sid)?;
/// let roundtrip_sid = from_latlon_to_sid(coords.lat_degrees, coords.lon_degrees, 12)?;
/// assert_eq!(original_sid, roundtrip_sid); // guaranteed to match
/// # Ok::<(), String>(())
/// ```
///
/// # Determinism Guarantee
/// Calling this function with the same SID always produces identical results:
/// ```ignore
/// use stare_core::sid_to_latlon;
///
/// let sid = 4_151_504_989_081_014_892u64;
/// let first = sid_to_latlon(sid)?;
/// let second = sid_to_latlon(sid)?;
/// assert_eq!(first, second); // always true
/// # Ok::<(), String>(())
/// ```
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

    /// Verifies that known (lat, lon, level) tuples produce expected SID values.
    /// This validates the forward conversion path against reference values.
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

    /// Validates the round-trip conversion: SID → LatLon → SID returns the original SID.
    /// This is the core contract for reverse conversion semantics.
    #[test]
    fn known_sid_values_round_trip_to_latlon() {
        for (sid, level) in reverse_corpus() {
            let point = sid_to_latlon(sid).unwrap();
            let roundtrip_sid = from_latlon_to_sid(point.lat_degrees, point.lon_degrees, level).unwrap();
            assert_eq!(roundtrip_sid, sid);
        }
    }

    /// Confirms that repeated calls to sid_to_latlon with the same input produce identical results.
    /// This validates the deterministic behavior contract.
    #[test]
    fn reverse_conversion_is_deterministic_for_known_sids() {
        for (sid, _) in reverse_corpus() {
            let first = sid_to_latlon(sid).unwrap();
            let second = sid_to_latlon(sid).unwrap();
            assert_eq!(first, second);
        }
    }

    /// Verifies that the LatLon struct correctly stores and retrieves coordinate values.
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

    /// Tests forward conversion for polar coordinates (poles and high latitudes).
    /// Ensures the conversion handles extreme latitude values correctly.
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

    /// Tests forward conversion across the international dateline.
    /// Verifies that coordinates near ±180° longitude are handled consistently.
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

    /// Tests forward conversion at multiple refinement levels.
    /// Ensures that the same lat/lon pair produces different SID cells at different levels,
    /// with coarser levels producing smaller SID variations.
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

    /// Tests forward conversion with boundary coordinate combinations.
    /// Ensures correct handling of extreme but valid coordinate pairs.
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

    /// Tests that forward conversion is deterministic: repeated calls produce identical results.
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

    /// Tests round-trip conversion for edge cases: latlon → SID → latlon → SID.
    /// Ensures the forward conversion maintains the round-trip contract at boundary coordinates.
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
                .expect(&format!("forward conversion failed for ({}, {}) at level {}", lat, lon, level));
            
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
