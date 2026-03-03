//! Small utilities for bounds-checked parsing.
use crate::{Error, ErrorKind};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Endian {
    Little,
    Big,
}

#[inline]
pub(crate) fn checked_range(
    offset: usize,
    size: usize,
    len: usize,
) -> Result<core::ops::Range<usize>, Error> {
    let end = offset
        .checked_add(size)
        .ok_or_else(|| Error::at(ErrorKind::Truncated, offset))?;
    if end > len {
        return Err(Error::at(ErrorKind::Truncated, offset));
    }
    Ok(offset..end)
}

#[inline]
pub(crate) fn read_u16(bytes: &[u8], offset: usize, endian: Endian) -> Result<u16, Error> {
    let r = checked_range(offset, 2, bytes.len())?;
    let raw = [bytes[r.start], bytes[r.start + 1]];
    Ok(match endian {
        Endian::Little => u16::from_le_bytes(raw),
        Endian::Big => u16::from_be_bytes(raw),
    })
}

#[inline]
pub(crate) fn read_u32(bytes: &[u8], offset: usize, endian: Endian) -> Result<u32, Error> {
    let r = checked_range(offset, 4, bytes.len())?;
    let raw = [
        bytes[r.start],
        bytes[r.start + 1],
        bytes[r.start + 2],
        bytes[r.start + 3],
    ];
    Ok(match endian {
        Endian::Little => u32::from_le_bytes(raw),
        Endian::Big => u32::from_be_bytes(raw),
    })
}

#[inline]
pub(crate) fn read_u64(bytes: &[u8], offset: usize, endian: Endian) -> Result<u64, Error> {
    let r = checked_range(offset, 8, bytes.len())?;
    let raw = [
        bytes[r.start],
        bytes[r.start + 1],
        bytes[r.start + 2],
        bytes[r.start + 3],
        bytes[r.start + 4],
        bytes[r.start + 5],
        bytes[r.start + 6],
        bytes[r.start + 7],
    ];
    Ok(match endian {
        Endian::Little => u64::from_le_bytes(raw),
        Endian::Big => u64::from_be_bytes(raw),
    })
}

#[inline]
pub(crate) const fn is_power_of_two_u64(v: u64) -> bool {
    v != 0 && (v & (v - 1)) == 0
}
