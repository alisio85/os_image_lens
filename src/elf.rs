//! ELF64 parsing primitives.
//!
//! This module intentionally implements a *minimal* subset of ELF focused on what
//! OS boot pipelines commonly need:
//!
//! - validate the ELF64 file header
//! - iterate the program header table
//! - interpret `PT_LOAD` entries as load segments
//!
//! The design goal is "loader-friendly correctness":
//!
//! - never read out of bounds
//! - detect arithmetic overflow
//! - keep all computed ranges explicit
//! - keep the API allocation-free and `no_std`
use core::ops::Range;

use crate::load::{LoadSegment, LoadSegmentKind, SegmentPermissions};
use crate::util::{Endian, is_power_of_two_u64, read_u16, read_u32, read_u64};
use crate::{Error, ErrorKind};

const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];

const EI_CLASS: usize = 4;
const EI_DATA: usize = 5;
const EI_VERSION: usize = 6;
const EI_OSABI: usize = 7;

const ELFCLASS64: u8 = 2;
const ELFDATA2LSB: u8 = 1;
const ELFDATA2MSB: u8 = 2;
const EV_CURRENT: u8 = 1;

const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;

const PT_LOAD: u32 = 1;

/// ELF data encoding (endianness) as reported by `e_ident[EI_DATA]`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElfDataEncoding {
    /// Little-endian.
    Little,
    /// Big-endian.
    Big,
}

impl ElfDataEncoding {
    #[inline]
    fn to_endian(self) -> Endian {
        match self {
            Self::Little => Endian::Little,
            Self::Big => Endian::Big,
        }
    }
}

/// ELF OS ABI byte (`e_ident[EI_OSABI]`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ElfOsAbi {
    /// System V / generic.
    SystemV,
    /// GNU.
    Gnu,
    /// FreeBSD.
    FreeBsd,
    /// Other / unknown value.
    Other(u8),
}

impl ElfOsAbi {
    #[inline]
    fn from_byte(v: u8) -> Self {
        match v {
            0 => Self::SystemV,
            3 => Self::Gnu,
            9 => Self::FreeBsd,
            other => Self::Other(other),
        }
    }
}

/// ELF file type (`e_type`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ElfType {
    /// Executable file (`ET_EXEC`).
    Executable,
    /// Shared object (`ET_DYN`), often used for position-independent kernels.
    SharedObject,
    /// Other / unsupported type.
    Other(u16),
}

impl ElfType {
    #[inline]
    fn from_raw(raw: u16) -> Self {
        match raw {
            ET_EXEC => Self::Executable,
            ET_DYN => Self::SharedObject,
            other => Self::Other(other),
        }
    }
}

/// ELF machine type (`e_machine`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ElfMachine {
    /// x86_64 (`EM_X86_64` = 62).
    X86_64,
    /// AArch64 (`EM_AARCH64` = 183).
    Aarch64,
    /// RISC-V (`EM_RISCV` = 243).
    RiscV,
    /// Other / unknown.
    Other(u16),
}

impl ElfMachine {
    #[inline]
    fn from_raw(raw: u16) -> Self {
        match raw {
            62 => Self::X86_64,
            183 => Self::Aarch64,
            243 => Self::RiscV,
            other => Self::Other(other),
        }
    }
}

/// Parsed, validated ELF64 file header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Elf64Header {
    data: ElfDataEncoding,
    osabi: ElfOsAbi,
    elf_type: ElfType,
    machine: ElfMachine,
    entry: u64,
    ph_offset: u64,
    ph_entry_size: u16,
    ph_count: u16,
}

impl Elf64Header {
    /// Returns the ELF data encoding (endianness).
    #[inline]
    pub const fn data_encoding(&self) -> ElfDataEncoding {
        self.data
    }

    /// Returns the reported OS ABI.
    #[inline]
    pub const fn os_abi(&self) -> ElfOsAbi {
        self.osabi
    }

    /// Returns the ELF file type (`ET_EXEC` or `ET_DYN` typically).
    #[inline]
    pub const fn elf_type(&self) -> ElfType {
        self.elf_type
    }

    /// Returns the target machine type.
    #[inline]
    pub const fn machine(&self) -> ElfMachine {
        self.machine
    }

    /// Returns the ELF entry point address.
    #[inline]
    pub const fn entry(&self) -> u64 {
        self.entry
    }

