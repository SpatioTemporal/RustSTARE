# Changelog

Notable changes to RustSTARE. Newest first.

One of the stated goals of the Rust rewrite is to find bugs in (or inherited
from) the C++ STARE reference, so defect entries below record not just the fix
but **how it was found** and **why existing tests missed it**. That second
question has been the more useful one so far.

## Unreleased

### Fixed

- Polygon coverage silently removed non-adjacent repeated vertices, accepting
  non-simple rings as different polygons. A review of the polygon acceptance
  criteria found this; earlier invalid-ring tests covered crossings but not
  repeated vertices. Consecutive and closing duplicates remain permitted.

### Source distribution

- Added GPL-2.0-only license metadata, the license text and STARE/HTM
  provenance and copyright notices. Package metadata now inherits the
  workspace license and points to this repository. Source-distribution
  inspection found that the previous workspace license was not inherited;
  earlier tests exercised behavior rather than package license metadata.
- Replaced the Criterion point-conversion benchmarks with a standard-library
  timing harness. This removes Criterion's Apache-2.0-only transitive
  dependencies; the replacement reports descriptive repeated timings rather
  than statistical regression analysis.

### Added

#### Non-convex spherical polygon covers

`stare-geometry::polygon_boundary` and `ruststare.polygon_cover` now cover simple
great-circle polygons by gnomonic projection, ear clipping, and convex boundary
triangles. Either ring orientation is accepted; clockwise input is reversed before
triangulation. Wide, self-intersecting, degenerate, and non-finite polygons return
errors. The implementation is semantically tested for false negatives and exact
parity with the convex path.

#### Interval primitives for the manifest build and query paths

`SidRangeSet` gains the four operations traced from the virtual-DGGS-zarr
consumer back into RustSTARE, all pure position-space interval logic and
property-tested against brute-force oracles:

- `from_sids` now accepts SIDs at any mix of levels and returns their
  coalesced span cover (pystare `to_compressed_range`).
- `intersects(&a, &b) -> bool` — early-exit per-chunk predicate.
- `contains_sid(sid)` / `contains_sids(&[sid])` — per-IFOV post-filter;
  true only when the trixel's whole span lies in one interval.
- `to_flat()` / `from_flat()` — `[lo, hi, lo, hi, …]` wire format, with
  strict decoding (`FlatFormatError`).

`stare-core` gains the single name→position boundary: `sid_span` and its
inverse `sid_from_position`.

#### `stare-py`: numpy bindings (`ruststare`)

A `cdylib` crate wrapping public functions for the virtualizarr-dggs
consumer: `latlon_to_sid` (rayon over arrays), `sid_span`, `convex_cover`,
and the interval oracle `cover_from_sids` / `coalesce` / `intersects` /
`contains_sids`, all `(n, 2) uint64` in and out. No new STARE capability.
SID inputs are checked for bits 63:62 and levels, and coordinates for
finiteness and range, before reaching core code; see the `convex_cover` fix
below for the case that initially slipped through.
Build with `maturin develop -m crates/stare-py/Cargo.toml` inside a venv.

### Changed

#### Covers are position spans, not level-tagged SIDs

`SidRangeSet` intervals produced by the HTM traversal were single-level SIDs
`(base | L, base | mask | L)`, with the target level `L` in the low 5 bits of
both ends. That ordering is only meaningful at constant resolution: a
level-27 point inside the *last* leaf of such an interval compares greater
than `hi` (its tag 27 exceeds `L`), so any mixed-level containment test would
have silently dropped data at the top edge of every interval.

Traversal now emits `stare_core::sid_span` for each accepted trixel — lower
bound zeroed and upper bound saturated below the trixel's own path chunk,
level tag included (`hi` carries level bits 31, matching the C++ terminator
convention). A FULL trixel no longer expands to `target_level`; its own span
already covers every descendant, and coalescing is exact.

Why no test caught it: every operation so far compared covers at one
resolution. The semantic property tests reconciled levels by expanding both
sides to level 27 before comparing, which hid the encoding mismatch rather
than exercising it. The mixed-level primitives (`contains_sid`, multi-level
`from_sids`) are the first consumers that cannot work on the old encoding.

#### Quadratic range accumulation in HTM traversal

`traverse_node` merged each child's result into an accumulator with
`SidRangeSet::union`, which allocates a fresh `Vec` and copies the whole
accumulator on every call — quadratic in the number of emitted ranges, and paid
once per interior node of the traversal. It now appends into a single
`Vec<(Sid, Sid)>` (`collect_node_ranges`) that the top-level `traverse`
coalesces once via `SidRangeSet::from_ranges`.

The prior write-up asserted, by reasoning only, that traversal emits ranges in
ascending, disjoint order. That is now **measured** by
`collect_node_ranges_emits_ascending_disjoint_ranges`, over three polygons ×
levels 1–6 × both `include_partial` settings. It holds: `root_sids` and
`sid_children` are both ascending in SID order, and every emitted range carries
the same level field (`target_level`), so integer order equals path order.

