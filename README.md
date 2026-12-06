# RustSTARE

RustSTARE is the Rust-native rewrite workspace for the STARE spatial indexing core.

It lives alongside the C++ STARE implementation and the Python bindings in `pystare`.

## License and provenance

RustSTARE is distributed under the **GNU General Public License, version 2
only** (`GPL-2.0-only`), without warranty. See [LICENSE](LICENSE).

The implementation includes translations and reimplementations of
[C++ STARE](https://github.com/SpatioTemporal/STARE) and its HTM ancestry;
it is not a clean-room implementation. Upstream attribution and the affected
modules are recorded in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
The `ruststare` Python extension uses the same license. Dependencies retain
their own licenses.

This repository provides source. No wheels or other prebuilt binaries are
published as part of this source release.

## Workspace structure

- `crates/stare-core`: SID primitives, native lat/lon conversion, and SID bit operations
- `crates/stare-geometry`: spherical geometry and hull coverage helpers
- `crates/stare-ranges`: `SidRangeSet` interval type and O(n) set operations
- `crates/stare-bench`: standard-library timing harness for point conversion
- `crates/stare-py`: NumPy-facing Python bindings

## Development setup

On Ubuntu, install the native build prerequisites:

```bash
sudo apt update
sudo apt install -y build-essential cmake curl pkg-config
```

Install Rust through `rustup`, then add the formatter and linter:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
rustup component add rustfmt clippy
```

Fish users should activate the toolchain with:

```fish
source "$HOME/.cargo/env.fish"
```

The `justfile` task runner is optional:

```bash
cargo install just
```

Verify the workspace setup with:

```bash
rustc --version
cargo --version
cargo test --workspace
```

## Python bindings

`crates/stare-py` builds the `ruststare` module (numpy in/out). From a venv:

```bash
pip install maturin
maturin develop --release -m crates/stare-py/Cargo.toml
pytest crates/stare-py/tests
```

## Working conventions

- Keep changes scoped to the owning crate.
- Keep the public API narrow across crate boundaries.
- Treat the C++ STARE implementation as the reference for semantics until the Rust rewrite fully replaces it.

## Common commands

```bash
cargo test
cargo test -p stare-core
cargo bench
cargo clippy --all-targets --all-features -- -D warnings
```

The point-conversion harness uses warm-up iterations and repeated timings
with `std::hint::black_box`. It reports descriptive per-operation timings,
not Criterion confidence intervals or regression significance.
