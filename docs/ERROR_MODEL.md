# Error Model

`os_image_lens` uses a compact, allocation-free error type:

- `os_image_lens::Error`: contains an `ErrorKind` and an optional byte `offset`
- `os_image_lens::ErrorKind`: a `#[non_exhaustive]` enum of categories

This document describes how to interpret errors and how a loader typically reacts.

## 1) General policy

Treat errors as “image invalid or unsupported”. A bootloader should typically:

- reject the image
- report a short diagnostic (error kind + offset if present)
- stop boot or fall back to another image

Do not attempt to “recover” by guessing offsets or continuing parsing.

## 2) Error kinds

### Truncated

The input bytes are too small to contain required fields or tables.

Typical action: reject image.

### BadMagic

The `0x7F E L F` magic is missing.

Typical action: reject image.

### UnsupportedClass

The image is not ELF64 (`EI_CLASS != 2`).

Typical action: reject image or route to an ELF32 loader.

### UnsupportedDataEncoding

Endianness encoding is not recognized.

Typical action: reject image.

### UnsupportedVersion

The ELF version is not the current supported version.

Typical action: reject image.

### UnsupportedElfType

`e_type` is not accepted by this crate.

Currently accepted:

- `ET_EXEC` (executable)
- `ET_DYN` (shared object / PIE-like)

Typical action: reject image.

### BadHeaderLayout / BadProgramHeaderTable / UnsupportedProgramHeaderEntrySize

The program header table cannot be safely iterated:

- the declared size is not the expected ELF64 value (56)
- the table range is out of bounds
- integer overflow is detected while computing the range

Typical action: reject image.

### SegmentOutOfFileBounds

A `PT_LOAD` segment requests file bytes outside the provided buffer (`p_offset + p_filesz` exceeds file length, or cannot be represented safely).

Typical action: reject image.

### SegmentFileSizeExceedsMemSize

A `PT_LOAD` segment requests `p_filesz > p_memsz`, which cannot be loaded.

Typical action: reject image.

### SegmentAlignmentMismatch

The segment alignment rule is violated:

When `p_align > 1`, a loader generally expects:

`(p_vaddr % p_align) == (p_offset % p_align)`

Typical action: reject image (or implement a loader-specific exception if you know what you are doing).

### BadProgramHeader

A generic “program header is malformed” category, typically used when overflow is detected while computing `p_vaddr + p_memsz`, or when `p_align` is invalid.

Typical action: reject image.