Full `cargo test` in debug went from ~230 s to ~8 s, almost all of it from
`traverse_never_recurses_past_max_level`. That test bought a single
"does not panic" assertion with a complete level-27 traversal; it is replaced
by `collect_node_ranges_at_max_level_emits_the_leaf_instead_of_subdividing`,
a direct unit test on the recursion guard. Both new tests were mutation-checked
(weaken the guard to `level > target_level`; reverse the child visit order).

- *Found by:* profiling which test dominated the suite, not by a failure.
- *Missed because:* no test asserted anything about traversal's emission order
  or cost, and the coverage results were correct either way.

### Fixed

#### Normalised-noise false rejection of genuinely convex fine polygons

`build_constraints`'s convexity check normalised each edge's cross product
before testing `normal.dot(p) < -1e-12`. Normalising divides by the cross
product's magnitude, which is on the order of the edge length; for an edge of
~4e-5 rad the ~1e-16 absolute rounding error in the cross product is amplified
to ~1e-12, large enough to make a vertex spuriously fail its own edge's
half-space. A genuinely convex, counter-clockwise ring was then rejected as
`"polygon is not convex and counter-clockwise"`.

The check now tests the un-normalised triple product `cross.dot(p)` against a
fixed absolute tolerance (`-1e-15`), appropriate for unit-vector arithmetic
where the error is a few ulp regardless of edge length. The `HalfSpace`
normal returned to callers is still normalised; only the validation path
changed.

- *Found by:* `virtualizarr-dggs`'s final-review probe of `build(...)` at fine
  dilation levels (≥16), where `dilated_hull_ring` rings each hull vertex with
  a regular octagon of angular circumradius δ/cos(π/8), δ = 2·cell_radius at
  that dilation level — edges ~4e-5 rad long at level 16, shorter at 17–20.
  `convex_cover` raised `ValueError: polygon is not convex and
  counter-clockwise` for the `mid` test swath and a 203×271 MODIS-like chunk.
- *Missed because:* every existing `stare-geometry` polygon test (including
  the clockwise/non-convex rejection tests this defect's own fix touches) used
  edges several degrees long, orders of magnitude above where normalisation
  noise approaches 1e-12 — a scale gap, not a self-consistency gap.

#### Silently wrong covers from clockwise polygons and non-finite vertices

`convex_boundary`/`convex_interior` built one half-space per edge as
`start × end`, which encodes the counter-clockwise convention, but never
checked that the ring actually was CCW and convex. A clockwise ring inverts
every half-space: the 30–40°N, 110–120°W box reversed to clockwise order
returned 105 intervals that did **not** contain the interior point
(35°, −115°). Separately, the `ruststare.convex_cover` binding validated only
lengths and level, so lat = NaN, lat = 95, lon = 400 and lon = ∞ all returned
non-empty covers without error (and in debug builds a NaN vertex tripped the
`Vec3::normalize` `debug_assert` across the FFI).

`build_constraints` now rejects any ring in which some vertex lies outside
some edge's half-space (`"polygon is not convex and counter-clockwise"`), and
`convex_cover` shares `latlon_to_sid`'s coordinate validation (finite,
lat ∈ [−90, 90], lon ∈ [−180, 360]).

- *Found by:* the final whole-branch review of the `stare-py` bindings.
- *Missed because:* every existing test used well-formed CCW polygons with
  in-range coordinates — a self-consistency gap; no test asked what happens
  when the documented precondition is violated.

#### Antipodal false positive in spherical arc intersection (`ad025a9`)

`great_circle_segments_intersect` used the planar segment-straddle test: each
segment's endpoints lie on opposite sides of the other segment's plane. On a
sphere that is necessary but **not sufficient** — two great circles meet at a
pair of *antipodal* points, and the straddle test is satisfied at either one.
An arc on the far side of the sphere therefore reported a false crossing.

`classify_trixel` consequently marked trixels antipodal to the polygon as
`Partial`, so `convex_boundary` covered regions on the opposite side of the
Earth. For a polygon centred at (0°, 179°) at level 4, the Rust cover had 8
intervals against the C++ reference's 4; the extras decoded to roughly
(−1.3°, 351°) and (6.9°, 0.4°).

This was a **false-positive correctness bug, not merely over-fetch**: a
SID-membership post-filter tests each record's SID against the query cover, so
records from the antipodal region would have been accepted as matches.

The fix computes the actual crossing point and requires it to lie on both arcs,
testing both antipodal candidates.

- *Found by:* the new C++ reference hull fixtures, on first run.
- *Missed because:* every `stare-geometry` test was self-consistency only —
  all 27 passed both before and after the fix.

#### Hull covers emitted one resolution level too coarse (`82310da`)

`stare-geometry::root_sids()` rooted traversal at level 1, so the traversal
reached label level *N* after only *N*−1 subdivisions, while the conversion
path reaches level *N* after *N*. Emitted SIDs therefore carried level fields
that disagreed with their own path bits, and covers were one level coarser than
requested. Roots are level 0 (the 3-bit face field), not level 1.

