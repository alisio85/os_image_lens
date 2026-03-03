# CI and Release

This crate includes GitHub workflows designed for:

- strict correctness (format + clippy + tests)
- safe publishing to crates.io via tags

## 1) Continuous integration

Workflow: `.github/workflows/ci.yml`

On every push and pull request it runs:

- `cargo fmt --all -- --check`
- `cargo build --no-default-features` (no_std build)
- `cargo build --features std` (host build)
- `cargo test --all --features std`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo doc --no-deps --all-features`

This matches the crate policy:

- no warnings allowed (clippy uses `-D warnings`)
- documentation must build

## 2) Publishing

Workflow: `.github/workflows/publish.yml`

Trigger:

- tag pushes matching `v*` (for example `v0.1.0`)

Steps:

- run the same checks as CI
- `cargo publish` with `CARGO_REGISTRY_TOKEN` secret

## 3) Required secrets

Configure this repository secret in GitHub:

- `CARGO_REGISTRY_TOKEN`: a crates.io API token with publish permission

## 4) doc.rs

doc.rs automatically builds docs for published crates.

This crate is:

- dependency-free
- `no_std` by default

So doc.rs builds should be straightforward.

## 5) Suggested release routine

1. Update version in `Cargo.toml`.
2. Ensure CI is green on `main`.
3. Create an annotated tag `vX.Y.Z`.
4. Push the tag to GitHub.
5. Let the publish workflow publish to crates.io.