    /// Returns the program header table file offset.
    #[inline]
    pub const fn program_header_offset(&self) -> u64 {
        self.ph_offset
    }

    /// Returns the program header entry size.
    #[inline]
    pub const fn program_header_entry_size(&self) -> u16 {
        self.ph_entry_size
    }

    /// Returns the program header entry count.
    #[inline]
    pub const fn program_header_count(&self) -> u16 {
        self.ph_count
    }
}

/// A parsed ELF64 image.
///
/// The returned structure keeps a reference to the underlying bytes. All derived data is
/// computed via bounds-checked parsing.
#[derive(Clone, Copy, Debug)]
pub struct Elf64<'a> {
    bytes: &'a [u8],
    header: Elf64Header,
    endian: Endian,
    phoff: usize,
    phentsize: usize,
    phnum: usize,
}

impl<'a> Elf64<'a> {
    /// Parses an ELF64 image from `bytes`.
    ///
    /// This validates:
    ///
    /// - ELF magic/class/version
    /// - header layout (`e_ehsize`)
    /// - program header table bounds (when present)
    ///
    /// It does not validate every `PT_LOAD` segment constraint; use
    /// [`validate_for_loading`](Self::validate_for_loading) if you want strict loader checks.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.len() < 64 {
            return Err(Error::new(ErrorKind::Truncated));
        }

        if bytes[0..4] != ELF_MAGIC {
            return Err(Error::new(ErrorKind::BadMagic));
        }

        let class = bytes[EI_CLASS];
        if class != ELFCLASS64 {
            return Err(Error::at(ErrorKind::UnsupportedClass, EI_CLASS));
        }

        let data = match bytes[EI_DATA] {
            ELFDATA2LSB => ElfDataEncoding::Little,
            ELFDATA2MSB => ElfDataEncoding::Big,
            _ => return Err(Error::at(ErrorKind::UnsupportedDataEncoding, EI_DATA)),
        };
        let endian = data.to_endian();

        if bytes[EI_VERSION] != EV_CURRENT {
            return Err(Error::at(ErrorKind::UnsupportedVersion, EI_VERSION));
        }

        let osabi = ElfOsAbi::from_byte(bytes[EI_OSABI]);

        let e_type_raw = read_u16(bytes, 16, endian)?;
        let elf_type = ElfType::from_raw(e_type_raw);
        if matches!(elf_type, ElfType::Other(_)) {
            return Err(Error::at(ErrorKind::UnsupportedElfType, 16));
        }

        let e_machine_raw = read_u16(bytes, 18, endian)?;
        let machine = ElfMachine::from_raw(e_machine_raw);

        let e_version = read_u32(bytes, 20, endian)?;
        if e_version != (EV_CURRENT as u32) {
            return Err(Error::at(ErrorKind::UnsupportedVersion, 20));
        }

        let entry = read_u64(bytes, 24, endian)?;
        let ph_offset = read_u64(bytes, 32, endian)?;
        let _sh_offset = read_u64(bytes, 40, endian)?;
        let _flags = read_u32(bytes, 48, endian)?;
        let eh_size = read_u16(bytes, 52, endian)?;
        if eh_size != 64 {
            return Err(Error::at(ErrorKind::BadHeaderLayout, 52));
        }

        let ph_entry_size = read_u16(bytes, 54, endian)?;
        let ph_count = read_u16(bytes, 56, endian)?;

        let phoff_usize = usize::try_from(ph_offset)
            .map_err(|_| Error::at(ErrorKind::BadProgramHeaderTable, 32))?;
        let phentsize_usize = usize::from(ph_entry_size);
        let phnum_usize = usize::from(ph_count);

        if phnum_usize > 0 {
            if ph_entry_size != 56 {
                return Err(Error::at(ErrorKind::UnsupportedProgramHeaderEntrySize, 54));
            }
            let table_size = phentsize_usize
                .checked_mul(phnum_usize)
                .ok_or_else(|| Error::at(ErrorKind::BadProgramHeaderTable, 32))?;
            let end = phoff_usize
                .checked_add(table_size)
                .ok_or_else(|| Error::at(ErrorKind::BadProgramHeaderTable, 32))?;
            if end > bytes.len() {
                return Err(Error::at(ErrorKind::BadProgramHeaderTable, 32));
            }
        }

        Ok(Self {
            bytes,
            header: Elf64Header {
                data,
                osabi,
                elf_type,
                machine,
                entry,
                ph_offset,
                ph_entry_size,
                ph_count,
            },
            endian,
            phoff: phoff_usize,
            phentsize: phentsize_usize,
            phnum: phnum_usize,
        })
    }

    /// Returns the parsed ELF64 header.
    #[inline]
    pub const fn header(&self) -> &Elf64Header {
        &self.header
    }

    /// Returns the underlying image bytes.
    #[inline]
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Iterates the program headers.
    ///
    /// This iterator yields `Ok(ElfProgramHeader)` for each entry in the program header table.
    /// If the table was validated by [`parse`](Self::parse), these errors are only expected if
    /// the file is mutated concurrently (which is generally not the case for `&[u8]`).
    pub fn program_headers(&self) -> ProgramHeaders<'_, 'a> {
        ProgramHeaders { elf: self, idx: 0 }
    }

    /// Performs strict checks required to treat `PT_LOAD` entries as loadable segments.
    ///
    /// This validates, for each load segment:
    ///
    /// - `p_offset + p_filesz` is within the file
    /// - `p_filesz <= p_memsz`
    /// - `p_vaddr + p_memsz` does not overflow
    /// - if `p_align` is non-zero, it is a power of two and `(p_vaddr % align) == (p_offset % align)`
    pub fn validate_for_loading(&self) -> Result<(), Error> {
        for ph in self.program_headers() {
            let ph = ph?;
            if ph.p_type == PT_LOAD {
                validate_load_header(self.bytes, &ph)?;
            }
        }
        Ok(())
    }

    /// Iterates load segments derived from `PT_LOAD` program headers.
    ///
    /// For strict validation, call [`validate_for_loading`](Self::validate_for_loading) first.
    ///
    /// This iterator yields a `Result` because it parses and validates each program header
    /// entry on demand, without allocation.
    pub fn load_segments(&self) -> LoadSegments<'_, 'a> {
        LoadSegments { elf: self, idx: 0 }
    }

    /// Computes the inclusive virtual memory span that covers all `PT_LOAD` segments.
    ///
    /// The returned range is `start..end` where:
    ///
    /// - `start` is the minimum `p_vaddr` among load segments
    /// - `end` is the maximum `p_vaddr + p_memsz` among load segments
    ///
    /// If there are no load segments, this returns `0..0`.
    pub fn load_vaddr_span(&self) -> Result<Range<u64>, Error> {
        let mut any = false;
        let mut min = u64::MAX;
        let mut max = 0u64;

        for seg in self.load_segments() {
            let seg = seg?;
            any = true;
            min = min.min(seg.vaddr_range.start);
            max = max.max(seg.vaddr_range.end);
        }

        if !any {
            return Ok(0..0);
        }
        Ok(min..max)
    }

    fn read_program_header(&self, idx: usize) -> Result<ElfProgramHeader, Error> {
        if idx >= self.phnum {
            return Err(Error::new(ErrorKind::BadProgramHeaderTable));
        }

        let base = self
            .phoff
            .checked_add(
                self.phentsize
                    .checked_mul(idx)
                    .ok_or_else(|| Error::at(ErrorKind::BadProgramHeaderTable, self.phoff))?,
            )
            .ok_or_else(|| Error::at(ErrorKind::BadProgramHeaderTable, self.phoff))?;

        let p_type = read_u32(self.bytes, base, self.endian)?;
        let p_flags = read_u32(self.bytes, base + 4, self.endian)?;
        let p_offset = read_u64(self.bytes, base + 8, self.endian)?;
        let p_vaddr = read_u64(self.bytes, base + 16, self.endian)?;
        let p_paddr = read_u64(self.bytes, base + 24, self.endian)?;
        let p_filesz = read_u64(self.bytes, base + 32, self.endian)?;
        let p_memsz = read_u64(self.bytes, base + 40, self.endian)?;
        let p_align = read_u64(self.bytes, base + 48, self.endian)?;

        Ok(ElfProgramHeader {
            p_type,
            p_flags,
            p_offset,
            p_vaddr,
            p_paddr,
            p_filesz,
            p_memsz,
            p_align,
        })
    }
}