- *Found by:* knock-on analysis while fixing the encoding off-by-one below.
- *Missed because:* self-consistency tests again — all 27 passed before and
  after.

#### SID path-chunk bit off-by-one (`82310da`)

`path_chunk_low_bit` was `61 - 2*level`, which treated the face field's low two
bits as "level 1" and the hemisphere bit alone as "level 0". That shifted every
SID bit operation one level relative to the conversion, which writes the face at
bits 61:59 and then subdivision *k* at bit `59 - 2k`. The real level-27 chunk at
bits 6:5 fell outside every mask.

Measured over 40,000 level-27 conversions: **29,944 (75%) were non-canonical**
(`sid != sid_normalize(sid)`) and the same 29,944 fell **outside their own**
`sid_descendant_range`. A `contains` predicate built on this would have silently
dropped about 75% of level-27 records.

Correct layout:

```
[63:62] unused | [61:59] face = level 0 | [58:7] path | [6:5] level 27 | [4:0] level
```

- *Found by:* a C++ spike comparing `STARE::ValueFromLatLonDegrees` bit patterns
  against the Rust conversion over a 200×200 global grid.
- *Missed because:* no test crossed the conversion/bit-operation boundary, and
  none checked canonicality after a conversion. All 28 `stare-core` tests
  passed.

### Added

- **Implementation-independent coverage property tests** for hull coverage:
  conservativeness (every interior point is covered), tightness (nothing far
  outside the polygon is covered), interior soundness, interior ⊆ boundary, and
  refinement monotonicity across levels. These are checked against the
  definition of coverage, not against any other implementation, and they
  establish a layer of authority above C++ parity — the C++ reference can
  itself be wrong.

  Verified by mutation: re-introducing the antipodal defect makes the tightness
  property fail on its own, with no reference to C++.

- **C++ reference fixture generator** (`9610040`) at
  `tools/fixture-gen/gen_fixtures.cpp`, run manually via `just fixtures`. It
  links the prebuilt STARE static library and emits checked-in fixtures under
  `fixtures/`. Deliberately *not* a build dependency and *not* a `build.rs`.
  Output is deterministic.
- **Point conversion parity tests** — 6,384 (lat, lon, level) cases from a
  global sweep plus poles and dateline, at every level 0–27. Rust matches the
  C++ reference bit-for-bit on both forward and reverse conversion.
- **Hull coverage parity tests** — 4 polygons (mid-latitude, dateline-crossing,
  polar, southern) at levels 4–10. This is the first time hull coverage has been
  compared against the C++ reference at all.

  C++ `ConvexHull` runs with `varlen=true` and returns unsorted
  *multi-resolution* trixels, while Rust returns a `SidRangeSet` at a single
  level. Both sides are reduced to canonical path-space intervals — drop the 5
  level bits, zero-fill descendant bits for `lo` and one-fill for `hi` — then
  sorted and coalesced. That representation is independent of the level each
  trixel was emitted at.
- **Encoding invariant tests** in `stare-core`: a converted SID is canonical at
  `MAX_LEVEL`, and a converted SID lies within its own `sid_descendant_range` at
  every level. These are the two tests whose absence hid the off-by-one.

### Changed

- C++ hull parity is no longer asserted as plain equality. Divergences are
  routed through a `KNOWN_DIVERGENCES` list requiring a written justification,
  and the failure message directs the reader to the semantic properties to
  decide which implementation is correct. The C++ implementation is a
  reference, not an oracle; asserting equality against it would have locked any
  C++ defect into RustSTARE and made fixing it look like a regression.
  The list is currently empty — no C++ defect has been confirmed.
- The three-layer test hierarchy and the translation
  policy: reimplement from semantics, conform on encoding, never tune a
  tolerance to make fixtures pass.
- Bits 6:5 are the
  legitimate level-27 path chunk.
- `stare-core`'s module doc now describes the real bit layout (level 0 is the
  3-bit face field, not the hemisphere bit alone).
- Removed the `justfile`'s `index-test` recipe, which referenced a `stare-index`
  crate that no longer exists.

### Known issues

- `convex_interior` has no C++ counterpart wired up. `STARE::ConvexHull` is
  boundary-inclusive (equivalent to `convex_boundary`); interior-only parity
  needs `RangeConvex::intersect`'s `hrInterior` out-parameter directly.
- Hull fixtures stop at level 10. Every call site in the C++ repository uses
  level 16 or below, and level-27 hulls are likely intractable (boundary
  recursion is 22 levels deep and `varlen=true` records every trixel it
  decides on).
- `traverse_never_recurses_past_max_level` takes ~230 s in debug and dominates
  a full `cargo test`. Cause: `SidRangeSet::union` reallocates per partial merge
  during boundary recursion, which is quadratic in boundary trixel count.

### Notes on precision

Conversion deliberately preserves the full level-27 geolocation path and varies
only the embedded level in the low 5 bits, matching C++ `atLevel(level, true)`.
A SID below `MAX_LEVEL` is therefore **not** canonical by design;
`sid_normalize` is the explicit operation for clearing path bits below the
declared level.
