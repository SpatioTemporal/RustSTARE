from pathlib import Path

import numpy as np
import pytest

import ruststare

POINTS_FIXTURE = Path(__file__).parent / "../../../fixtures/points.tsv"


def test_sid_span_zeroes_lo_and_saturates_hi_below_the_path_chunk():
    # Level-0 face 3: face field bits 61:59 = 3, everything below is "below the chunk".
    face3_level0 = np.array([(3 << 59) | 0], dtype=np.uint64)
    spans = ruststare.sid_span(face3_level0)
    assert spans.dtype == np.uint64 and spans.shape == (1, 2)
    lo, hi = int(spans[0, 0]), int(spans[0, 1])
    assert lo == 3 << 59
    assert hi == (3 << 59) | ((1 << 59) - 1)
    assert hi & 0x1F == 31  # saturated level bits are self-identifying


def test_sid_span_rejects_level_above_27():
    with pytest.raises(ValueError, match="level"):
        ruststare.sid_span(np.array([(3 << 59) | 28], dtype=np.uint64))


def test_sid_span_rejects_bits_63_62_set():
    with pytest.raises(ValueError, match="63:62"):
        ruststare.sid_span(np.array([(1 << 62) | 5], dtype=np.uint64))


def test_sid_span_of_empty_input_is_shape_0_2():
    assert ruststare.sid_span(np.zeros(0, dtype=np.uint64)).shape == (0, 2)


def test_latlon_to_sid_matches_level_and_is_deterministic():
    lat = np.array([0.0, 45.0, -89.9], dtype=np.float64)
    lon = np.array([0.0, 90.0, 179.0], dtype=np.float64)
    a = ruststare.latlon_to_sid(lat, lon, 12)
    b = ruststare.latlon_to_sid(lat, lon, 12)
    assert a.dtype == np.uint64 and a.shape == (3,)
    assert np.array_equal(a, b)
    assert np.all((a & np.uint64(0x1F)) == 12)


def test_latlon_to_sid_cell_contains_the_point_at_every_coarser_level():
    lat = np.array([34.4, -12.0], dtype=np.float64)
    lon = np.array([-119.7, 200.0], dtype=np.float64)
    fine = ruststare.sid_span(ruststare.latlon_to_sid(lat, lon, 20))
    coarse = ruststare.sid_span(ruststare.latlon_to_sid(lat, lon, 8))
    assert np.all(coarse[:, 0] <= fine[:, 0]) and np.all(fine[:, 1] <= coarse[:, 1])


def test_latlon_to_sid_matches_cpp_reference_fixture():
    rows = np.loadtxt(POINTS_FIXTURE, comments="#", delimiter="\t", dtype=str)
    assert len(rows) > 0
    lat, lon = rows[:, 0].astype(np.float64), rows[:, 1].astype(np.float64)
    level, sid = rows[:, 2].astype(np.uint8), rows[:, 3].astype(np.uint64)
    for lv in np.unique(level):
        sel = level == lv
        got = ruststare.latlon_to_sid(lat[sel], lon[sel], int(lv))
        assert np.array_equal(got, sid[sel]), f"level {lv}"


def test_latlon_to_sid_rejects_bad_input():
    with pytest.raises(ValueError):
        ruststare.latlon_to_sid(np.array([0.0]), np.array([0.0, 1.0]), 5)
    with pytest.raises(ValueError):
        ruststare.latlon_to_sid(np.array([np.nan]), np.array([0.0]), 5)
    with pytest.raises(ValueError):
        ruststare.latlon_to_sid(np.array([90.5]), np.array([0.0]), 5)
    with pytest.raises(ValueError):
        ruststare.latlon_to_sid(np.array([0.0]), np.array([0.0]), 28)


def test_convex_cover_contains_every_interior_point():
    lat = np.array([30.0, 30.0, 40.0, 40.0])
    lon = np.array([-120.0, -110.0, -110.0, -120.0])
    cover = ruststare.convex_cover(lat, lon, 8)
    assert cover.dtype == np.uint64 and cover.ndim == 2 and cover.shape[1] == 2
    assert np.all(cover[1:, 0] > cover[:-1, 1] + np.uint64(1))  # canonical
    rng = np.random.default_rng(0)
    # Edges are great circles: the south edge bows poleward to ~30.1 deg, so sample above it.
    plat = rng.uniform(30.2, 40.0, 5000)
    plon = rng.uniform(-120.0, -110.0, 5000)
    pts = ruststare.sid_span(ruststare.latlon_to_sid(plat, plon, 20))
    idx = np.searchsorted(cover[:, 0], pts[:, 0], side="right") - 1
    assert np.all(idx >= 0) and np.all(cover[idx, 1] >= pts[:, 1])


BOX_LAT = np.array([30.0, 30.0, 40.0, 40.0])
BOX_LON = np.array([-120.0, -110.0, -110.0, -120.0])


