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

# Regenerate the checked-in C++ reference fixtures under fixtures/.
# Run manually; this is deliberately not a build dependency. Requires the
# prebuilt STARE static library at <stare_dir>/build/src/libSTARE.a.
fixtures stare_dir="../STARE":
  g++ -std=c++11 -O2 -D_BOOL_EXISTS -D__unix \
    -o {{justfile_directory()}}/target/gen_fixtures \
    {{justfile_directory()}}/tools/fixture-gen/gen_fixtures.cpp \
    -I {{stare_dir}}/include {{stare_dir}}/build/src/libSTARE.a
  mkdir -p {{justfile_directory()}}/fixtures
  {{justfile_directory()}}/target/gen_fixtures {{justfile_directory()}}/fixtures