/// A parsed ELF64 program header entry.
///
/// Field names intentionally mirror the ELF spec.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ElfProgramHeader {
    /// Segment type (`p_type`).
    pub p_type: u32,
    /// Segment flags (`p_flags`).
    pub p_flags: u32,
    /// Offset in the file image (`p_offset`).
    pub p_offset: u64,
    /// Virtual address in memory (`p_vaddr`).
    pub p_vaddr: u64,
    /// Physical address (rarely used by modern loaders) (`p_paddr`).
    pub p_paddr: u64,
    /// Bytes present in the file image (`p_filesz`).
    pub p_filesz: u64,
    /// Bytes required in memory (`p_memsz`).
    pub p_memsz: u64,
    /// Alignment (`p_align`).
    pub p_align: u64,
}

/// Iterator over ELF program headers.
pub struct ProgramHeaders<'e, 'a> {
    elf: &'e Elf64<'a>,
    idx: usize,
}

impl<'e, 'a> Iterator for ProgramHeaders<'e, 'a> {
    type Item = Result<ElfProgramHeader, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.idx >= self.elf.phnum {
            return None;
        }
        let idx = self.idx;
        self.idx += 1;
        Some(self.elf.read_program_header(idx))
    }
}

/// Iterator over load segments derived from program headers.
pub struct LoadSegments<'e, 'a> {
    elf: &'e Elf64<'a>,
    idx: usize,
}