def test_convex_cover_rejects_clockwise_ring():
    with pytest.raises(ValueError, match="counter-clockwise"):
        ruststare.convex_cover(BOX_LAT[::-1].copy(), BOX_LON[::-1].copy(), 8)


def test_convex_cover_rejects_nan_vertex():
    lat = BOX_LAT.copy()
    lat[2] = np.nan
    with pytest.raises(ValueError, match="coordinate 2"):
        ruststare.convex_cover(lat, BOX_LON, 8)


def test_convex_cover_rejects_latitude_above_90():
    lat = BOX_LAT.copy()
    lat[2] = 95.0
    with pytest.raises(ValueError, match="coordinate 2"):
        ruststare.convex_cover(lat, BOX_LON, 8)


def test_convex_cover_rejects_degenerate_polygon():
    with pytest.raises(ValueError):
        ruststare.convex_cover(np.array([0.0, 1.0]), np.array([0.0, 1.0]), 5)


def test_polygon_cover_l_shape_notch_and_orientation():
    lat = np.array([0.0, 0.0, 1.0, 1.0, 3.0, 3.0])
    lon = np.array([0.0, 4.0, 4.0, 1.0, 1.0, 0.0])
    cover = ruststare.polygon_cover(lat, lon, 10)
    assert cover.dtype == np.uint64
    assert cover.ndim == 2 and cover.shape[1] == 2
    assert np.all(cover[1:, 0] > cover[:-1, 1] + np.uint64(1))

    reverse = ruststare.polygon_cover(lat[::-1].copy(), lon[::-1].copy(), 10)
    assert np.array_equal(cover, reverse)

    inside = ruststare.latlon_to_sid(np.array([0.5]), np.array([0.5]), 20)
    notch = ruststare.latlon_to_sid(np.array([2.0]), np.array([2.0]), 20)
    inside_span = ruststare.sid_span(inside)[0]
    notch_span = ruststare.sid_span(notch)[0]
    idx = np.searchsorted(cover[:, 0], inside_span[0], side="right") - 1
    assert idx >= 0 and cover[idx, 1] >= inside_span[1]
    idx = np.searchsorted(cover[:, 0], notch_span[0], side="right") - 1
    assert idx < 0 or cover[idx, 1] < notch_span[0]


@pytest.mark.parametrize(
    ("lat", "lon", "level"),
    [
        (np.array([0.0, 1.0]), np.array([0.0, 1.0]), 8),
        (np.array([0.0, np.nan, 1.0]), np.array([0.0, 1.0, 1.0]), 8),
        (np.array([0.0, 95.0, 1.0]), np.array([0.0, 1.0, 1.0]), 8),
        (np.array([0.0, 0.0, 2.0, 2.0]), np.array([0.0, 2.0, 0.0, 2.0]), 8),
        (np.array([0.0, 0.0, 1.0, 1.0, 0.0, 2.0]), np.array([0.0, 2.0, 2.0, 0.0, 0.0, 0.0]), 10),
        (np.array([0.0, 1.0, 0.0]), np.array([0.0, 1.0, 1.0]), 28),
    ],
)
def test_polygon_cover_errors(lat, lon, level):
    with pytest.raises(ValueError):
        ruststare.polygon_cover(lat, lon, level)


def _sid(lat, lon, level):
    return ruststare.latlon_to_sid(np.array([lat]), np.array([lon]), level)[0]


def test_cover_from_sids_folds_descendant_into_ancestor():
    parent = _sid(10.0, 10.0, 6)
    child = _sid(10.0, 10.0, 12)
    cover = ruststare.cover_from_sids(np.array([child, parent], dtype=np.uint64))
    assert np.array_equal(cover, ruststare.sid_span(np.array([parent], dtype=np.uint64)))


def test_coalesce_merges_adjacent_and_overlapping_raw_spans():
    spans = np.array([[10, 20], [21, 30], [25, 40], [50, 60]], dtype=np.uint64)
    expected = np.array([[10, 40], [50, 60]], dtype=np.uint64)
    assert np.array_equal(ruststare.coalesce(spans), expected)


def test_intersects_is_true_only_on_overlap():
    a = np.array([[10, 20], [40, 50]], dtype=np.uint64)
    assert ruststare.intersects(a, np.array([[20, 25]], dtype=np.uint64))
    assert not ruststare.intersects(a, np.array([[21, 39]], dtype=np.uint64))
    assert not ruststare.intersects(a, np.zeros((0, 2), dtype=np.uint64))


def test_contains_sids_requires_whole_span_inside_one_interval():
    parent = _sid(10.0, 10.0, 6)
    child = _sid(10.0, 10.0, 12)
    cover = ruststare.sid_span(np.array([child], dtype=np.uint64))
    got = ruststare.contains_sids(cover, np.array([child, parent], dtype=np.uint64))
    assert got.tolist() == [True, False]


def test_contains_sids_rejects_non_canonical_cover():
    with pytest.raises(ValueError):
        ruststare.contains_sids(np.array([[20, 10]], dtype=np.uint64), np.array([0], dtype=np.uint64))
