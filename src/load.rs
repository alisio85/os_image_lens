//! Load-planning types.
//!
//! The central concept is [`LoadSegment`]. It is derived from ELF `PT_LOAD` program headers
//! and describes:
//!
//! - which bytes to copy from the image (if any)
//! - which additional bytes must be zero-filled in memory
//! - the target in-memory virtual address range
//!
//! This is the information a bootloader/kernel loader needs to perform deterministic loading.
use core::ops::Range;

/// Permissions for a memory segment derived from ELF `p_flags`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SegmentPermissions {
    /// Segment is readable.
    pub read: bool,
    /// Segment is writable.
    pub write: bool,
    /// Segment is executable.
    pub execute: bool,
}

impl SegmentPermissions {
    /// Constructs permissions from ELF `p_flags` (PF_R=4, PF_W=2, PF_X=1).
    #[inline]
    pub const fn from_elf_p_flags(p_flags: u32) -> Self {
        Self {
            read: (p_flags & 4) != 0,
            write: (p_flags & 2) != 0,
            execute: (p_flags & 1) != 0,
        }
    }
}

/// A single copy/zero step a loader must perform for a `PT_LOAD` segment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoadSegmentKind {
    /// Copy `file_range` bytes from the image into memory.
    CopyFromFile {
        /// The file byte range within the original ELF image to copy.
        ///
        /// This range is always within `0..bytes.len()` for the byte slice passed to
        /// [`Elf64::parse`](crate::Elf64::parse), if the segment was produced from a validated
        /// `PT_LOAD` program header.
        file_range: Range<usize>,
    },
    /// No bytes to copy; the segment only requires zero-fill in memory.
    ZeroFill,
}

/// A fully validated load segment derived from an ELF `PT_LOAD` program header.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadSegment {
    /// The segment kind (copy or only zero-fill).
    pub kind: LoadSegmentKind,
    /// Target virtual address range in memory: `[vaddr, vaddr + memsz)`.
    pub vaddr_range: Range<u64>,
    /// Zero-fill range in memory *relative to `vaddr_range.start`*.
    ///
    /// This range is always within `0..(vaddr_range.len())`.
    ///
    /// When `filesz == memsz`, this is `0..0`.
    pub zero_range: Range<u64>,
    /// Permissions derived from `p_flags`.
    pub perms: SegmentPermissions,
    /// Segment alignment as reported by ELF `p_align`.
    pub align: u64,
}

impl LoadSegment {
    /// Returns the kind of the segment.
    #[inline]
    pub const fn kind(&self) -> &LoadSegmentKind {
        &self.kind
    }

    /// Returns the target virtual address range in memory.
    #[inline]
    pub const fn vaddr_range(&self) -> &Range<u64> {
        &self.vaddr_range
    }

    /// Returns the in-segment range that must be zeroed (relative to `vaddr_range.start`).
    #[inline]
    pub const fn zero_range(&self) -> &Range<u64> {
        &self.zero_range
    }

    /// Returns the permissions for the segment.
    #[inline]
    pub const fn permissions(&self) -> SegmentPermissions {
        self.perms
    }

    /// Returns the ELF alignment value for the segment.
    #[inline]
    pub const fn align(&self) -> u64 {
        self.align
    }
}
