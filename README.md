# RustSTARE

RustSTARE is the Rust-native rewrite workspace for the STARE spatial indexing core.

It lives alongside the C++ STARE implementation and the Python bindings in `pystare`.

## Workspace structure

- `crates/stare-core`: SID primitives, lat/lon conversion, and the FFI bridge to the reference STARE implementation
- `crates/stare-geometry`: spherical geometry and hull coverage helpers
- `crates/stare-ranges`: `SidRangeSet` interval type and O(n) set operations
- `crates/stare-bench`: Criterion benchmarks for the Rust implementation

## Working conventions

- Keep changes scoped to the owning crate.
- Keep the public API narrow across crate boundaries.
- Treat the C++ STARE implementation as the reference for semantics until the FFI layer is fully replaced.


## Common commands

```bash
cargo test
cargo test -p stare-core
cargo bench
cargo clippy --all-targets --all-features -- -D warnings
```
