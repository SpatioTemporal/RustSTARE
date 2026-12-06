# Copyright, license and provenance

RustSTARE modifications and Rust/Python implementation:
Copyright (C) 2026 Niklas Griessbaum.

RustSTARE is distributed under the GNU General Public License, version 2
only (`GPL-2.0-only`). The complete license is in [LICENSE](LICENSE).
This program is distributed without any warranty, including the implied
warranties of merchantability or fitness for a particular purpose.

## C++ STARE and HTM

RustSTARE includes translations and reimplementations of algorithms from
[C++ STARE](https://github.com/SpatioTemporal/STARE), whose root license
states GNU GPLv2, and the Hierarchical Triangular Mesh (HTM) implementation
from which STARE derives. It is not a clean-room implementation.

The reference source for this attribution is C++ STARE commit
`64af4c547b900fb63d616c50a0c183f8e392b374`:

- [`src/SpatialIndex.cpp`](https://github.com/SpatioTemporal/STARE/blob/64af4c547b900fb63d616c50a0c183f8e392b374/src/SpatialIndex.cpp):
  root triangles, subdivision and point classification inform
  `crates/stare-core/src/htm.rs` and
  `crates/stare-geometry/src/geometry.rs`.
- [`src/RangeConvex.cpp`](https://github.com/SpatioTemporal/STARE/blob/64af4c547b900fb63d616c50a0c183f8e392b374/src/RangeConvex.cpp):
  spherical constraints and full/reject/partial traversal inform
  `crates/stare-geometry/src/convex.rs` and
  `crates/stare-geometry/src/htm.rs`.
- [`src/STARE.cpp`](https://github.com/SpatioTemporal/STARE/blob/64af4c547b900fb63d616c50a0c183f8e392b374/src/STARE.cpp):
  the rotated root octahedron informs the core and geometry modules.

The following upstream copyright notices are retained:

```text
Copyright (C) 2000 Peter Z. Kunszt, Alex S. Szalay, Aniruddha R. Thakar
The Johns Hopkins University

Copyright (C) 2019 Rilee Systems Technologies LLC
```

The HTM source identifies Peter Z. Kunszt as author, based on A. Szalay's
code, and records modifications by Dennis C. Dinge and Gyorgy Fekete.
STARE.cpp identifies Michael Lee Rilee as author.

The Rust modules are modified implementations, not the original C++ files.
Changes include native Rust types, STARE SID encoding, validation,
sorted-vector interval storage and independently specified correctness
tests. The module notices identify the modification date.

`tools/fixture-gen/gen_fixtures.cpp` links an external C++ STARE installation
to generate the checked-in reference TSV fixtures. The Rust libraries and
Python extension do not link C++ STARE. This repository does not vendor the
upstream ERFA or CUTE libraries.

## Dependencies

Cargo and Python dependencies are separately licensed. Their license
expressions and source locations are available from Cargo metadata and the
respective distributions. In particular, `target-lexicon`, used through
the Python binding's build dependencies, declares
`Apache-2.0 WITH LLVM-exception`, not plain Apache-2.0; see the dependency's
license and [LLVM exception](https://llvm.org/LICENSE.txt).
