_list:
    @just --list

toolchain := ""
msrv := ```
    cargo metadata --format-version=1 \
    | jq -r 'first(.packages[] | select(.source == null and .rust_version)) | .rust_version' \
    | sed -E 's/^1\.([0-9]{2})$/1\.\1\.0/'
```
msrv_rustup := "+" + msrv

# deser 0.10 requires Rust 1.88.
msrv_features := ```
    cargo metadata --format-version=1 --no-deps \
    | jq -r '[.packages[] | .name as $pkg | .features | keys[] | "\($pkg)/\(.)"] - ["bytesize/deser-0_10"] | join(",")'
```

# Check project.
[group("lint")]
check: check-ci clippy

# Check formatting in CI.
[group("lint")]
check-ci:
    just --fmt --check
    oxfmt --check
    cargo +nightly fmt -- --check

# Format project.
[group("lint")]
fmt:
    just --fmt
    oxfmt --write
    cargo +nightly fmt

# Update READMEs from crate root documentation.
[group("lint")]
update-readme:
    cargo rdme --workspace-project bytesize --force
    cargo rdme --workspace-project bytesize-rate --force
    oxfmt --write crates/bytesize/README.md crates/bytesize-rate/README.md

# Lint workspace with Clippy.
[group("lint")]
clippy:
    cargo clippy --workspace --all-targets --no-default-features
    cargo clippy --workspace --all-targets --all-features

# Test workspace.
[group("test")]
test features="--all-features":
    cargo {{ toolchain }} nextest run --workspace --no-default-features
    cargo {{ toolchain }} nextest run --workspace {{ features }}
    cargo {{ toolchain }} test --doc --workspace {{ features }}
    RUSTDOCFLAGS="-D warnings" cargo {{ toolchain }} doc --workspace --no-deps {{ features }}

# Downgrade dev-dependencies necessary to run MSRV checks/tests.
[private]
downgrade-for-msrv:
    # No downgrades currently necessary.
    # cargo update -p=foo --precise=x.y.z # next ver: 1.XX

# Test workspace using MSRV.
[group("test")]
test-msrv:
    @just toolchain={{ msrv_rustup }} downgrade-for-msrv
    @just toolchain={{ msrv_rustup }} test --features={{ msrv_features }}

# Test workspace and generate Codecov coverage file
[group("test")]
test-coverage-codecov:
    cargo {{ toolchain }} llvm-cov --workspace --all-features --codecov --output-path codecov.json

# Test workspace and generate LCOV coverage file
[group("test")]
test-coverage-lcov:
    cargo {{ toolchain }} llvm-cov --workspace --all-features --lcov --output-path lcov.info

# Build crate for a no-std target.
build-no-std:
    cargo build --target=thumbv6m-none-eabi --manifest-path=./ensure-no-std/Cargo.toml

# Document crates in workspace.
[group("docs")]
doc *args:
    RUSTDOCFLAGS="--cfg=docsrs -Dwarnings" cargo +nightly doc --workspace --all-features {{ args }}
