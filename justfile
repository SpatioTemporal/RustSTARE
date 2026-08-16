default:
  cargo test

check:
  cargo fmt --all --check
  cargo clippy --all-targets --all-features -- -D warnings

fmt:
  cargo fmt --all

test:
  cargo test

bench:
  cargo bench

core-test:
  cargo test -p stare-core

geometry-test:
  cargo test -p stare-geometry

index-test:
  cargo test -p stare-index
