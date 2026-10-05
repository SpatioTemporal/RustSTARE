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
