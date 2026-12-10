#![doc = include_str!("../../../README.md")]

//! # SID bit layout
//!
//! A STARE SID uses the canonical 64-bit STARE spatial encoding, distinct from
//! the legacy C++ implementation's internal HTM encoding:
//! - Bits 63–62: unused, always 0
//! - Bits 61–59: face — the 3-bit level-0 field selecting one of the 8 HTM root
//!               octants (high bit = N/S hemisphere, low 2 bits = octant)
//! - Bits 58–5:  quadtree path, 2 bits per level; level L's chunk occupies bits
//!               (60−2L)..(59−2L), so level 1 = bits 58–57, level 27 = bits 6–5
//! - Bits 4–0:   embedded level (0–27); `LEVEL_MASK = 0x1F`
//!
//! Level 0 is the face field alone and already distinguishes all 8 root
//! octants, so the 27 path chunks below it are levels 1 through `MAX_LEVEL`.
//!
//! All bit manipulation of SIDs lives in this module.

mod htm;

pub type Sid = u64;
pub type Level = u8;

pub const DEFAULT_LEVEL: Level = 12;

/// The finest resolution level supported by STARE SIDs.
pub const MAX_LEVEL: Level = 27;

const LEVEL_MASK: Sid = 0x1F;

/// Extracts the level encoded in the low 5 bits of a SID.
pub fn sid_level(sid: Sid) -> Level {
    (sid & LEVEL_MASK) as Level
}

/// Returns the bit position of the low bit of level `level`'s 2-bit path chunk.
///
/// Also valid for `level == 0`, where it points at the low bit of the 3-bit
/// face field (59) rather than at a 2-bit chunk.
fn path_chunk_low_bit(level: u32) -> u32 {
    59 - 2 * level
}

/// Zeroes all path bits below the declared level, producing a canonical SID.
///
/// Non-canonical SIDs may carry stale deeper-level bits; this strips them.
pub fn sid_normalize(sid: Sid) -> Sid {
    let level = sid_level(sid) as u32;
    // Keep bits 63..path_chunk_low_bit(level) — face + full path for
    // levels 1..level — and bits 4..0 (level field). Zero stale deeper bits.
    let keep_high: Sid = !0u64 << path_chunk_low_bit(level);
    sid & (keep_high | LEVEL_MASK)
}
/// Returns the containing SID one level up the quadtree.
///
/// Normalizes (clears stale deeper bits), then clears the current level's path bits and decrements level.
/// Panics if `sid_level(sid) == 0`.
pub fn sid_parent(sid: Sid) -> Sid {
    let level = sid_level(sid) as u32;
    assert!(level > 0, "sid_parent called on a level-0 SID");
    let norm = sid_normalize(sid);
    let path_bit_pos = path_chunk_low_bit(level);
    let path_mask: Sid = 0b11 << path_bit_pos;
    (norm & !LEVEL_MASK & !path_mask) | (level as Sid - 1)
}

/// Returns the 4 children of a SID one level down the quadtree.
///
/// Normalizes first (clears stale deeper bits), then appends the 4 child path-bit combinations.
/// Panics if `sid_level(sid) == MAX_LEVEL`.
pub fn sid_children(sid: Sid) -> [Sid; 4] {
    let level = sid_level(sid) as u32;
    assert!(
        level < MAX_LEVEL as u32,
        "sid_children called on a level-MAX_LEVEL SID"
    );
    let norm = sid_normalize(sid);
    let new_level = level + 1;
    let path_bit_pos = path_chunk_low_bit(new_level);
    let base = (norm & !LEVEL_MASK) | new_level as Sid;
    std::array::from_fn(|i| base | ((i as Sid) << path_bit_pos))
}

