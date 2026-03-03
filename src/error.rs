//! Error model for `os_image_lens`.
//!
//! This crate is designed to be usable in `no_std` contexts, so the error type is:
//!
//! - small (`Copy`)
//! - allocation-free
//! - stable and matchable (via an explicit [`ErrorKind`])
//!
//! Many error variants include an `offset` to help pinpoint malformed bytes quickly.
use core::fmt;

/// A compact, allocation-free error used by all fallible APIs in this crate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Error {
    kind: ErrorKind,
    offset: Option<usize>,
}

impl Error {
    /// Creates a new error with the given kind and no byte offset.
    #[inline]
    pub(crate) const fn new(kind: ErrorKind) -> Self {
        Self { kind, offset: None }
    }

    /// Creates a new error with the given kind and a byte offset.
    #[inline]
    pub(crate) const fn at(kind: ErrorKind, offset: usize) -> Self {
        Self {
            kind,
            offset: Some(offset),
        }
    }

    /// Returns the high-level category for this error.
    #[inline]
    pub const fn kind(self) -> ErrorKind {
        self.kind
    }

    /// Returns the byte offset associated with this error, if available.
    #[inline]
    pub const fn offset(self) -> Option<usize> {
        self.offset
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.offset {
            Some(off) => write!(f, "{:?} at byte offset {off}", self.kind),
            None => write!(f, "{:?}", self.kind),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Error {}

/// Machine-matchable categories of parsing/planning errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The input is too small to hold required ELF structures.
    Truncated,
    /// ELF magic bytes are missing or incorrect.
    BadMagic,
    /// The ELF class is not 64-bit.
    UnsupportedClass,
    /// The ELF data encoding is not recognized by this crate.
    UnsupportedDataEncoding,
    /// The ELF version is not supported.
    UnsupportedVersion,
    /// The ELF `e_type` is not supported by this crate.
    UnsupportedElfType,
    /// The ELF machine (`e_machine`) is not supported by this crate.
    UnsupportedMachine,
    /// ELF header sizes/offsets are inconsistent or out of range.
    BadHeaderLayout,
    /// Program header entry size is not the expected ELF64 size.
    UnsupportedProgramHeaderEntrySize,
    /// Program header table points outside the file or overflows.
    BadProgramHeaderTable,
    /// A program header is malformed or invalid for loading.
    BadProgramHeader,
    /// A load segment references bytes outside the image.
    SegmentOutOfFileBounds,
    /// A load segment requests `filesz > memsz`, which cannot be loaded.
    SegmentFileSizeExceedsMemSize,
    /// Segment alignment constraints are inconsistent.
    SegmentAlignmentMismatch,
}
