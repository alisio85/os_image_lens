//! `os_image_lens` is a dependency-free, `no_std`-first crate that parses **ELF64**
//! images and produces a deterministic **load plan** suitable for bootloaders and kernels.
//!
//! The core goal is to make a very common OS-development task *boring and correct*:
//!
//! - Validate an ELF64 image from a byte slice.
//! - Enumerate `PT_LOAD` segments.
//! - Compute file ranges to copy and the in-memory ranges to zero.
//! - Derive a stable "what to map/copy/zero" plan without allocation.
//!
//! This crate is intentionally strict and small:
//!
//! - Rust edition: **2024**
//! - External dependencies: **none**
//! - Unsafe in this crate: **none**
//!
//! ## What this crate is
//!
//! - A **pure parser** and **planner** for ELF64 binaries (typically kernel images).
//! - A way to keep bootloader and kernel loader code short, explicit, and testable.
//! - A crate that works in `no_std` environments by default.
//!
//! ## What this crate is not
//!
//! - It is **not** an ELF relocator or dynamic loader.
//! - It is **not** a filesystem, block device, or network fetcher.
//! - It does **not** allocate; if you want owned collections, build them outside this crate.
//!
//! ## Minimal example
//!
//! ```rust
//! use os_image_lens::{Elf64, LoadSegmentKind};
//!
//! # fn demo(bytes: &[u8]) -> Result<(), os_image_lens::Error> {
//! let elf = Elf64::parse(bytes)?;
//!
//! for seg in elf.load_segments() {
//!     let seg = seg?;
//!     match seg.kind() {
//!         LoadSegmentKind::CopyFromFile { file_range } => {
//!             let _to_copy = &bytes[file_range.start..file_range.end];
//!         }
//!         LoadSegmentKind::ZeroFill => {
//!             // memsz > filesz: you must zero the tail in memory.
//!         }
//!     }
//! }
//! # Ok(())
//! # }
//! ```
#![no_std]
#![deny(warnings)]
#![forbid(missing_docs)]
#![forbid(unsafe_op_in_unsafe_fn)]
#![forbid(unsafe_code)]

#[cfg(any(test, feature = "std"))]
extern crate std;

mod elf;
mod error;
mod load;
mod util;

pub use elf::{
    Elf64, Elf64Header, ElfDataEncoding, ElfMachine, ElfOsAbi, ElfProgramHeader, ElfType,
};
pub use error::{Error, ErrorKind};
pub use load::{LoadSegment, LoadSegmentKind, SegmentPermissions};