/// Returns the inclusive `(lo, hi)` SID bounds of the descendant subtree of `sid`
/// spanning down to `target_level`.
///
/// `sid_level(sid)` must be <= `target_level` <= `MAX_LEVEL`. If `sid` is already
/// at `target_level`, returns `(sid, sid)`. The bounds are contiguous because
/// descendant path bits are the low-order path bits below `sid`'s own chunk.
pub fn sid_descendant_range(sid: Sid, target_level: Level) -> (Sid, Sid) {
    let level = sid_level(sid) as u32;
    let target = target_level as u32;
    assert!(level <= target, "target_level must be >= sid's own level");
    assert!(
        target <= MAX_LEVEL as u32,
        "target_level must be <= MAX_LEVEL"
    );
    let norm = sid_normalize(sid);
    if level == target {
        return (norm, norm);
    }
    // Descendant path bits span from path_chunk_low_bit(target) (inclusive) up to
    // (but not including) path_chunk_low_bit(level). Low bound: all those bits 0.
    // High bound: all those bits 1.
    let span_low_bit = path_chunk_low_bit(target);
    let span_high_bit = path_chunk_low_bit(level) - 1;
    let span_mask: Sid = if span_high_bit >= span_low_bit {
        ((1u64 << (span_high_bit - span_low_bit + 1)) - 1) << span_low_bit
    } else {
        0
    };
    let base = (norm & !LEVEL_MASK) & !span_mask;
    let lo = base | (target as Sid);
    let hi = base | span_mask | (target as Sid);
    (lo, hi)
}

/// Converts a trixel *name* to the inclusive position span it occupies on the HTM curve.
///
/// `lo` zeroes and `hi` saturates every bit below the trixel's own path chunk, level tag
/// included, so `hi` carries level bits 31 — not a legal level — and is self-identifying as
/// a span end. Sibling spans are adjacent; descendant spans nest.
pub fn sid_span(sid: Sid) -> (Sid, Sid) {
    let level = sid_level(sid) as u32;
    assert!(
        level <= MAX_LEVEL as u32,
        "sid_span called on a SID with level {level} > MAX_LEVEL"
    );
    let below: Sid = (1u64 << path_chunk_low_bit(level)) - 1;
    let lo = sid_normalize(sid) & !below;
    (lo, lo | below)
}

/// Names the canonical level-`level` trixel whose span contains curve position `pos`.
pub fn sid_from_position(pos: u64, level: Level) -> Sid {
    assert!(
        level <= MAX_LEVEL,
        "sid_from_position called with level {level} > MAX_LEVEL"
    );
    sid_normalize((pos & !LEVEL_MASK) | level as Sid)
}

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

/// Converts (lat, lon) in degrees to a STARE SID at the given level (0–27).
///
/// Uses the native HTM traversal and SID encoding implementation.
pub fn from_latlon_to_sid(lat: f64, lon: f64, level: Level) -> Result<Sid, String> {
    htm::native_sid_from_latlon(lat, lon, level)
}

/// Returns the representative (lat, lon) for the SID's spatial cell.
///
/// Uses the native HTM cell-centroid implementation.
pub fn sid_to_latlon(sid: Sid) -> Result<LatLon, String> {
    Ok(htm::native_latlon_from_sid(sid))
}

/// The three corners of the trixel `sid` names at its own level, (lat, lon) in degrees.
pub fn sid_to_vertices(sid: Sid) -> [LatLon; 3] {
    htm::native_vertices_from_sid(sid)
}

#[cfg(test)]
mod tests {
    use super::{
        from_latlon_to_sid, sid_children, sid_descendant_range, sid_from_position, sid_level,
        sid_normalize, sid_parent, sid_span, sid_to_latlon, LatLon, Level, Sid, MAX_LEVEL,
    };

    fn assert_latlon_close(actual: LatLon, expected: LatLon, sid: Sid) {
        let tolerance = 1.0e-10;
        assert!(
            (actual.lat_degrees - expected.lat_degrees).abs() <= tolerance,
            "latitude mismatch sid={sid}: actual={actual:?} expected={expected:?}"
        );
        let lon_delta = (actual.lon_degrees - expected.lon_degrees).abs();
        let wrapped_delta = (lon_delta - 360.0).abs();
        assert!(
            lon_delta.min(wrapped_delta) <= tolerance,
            "longitude mismatch sid={sid}: actual={actual:?} expected={expected:?}"
        );
    }

    #[test]
    fn reverse_conversion_ignores_embedded_resolution() {
        let level_27 = 4_151_504_989_081_014_907;
        let expected = sid_to_latlon(level_27).unwrap();

        for level in [0_u64, 1, 6, 12, 20, 27] {
            let sid = (level_27 & !0x1f) | level;
            assert_latlon_close(sid_to_latlon(sid).unwrap(), expected, sid);
        }
    }

