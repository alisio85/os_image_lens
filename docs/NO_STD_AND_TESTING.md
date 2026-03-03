# no_std and Testing

`os_image_lens` is `no_std` by default and does not allocate.

This document explains what that means for integration and for testing.

## 1) no_std behavior

- The crate uses `#![no_std]`.
- Parsing is done using `core` only.
- No OS APIs, I/O, or filesystem access is assumed.

This makes the crate usable in:

- kernels
- bootloaders
- firmware-like environments
- `no_std` test harnesses

## 2) The `std` feature

The crate exposes an optional `std` feature for host-side tooling.

Currently it is mainly used to implement `std::error::Error` for the crate error type.

Enabling `std` does not change parsing semantics.

## 3) Unit tests

Unit tests are written as normal Rust tests and therefore run on the host using `std`.

This is a common pattern for `no_std` crates:

- the crate stays `no_std` for library consumers
- tests still run in `std` mode to allow `Vec`, collection helpers, etc.

## 4) Recommended test strategy for loaders

If you build a loader that uses this crate, consider testing at multiple levels:

1. **Unit tests** for your memory mapping / copy / zero logic (pure functions where possible).
2. **Golden-file tests** with a few known ELF images to ensure real-world compatibility.
3. **Property tests / fuzzing** (outside this crate) for “never panic, never overrun, never overflow”.

This crate is designed so that:

- all parsing is bounds checked
- error categories are stable and matchable

