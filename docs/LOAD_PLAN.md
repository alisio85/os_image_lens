# Load Plan Semantics

This document defines exactly what `os_image_lens` means by a “load segment”, and how a loader should execute it.

## 1) Terminology

- **Image bytes**: the `&[u8]` you pass to `Elf64::parse`.
- **Program header**: an ELF structure that describes a segment.
- **Load segment**: a `PT_LOAD` program header interpreted as an operation for a loader.
- **Copy**: moving bytes from the image into memory.
- **Zero fill**: writing zeros to memory for the “BSS tail” where `memsz > filesz`.

## 2) Mapping from ELF to `LoadSegment`

For a `PT_LOAD` program header:

- `vaddr_range.start = p_vaddr`
- `vaddr_range.end   = p_vaddr + p_memsz`
- `kind`:
  - `ZeroFill` when `p_filesz == 0`
  - `CopyFromFile { file_range }` when `p_filesz > 0`, where:
    - `file_range.start = p_offset`
    - `file_range.end   = p_offset + p_filesz`
- `zero_range` (relative to segment start):
  - `p_filesz..p_memsz` when `p_memsz > p_filesz`
  - `0..0` otherwise
- `permissions`:
  - derived from `p_flags` using the ELF convention:
    - PF_X = 1
    - PF_W = 2
    - PF_R = 4
- `align = p_align`

## 3) Execution order

For correctness, execute in this order per segment:

1. Ensure destination memory is mapped for the entire `vaddr_range`.
2. If `CopyFromFile`:
   - copy `file_range.len()` bytes to memory at `vaddr_range.start`.
3. If `zero_range` is non-empty:
   - zero memory at `[vaddr_range.start + zero_range.start, vaddr_range.start + zero_range.end)`.
4. Apply memory permissions:
   - Some loaders map everything writable initially, then tighten permissions after copying/zeroing.

## 4) Segment overlap

This crate does not currently reject overlapping segments. Many kernels will never produce overlaps, but if a toolchain does, you must define a policy:

- reject the image
- accept and apply a deterministic precedence order

If you need strict overlap detection, implement it in your loader by tracking mapped ranges while iterating segments.

## 5) Alignment constraints

`validate_for_loading()` enforces the common ELF constraint:

When `p_align > 1`, loaders typically require:

`(p_vaddr % p_align) == (p_offset % p_align)`

This supports loaders that map pages directly from a file buffer or want a consistent mapping between file and memory.

## 6) Zero fill semantics

The `zero_range` is **relative** to the segment base address (`vaddr_range.start`). This means:

- `zero_range.start == p_filesz`
- `zero_range.end == p_memsz`

So the BSS tail begins immediately after the copied bytes.