    #[test]
    fn reverse_conversion_matches_reference_fixtures() {
        let cases = [
            (
                2_720_299_068_983_199_436,
                -39.999_999_734_924_934,
                285.000_000_035_462_05,
            ),
            (
                54_622_861_192_962_476,
                -50.000_000_317_497_23,
                34.999_999_796_329_156,
            ),
            (
                3_493_821_134_165_395_788,
                40.000_000_064_613_91,
                184.999_999_951_222_5,
            ),
            (
                4_353_204_195_764_972_140,
                -20.000_000_084_821_38,
                5.000_000_063_133_655,
            ),
            (
                1_365_313_878_867_511_692,
                -50.000_000_182_042_974,
                185.000_000_355_580_37,
            ),
            (
                729_547_987_883_623_948,
                -40.000_000_126_424_23,
                135.00000000000000000,
            ),
            (
                2_913_095_160_184_826_700,
                -20.000_000_064_570_31,
                254.999_999_653_763_2,
            ),
            (
                2_250_538_403_737_197_996,
                -79.999_999_660_876_44,
                184.999_999_676_187_66,
            ),
            (
                4_151_504_989_081_014_911,
                30.000_000_122_871_402,
                44.999_999_905_714_98,
            ),
        ];

        for (sid, lat, lon) in cases {
            assert_latlon_close(sid_to_latlon(sid).unwrap(), LatLon::new(lat, lon), sid);
        }
    }

    #[test]
    fn forward_conversion_rejects_level_above_max() {
        assert_eq!(
            from_latlon_to_sid(0.0, 0.0, MAX_LEVEL + 1),
            Err(format!(
                "level must be in [0, {MAX_LEVEL}], got {}",
                MAX_LEVEL + 1
            ))
        );
    }

    #[test]
    fn sid_children_all_have_level_plus_one() {
        for (lat, lon, level) in [(30.0_f64, 45.0_f64, 10_u8), (45.0, 60.0, 0)] {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            for child in sid_children(sid) {
                assert_eq!(sid_level(child), level + 1);
            }
        }
    }

    #[test]
    fn sid_children_are_distinct() {
        let sid = from_latlon_to_sid(30.0, 45.0, 10).unwrap();
        let children = sid_children(sid);
        let unique: std::collections::HashSet<_> = children.iter().collect();
        assert_eq!(unique.len(), 4);
    }

    #[test]
    fn sid_children_parent_of_each_child_is_normalized_original() {
        // sid_parent and sid_children work on normalized SIDs; compare against sid_normalize
        for (lat, lon, level) in [(30.0_f64, 45.0_f64, 10_u8), (45.0, 60.0, 5)] {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            let norm = sid_normalize(sid);
            for child in sid_children(norm) {
                assert_eq!(sid_parent(child), norm, "lat={lat} lon={lon} level={level}");
            }
        }
    }

    fn reverse_corpus() -> [(u64, u8); 3] {
        [
            (4_151_504_989_081_014_892_u64, 12),
            (4_161_865_161_846_704_588_u64, 12),
            (3_643_626_718_498_217_164_u64, 12),
        ]
    }

    #[test]
    fn sid_level_matches_level_used_to_produce_it() {
        let cases = [
            (30.0_f64, 45.0_f64, 0_u8),
            (30.0, 45.0, 6),
            (30.0, 45.0, 12),
            (30.0, 45.0, 20),
            (30.0, 45.0, 27),
            (90.0, 0.0, 12),
            (-90.0, 0.0, 12),
        ];
        for (lat, lon, level) in cases {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            assert_eq!(sid_level(sid), level, "lat={lat} lon={lon} level={level}");
        }
    }

    #[test]
    fn sid_parent_level_is_one_less() {
        let cases = [
            (30.0_f64, 45.0_f64, 12_u8),
            (45.0, 60.0, 12),
            (90.0, 0.0, 5),
            (30.0, 45.0, 27),
            (30.0, 45.0, 1),
        ];
        for (lat, lon, level) in cases {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            let parent = sid_parent(sid);
            assert_eq!(
                sid_level(parent),
                level - 1,
                "lat={lat} lon={lon} level={level}"
            );
        }
    }

