import numpy as np
import pytest

import ruststare

MAX_LEVEL = 27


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


def test_latlon_to_sid_rejects_bad_input():
    with pytest.raises(ValueError):
        ruststare.latlon_to_sid(np.array([0.0]), np.array([0.0, 1.0]), 5)
    with pytest.raises(ValueError):
        ruststare.latlon_to_sid(np.array([np.nan]), np.array([0.0]), 5)
    with pytest.raises(ValueError):
        ruststare.latlon_to_sid(np.array([90.5]), np.array([0.0]), 5)
    with pytest.raises(ValueError):
        ruststare.latlon_to_sid(np.array([0.0]), np.array([0.0]), 28)