impl<'e, 'a> Iterator for LoadSegments<'e, 'a> {
    type Item = Result<LoadSegment, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        while self.idx < self.elf.phnum {
            let idx = self.idx;
            self.idx += 1;

            let ph = match self.elf.read_program_header(idx) {
                Ok(ph) => ph,
                Err(e) => return Some(Err(e)),
            };

            if ph.p_type != PT_LOAD {
                continue;
            }

            return Some(load_segment_from_header(self.elf.bytes, &ph));
        }

        None
    }
}

fn validate_load_header(bytes: &[u8], ph: &ElfProgramHeader) -> Result<(), Error> {
    if ph.p_filesz > ph.p_memsz {
        return Err(Error::new(ErrorKind::SegmentFileSizeExceedsMemSize));
    }

    let file_off =
        usize::try_from(ph.p_offset).map_err(|_| Error::new(ErrorKind::SegmentOutOfFileBounds))?;
    let file_sz =
        usize::try_from(ph.p_filesz).map_err(|_| Error::new(ErrorKind::SegmentOutOfFileBounds))?;
    let end = file_off
        .checked_add(file_sz)
        .ok_or_else(|| Error::new(ErrorKind::SegmentOutOfFileBounds))?;
    if end > bytes.len() {
        return Err(Error::new(ErrorKind::SegmentOutOfFileBounds));
    }

    let _vaddr_end = ph
        .p_vaddr
        .checked_add(ph.p_memsz)
        .ok_or_else(|| Error::new(ErrorKind::BadProgramHeader))?;

    let align = ph.p_align;
    if align != 0 && !is_power_of_two_u64(align) {
        return Err(Error::new(ErrorKind::BadProgramHeader));
    }
    if align > 1 && (ph.p_vaddr % align) != (ph.p_offset % align) {
        return Err(Error::new(ErrorKind::SegmentAlignmentMismatch));
    }

    Ok(())
}

