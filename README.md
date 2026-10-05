# RustSTARE

RustSTARE is the Rust-native rewrite workspace for the STARE spatial indexing core.

It lives alongside the C++ STARE implementation and the Python bindings in `pystare`.

## Workspace structure

- `crates/stare-core`: SID primitives, native lat/lon conversion, and SID bit operations
- `crates/stare-geometry`: spherical geometry and hull coverage helpers
- `crates/stare-ranges`: `SidRangeSet` interval type and O(n) set operations
- `crates/stare-bench`: Criterion benchmarks for the Rust implementation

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