    #[test]
    fn sid_parent_of_each_child_is_original() {
        // Round-trip: parent -> children -> parent for each child
        for (lat, lon, level) in [(30.0_f64, 45.0_f64, 10_u8), (45.0, 60.0, 5)] {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            let norm = sid_normalize(sid);
            for child in sid_children(norm) {
                assert_eq!(sid_parent(child), norm, "lat={lat} lon={lon} level={level}");
            }
        }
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
            let roundtrip_sid =
                from_latlon_to_sid(point.lat_degrees, point.lon_degrees, level).unwrap();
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
    fn sid_parent_chain_reaches_distinct_roots_for_different_octants() {
        // One point per real HTM root octant (found by grid search against the
        // checked-in C++ reference fixtures; the rotated root octahedron means
        // axis-aligned guesses don't reliably land in 8 distinct octants).
        let points = [
            (-40.0, -75.0),
            (-50.0, 35.0),
            (40.0, -175.0),
            (-20.0, 5.0),
            (-50.0, -175.0),
            (-40.0, 135.0),
            (-20.0, -105.0),
            (-80.0, -175.0),
        ];
        let mut roots = std::collections::HashSet::new();
        for (lat, lon) in points {
            let mut sid = from_latlon_to_sid(lat, lon, 15).unwrap();
            while sid_level(sid) > 0 {
                sid = sid_parent(sid);
            }
            roots.insert(sid_normalize(sid));
        }
        assert_eq!(
            roots.len(),
            8,
            "expected 8 distinct root SIDs, got {roots:?}"
        );
    }

    #[test]
    fn sid_children_then_normalize_matches_direct_conversion_at_deeper_level() {
        // Walk up from a real deep SID to its level-N ancestor via sid_parent, then
        // back down via sid_children picking the child matching the original path,
        // and confirm it equals the direct conversion at that level.
        for (lat, lon, level) in [
            (30.0_f64, 45.0_f64, 8_u8),
            (-60.0, -120.0, 10),
            (5.0, 179.0, 6),
        ] {
            let deep = from_latlon_to_sid(lat, lon, 20).unwrap();
            let mut ancestor = deep;
            while sid_level(ancestor) > level {
                ancestor = sid_parent(ancestor);
            }
            let expected = sid_normalize(from_latlon_to_sid(lat, lon, level).unwrap());
            assert_eq!(
                sid_normalize(ancestor),
                expected,
                "lat={lat} lon={lon} level={level}"
            );
        }
    }

    #[test]
    fn sid_descendant_range_at_same_level_is_singleton() {
        for (lat, lon, level) in [(30.0_f64, 45.0_f64, 8_u8), (-60.0, -120.0, 12)] {
            let sid = sid_normalize(from_latlon_to_sid(lat, lon, level).unwrap());
            assert_eq!(sid_descendant_range(sid, level), (sid, sid));
        }
    }

    #[test]
    fn sid_descendant_range_bounds_match_exhaustive_child_enumeration() {
        // Recursively enumerate every descendant 2 levels down via sid_children and
        // confirm sid_descendant_range's (lo, hi) exactly bound that set, with no
        // descendant SID falling outside [lo, hi].
        for (lat, lon, level) in [(30.0_f64, 45.0_f64, 6_u8), (-10.0, 170.0, 3)] {
            let sid = sid_normalize(from_latlon_to_sid(lat, lon, level).unwrap());
            let target = level + 2;
            let mut leaves = Vec::new();
            for mid in sid_children(sid) {
                for leaf in sid_children(mid) {
                    leaves.push(leaf);
                }
            }
            leaves.sort_unstable();
            assert_eq!(
                leaves.len(),
                16,
                "expect 4^2 leaf descendants 2 levels down"
            );
            let (lo, hi) = sid_descendant_range(sid, target);
            assert_eq!(lo, leaves[0], "lat={lat} lon={lon} level={level}");
            assert_eq!(
                hi,
                *leaves.last().unwrap(),
                "lat={lat} lon={lon} level={level}"
            );
            assert!(leaves.iter().all(|&leaf| lo <= leaf && leaf <= hi));
        }
    }

    #[test]
    fn sid_descendant_range_extreme_descendants_round_trip_to_ancestor() {
        // The lo/hi bounds should decode (via sid_parent walk-up) back to the
        // same normalized ancestor produced directly at `level`.
        for (lat, lon, level) in [(30.0_f64, 45.0_f64, 8_u8), (5.0, 179.0, 5)] {
            let target = level + 4;
            let expected = sid_normalize(from_latlon_to_sid(lat, lon, level).unwrap());
            let (lo, hi) = sid_descendant_range(expected, target);
            for mut bound in [lo, hi] {
                while sid_level(bound) > level {
                    bound = sid_parent(bound);
                }
                assert_eq!(bound, expected, "lat={lat} lon={lon} level={level}");
            }
        }
    }

    /// A global lat/lon sweep, coarse enough to stay fast but dense enough to
    /// land in every root octant and on both sides of the dateline.
    fn conversion_corpus() -> impl Iterator<Item = (f64, f64)> {
        (0..13)
            .flat_map(|i| (0..17).map(move |j| (-84.0 + 14.0 * i as f64, -180.0 + 21.0 * j as f64)))
    }

    #[test]
    fn converted_sid_at_max_level_is_canonical() {
        // Below MAX_LEVEL the conversion deliberately keeps the full level-27
        // geolocation path, so only a MAX_LEVEL SID is expected to be canonical.
        for (lat, lon) in conversion_corpus() {
            let sid = from_latlon_to_sid(lat, lon, MAX_LEVEL).unwrap();
            assert_eq!(sid, sid_normalize(sid), "lat={lat} lon={lon}");
        }
    }

    #[test]
    fn converted_sid_lies_within_its_own_descendant_range_at_every_level() {
        for (lat, lon) in conversion_corpus() {
            let deep = from_latlon_to_sid(lat, lon, MAX_LEVEL).unwrap();
            for level in 0..=MAX_LEVEL {
                let sid = sid_normalize(from_latlon_to_sid(lat, lon, level).unwrap());
                let (lo, hi) = sid_descendant_range(sid, MAX_LEVEL);
                assert!(
                    lo <= deep && deep <= hi,
                    "lat={lat} lon={lon} level={level}: {deep:#x} outside [{lo:#x}, {hi:#x}]"
                );
            }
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
            (90.0, 0.0, 12, 4017204268405103084),    // North Pole
            (-90.0, 0.0, 12, 2287822011494832620),   // South Pole
            (0.0, 180.0, 12, 1224541119822046252),   // Dateline East
            (0.0, -180.0, 12, 1224541119822046252),  // Dateline West (same as East)
            (45.0, 179.9, 12, 3579381845561153452),  // Near Dateline +
            (45.0, -179.9, 12, 3482127536974863500), // Near Dateline -
            (30.0, 45.0, 12, 4151504989081014892),   // Known reference point
            (-45.0, -90.0, 12, 1849999249447715116), // Southern hemisphere, Prime Meridian West
        ]
    }

    fn multi_level_corpus() -> [(f64, f64, Level, Sid); 5] {
        [
            (30.0, 45.0, 0, 4151504989081014880),  // Level 0 (coarsest)
            (30.0, 45.0, 6, 4151504989081014886),  // Level 6
            (30.0, 45.0, 15, 4151504989081014895), // Level 15 (medium)
            (30.0, 45.0, 20, 4151504989081014900), // Level 20
            (30.0, 45.0, 27, 4151504989081014907), // Level 27 (finest)
        ]
    }

    fn boundary_corpus() -> [(f64, f64, Level, Sid); 4] {
        [
            (-45.0, 90.0, 12, 240124827944819020), // Southern hemisphere, Prime Meridian East
            (45.0, -90.0, 12, 3074436977612200108), // Northern hemisphere, Prime Meridian West
            (45.0, 90.0, 12, 3878447011288842444), // Northern hemisphere, Prime Meridian East
            (90.0, 0.0, 0, 4017204268405103072),   // North Pole level 0
        ]
    }

    #[test]
    fn forward_conversion_handles_poles_and_high_latitudes() {
        for (lat, lon, level, expected_sid) in polar_and_dateline_corpus() {
            let sid = from_latlon_to_sid(lat, lon, level).unwrap();
            assert_eq!(
                sid, expected_sid,
                "forward conversion failed for ({}, {}) at level {}",
                lat, lon, level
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
                "forward conversion failed for ({}, {}) at level {}",
                lat, lon, level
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
                "forward conversion failed for boundary case ({}, {}) at level {}",
                lat, lon, level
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
                "forward conversion not deterministic for ({}, {}) at level {}",
                lat, lon, level
            );
            assert_eq!(
                second, third,
                "forward conversion not deterministic for ({}, {}) at level {}",
                lat, lon, level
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
            let original_sid = from_latlon_to_sid(lat, lon, level).unwrap_or_else(|_| {
                panic!(
                    "forward conversion failed for ({}, {}) at level {}",
                    lat, lon, level
                )
            });

            let coords =
                sid_to_latlon(original_sid).expect("reverse conversion failed for generated SID");

            let roundtrip_sid = from_latlon_to_sid(coords.lat_degrees, coords.lon_degrees, level)
                .expect("roundtrip forward conversion failed");

            assert_eq!(
                original_sid, roundtrip_sid,
                "round-trip conversion failed for ({}, {}) at level {}: {} -> {:?} -> {}",
                lat, lon, level, original_sid, coords, roundtrip_sid
            );
        }
    }

    fn span_corpus() -> Vec<Sid> {
        // A few points in different octants, at every level, so the span
        // tests see every face and every chunk position.
        let points = [
            (0.0, 0.0),
            (45.0, 100.0),
            (-30.0, 200.0),
            (80.0, 350.0),
            (-85.0, 10.0),
        ];
        let mut out = Vec::new();
        for (lat, lon) in points {
            for level in 0..=MAX_LEVEL {
                // from_latlon_to_sid carries the full level-27 path under a coarser tag.
                out.push(sid_normalize(from_latlon_to_sid(lat, lon, level).unwrap()));
            }
        }
        out
    }

    #[test]
    fn sid_span_zeroes_lower_level_bits_and_saturates_upper_level_bits() {
        for sid in span_corpus() {
            let (lo, hi) = sid_span(sid);
            assert_eq!(sid_level(lo), 0, "lo of {sid:#x}");
            assert_eq!(sid_level(hi), 31, "hi of {sid:#x}");
            assert!(lo < hi);
        }
    }

    #[test]
    fn sid_span_at_max_level_covers_exactly_the_32_level_tag_values() {
        for sid in span_corpus()
            .into_iter()
            .filter(|&s| sid_level(s) == MAX_LEVEL)
        {
            let (lo, hi) = sid_span(sid);
            assert_eq!(hi - lo, 31);
        }
    }

    #[test]
    fn sid_span_of_four_children_tiles_parent_span_exactly() {
        for sid in span_corpus()
            .into_iter()
            .filter(|&s| sid_level(s) < MAX_LEVEL)
        {
            let (plo, phi) = sid_span(sid);
            let mut spans: Vec<(Sid, Sid)> =
                sid_children(sid).iter().map(|&c| sid_span(c)).collect();
            spans.sort_unstable();
            assert_eq!(spans[0].0, plo, "first child starts where parent starts");
            assert_eq!(spans[3].1, phi, "last child ends where parent ends");
            for pair in spans.windows(2) {
                assert_eq!(pair[0].1 + 1, pair[1].0, "siblings are adjacent");
            }
        }
    }

    #[test]
    fn sid_span_contains_the_max_level_descendant_range() {
        for sid in span_corpus() {
            let (lo, hi) = sid_span(sid);
            let (dlo, dhi) = sid_descendant_range(sid, MAX_LEVEL);
            assert!(
                lo <= dlo && dhi <= hi,
                "{sid:#x}: span ({lo:#x},{hi:#x}) vs descendants ({dlo:#x},{dhi:#x})"
            );
        }
    }

    #[test]
    fn sid_span_ignores_stale_deeper_path_bits() {
        let stale = from_latlon_to_sid(12.0, 34.0, 6).unwrap();
        let coarse = sid_normalize(stale);
        assert_ne!(stale, coarse);
        assert_eq!(sid_span(stale), sid_span(coarse));
    }

    #[test]
    fn sid_from_position_recovers_sid_from_any_position_in_its_span() {
        for sid in span_corpus() {
            let level = sid_level(sid);
            let (lo, hi) = sid_span(sid);
            assert_eq!(sid_from_position(lo, level), sid);
            assert_eq!(sid_from_position(hi, level), sid);
            assert_eq!(sid_from_position(lo + (hi - lo) / 2, level), sid);
        }
    }

    #[test]
    fn sid_from_position_at_a_finer_level_names_a_descendant() {
        for sid in span_corpus()
            .into_iter()
            .filter(|&s| sid_level(s) < MAX_LEVEL)
        {
            let (lo, hi) = sid_span(sid);
            let leaf = sid_from_position(hi, MAX_LEVEL);
            assert_eq!(sid_level(leaf), MAX_LEVEL);
            let (llo, lhi) = sid_span(leaf);
            assert!(lo <= llo && lhi <= hi);
            assert_eq!(lhi, hi, "position hi is in the last leaf of the span");
        }
    }

    #[test]
    #[should_panic(expected = "> MAX_LEVEL")]
    fn sid_span_rejects_level_above_max() {
        sid_span(0x1F);
    }
}