fn load_segment_from_header(bytes: &[u8], ph: &ElfProgramHeader) -> Result<LoadSegment, Error> {
    validate_load_header(bytes, ph)?;

    let vaddr_end = ph
        .p_vaddr
        .checked_add(ph.p_memsz)
        .ok_or_else(|| Error::new(ErrorKind::BadProgramHeader))?;

    let file_off =
        usize::try_from(ph.p_offset).map_err(|_| Error::new(ErrorKind::SegmentOutOfFileBounds))?;
    let file_sz =
        usize::try_from(ph.p_filesz).map_err(|_| Error::new(ErrorKind::SegmentOutOfFileBounds))?;

    let kind = if file_sz == 0 {
        LoadSegmentKind::ZeroFill
    } else {
        let file_end = file_off
            .checked_add(file_sz)
            .ok_or_else(|| Error::new(ErrorKind::SegmentOutOfFileBounds))?;
        LoadSegmentKind::CopyFromFile {
            file_range: file_off..file_end,
        }
    };

    let zero_range = if ph.p_memsz > ph.p_filesz {
        ph.p_filesz..ph.p_memsz
    } else {
        0..0
    };

    Ok(LoadSegment {
        kind,
        vaddr_range: ph.p_vaddr..vaddr_end,
        zero_range,
        perms: SegmentPermissions::from_elf_p_flags(ph.p_flags),
        align: ph.p_align,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_minimal_elf64_with_one_load() -> std::vec::Vec<u8> {
        let mut bytes = std::vec![0u8; 0x200];

        bytes[0..4].copy_from_slice(&ELF_MAGIC);
        bytes[EI_CLASS] = ELFCLASS64;
        bytes[EI_DATA] = ELFDATA2LSB;
        bytes[EI_VERSION] = EV_CURRENT;
        bytes[EI_OSABI] = 0;

        let write_u16 = |b: &mut [u8], off: usize, v: u16| {
            b[off..off + 2].copy_from_slice(&v.to_le_bytes());
        };
        let write_u32 = |b: &mut [u8], off: usize, v: u32| {
            b[off..off + 4].copy_from_slice(&v.to_le_bytes());
        };
        let write_u64 = |b: &mut [u8], off: usize, v: u64| {
            b[off..off + 8].copy_from_slice(&v.to_le_bytes());
        };

        write_u16(&mut bytes, 16, ET_EXEC);
        write_u16(&mut bytes, 18, 62);
        write_u32(&mut bytes, 20, 1);
        write_u64(&mut bytes, 24, 0x400000);
        write_u64(&mut bytes, 32, 0x40);
        write_u64(&mut bytes, 40, 0);
        write_u32(&mut bytes, 48, 0);
        write_u16(&mut bytes, 52, 64);
        write_u16(&mut bytes, 54, 56);
        write_u16(&mut bytes, 56, 1);

        let phoff = 0x40usize;
        write_u32(&mut bytes, phoff, PT_LOAD);
        write_u32(&mut bytes, phoff + 4, 0b101);
        write_u64(&mut bytes, phoff + 8, 0x100);
        write_u64(&mut bytes, phoff + 16, 0x8000_0000);
        write_u64(&mut bytes, phoff + 24, 0x8000_0000);
        write_u64(&mut bytes, phoff + 32, 16);
        write_u64(&mut bytes, phoff + 40, 32);
        write_u64(&mut bytes, phoff + 48, 0x100);

        for i in 0..16u8 {
            bytes[0x100 + (i as usize)] = i;
        }

        bytes
    }

    #[test]
    fn parse_and_iterate_load_segment() {
        let bytes = build_minimal_elf64_with_one_load();
        let elf = Elf64::parse(&bytes).unwrap();

        assert_eq!(elf.header().entry(), 0x400000);
        elf.validate_for_loading().unwrap();

        let segs: std::vec::Vec<LoadSegment> = elf.load_segments().map(|s| s.unwrap()).collect();
        assert_eq!(segs.len(), 1);

        let seg = &segs[0];
        assert_eq!(seg.vaddr_range(), &(0x8000_0000..0x8000_0020));
        assert_eq!(seg.zero_range(), &(16..32));
        assert!(seg.permissions().read);
        assert!(!seg.permissions().write);
        assert!(seg.permissions().execute);

        match seg.kind() {
            LoadSegmentKind::CopyFromFile { file_range } => {
                assert_eq!(file_range, &(0x100..0x110));
                let expected: std::vec::Vec<u8> = (0u8..16u8).collect();
                assert_eq!(
                    &bytes[file_range.start..file_range.end],
                    expected.as_slice()
                );
            }
            _ => panic!("expected CopyFromFile"),
        }
    }

    #[test]
    fn rejects_filesz_greater_than_memsz() {
        let mut bytes = build_minimal_elf64_with_one_load();
        let phoff = 0x40usize;
        bytes[phoff + 40..phoff + 48].copy_from_slice(&8u64.to_le_bytes());
        bytes[phoff + 32..phoff + 40].copy_from_slice(&16u64.to_le_bytes());

        let elf = Elf64::parse(&bytes).unwrap();
        let err = elf.validate_for_loading().unwrap_err();
        assert_eq!(err.kind(), ErrorKind::SegmentFileSizeExceedsMemSize);
    }
}
