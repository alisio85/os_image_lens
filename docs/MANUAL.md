# os_image_lens Manual (Ultra Detailed)

This manual explains the intent, the mental model, the validation rules, and the API surface of `os_image_lens`.

The crate is focused on a very specific part of an OS boot pipeline:

- You already have a kernel image as bytes (from disk, network, embedded blob, etc.).
- You want to safely parse it as **ELF64**.
- You want a deterministic, explicit **load plan** for `PT_LOAD` segments.

If you are building a bootloader, a kernel test harness, or a “kernel-as-a-file” loader inside a hypervisor, this crate is meant to remove a lot of error-prone boilerplate.

## 1. Scope and non-scope

### In scope

- Parse ELF64 header from `&[u8]`.
- Validate the program header table is in-bounds and non-overflowing.
- Parse ELF64 program headers in a bounds-checked way.
- Interpret `PT_LOAD` program headers as “segments to load”.
- Provide an allocation-free stream (iterator) of load segments.
- Compute a simple “virtual address span” for all loadable segments.

### Out of scope

- Relocations (static or dynamic).
- Symbol resolution, dynamic linking, `PT_INTERP`, `PT_DYNAMIC`, etc.
- Section headers and section names.
- Fetching the image (filesystem, block devices, network).
- Mapping memory, copying bytes, or performing the actual load.

The crate intentionally stops at “tell you what to do” and does not do “do it for you”.

## 2. Core concept: the load plan

Most loaders, at the end of the day, execute a simple program:

1. For every `PT_LOAD` segment:
   1. Copy `p_filesz` bytes from file offset `p_offset` into memory at virtual address `p_vaddr`.
   2. If `p_memsz > p_filesz`, zero the remaining bytes in memory (`BSS tail`).
   3. Apply permissions derived from `p_flags` (read/write/execute).

`os_image_lens` represents each step as a [`LoadSegment`], which contains:

- `kind`: whether you must copy bytes (`CopyFromFile`) or only zero-fill (`ZeroFill`)
- `vaddr_range`: the target address range `[p_vaddr, p_vaddr + p_memsz)`
- `zero_range`: the relative range within the segment to zero (usually `p_filesz..p_memsz`)
- `perms`: decoded from `p_flags` (PF_R=4, PF_W=2, PF_X=1)
- `align`: the ELF `p_align` value (for mapping decisions)

### Why “copy or zero-fill” is split

Loaders often need to treat “file bytes” and “zero fill” differently:

- File bytes are copied from the file buffer into memory.
- Zero fill may be optimized (page-based zeroing, mapping a zero page, etc.).

This crate keeps these two operations explicit so a loader can implement the correct policy.

## 3. Endianness and decoding

ELF supports little and big endian encodings. This crate reads `e_ident[EI_DATA]` and decodes fields using explicit byte-order conversion (`from_le_bytes` / `from_be_bytes`).

The crate does not attempt to guess endianness. If the encoding byte is not recognized, parsing fails with `UnsupportedDataEncoding`.

## 4. Validation model

The crate has two layers of checks:

### 4.1 `Elf64::parse(bytes)`

This validates the structure enough to safely iterate the program headers:

- Minimum size (ELF64 header is 64 bytes).
- Magic bytes (`0x7F E L F`).
- ELF class is 64-bit.
- Version bytes are supported.
- `e_ehsize` is 64.
- If a program header table is declared:
  - `e_phentsize` is the expected ELF64 program header size (56).
  - `e_phoff + e_phentsize * e_phnum` is in-bounds and does not overflow.

### 4.2 `Elf64::validate_for_loading()`

This performs loader-grade checks on every `PT_LOAD` entry:

- `p_filesz <= p_memsz`
- `p_offset + p_filesz` is within the provided `bytes`
- `p_vaddr + p_memsz` does not overflow `u64`
- `p_align` is either 0 or a power of two
- if `p_align > 1`: `(p_vaddr % p_align) == (p_offset % p_align)`

This matches a common loader requirement: file alignment must correspond to memory alignment so that loaders can map/copy correctly.

## 5. API walkthrough

### 5.1 Parse

- `Elf64::parse(bytes) -> Result<Elf64, Error>`

You typically call `parse` once after you have the entire image in memory.

### 5.2 Inspect header

- `Elf64::header() -> &Elf64Header`
- `Elf64Header::entry() -> u64`
- `Elf64Header::elf_type() -> ElfType`
- `Elf64Header::machine() -> ElfMachine`

Use the entry point for “where to jump” after loading, and type/machine for policy checks.

### 5.3 Iterate program headers

- `Elf64::program_headers() -> impl Iterator<Item = Result<ElfProgramHeader, Error>>`

Most bootloaders only care about `PT_LOAD`, but exposing raw program headers is useful for diagnostics and special-case logic.

### 5.4 Validate for loading

- `Elf64::validate_for_loading() -> Result<(), Error>`

Call this when you want a strict “this file is loadable under the rules of this crate”.

### 5.5 Iterate load segments

- `Elf64::load_segments() -> impl Iterator<Item = Result<LoadSegment, Error>>`

Each yielded item describes one `PT_LOAD` segment as a `LoadSegment`.

Recommended pattern:

1. `parse`
2. `validate_for_loading`
3. iterate `load_segments` and execute your load logic

### 5.6 Compute vaddr span

- `Elf64::load_vaddr_span() -> Result<Range<u64>, Error>`

This computes:

- min `p_vaddr`
- max `p_vaddr + p_memsz`

and returns `min..max`.

This is useful for:

- reserving/allocating a memory window
- building page tables (coarse planning)
- diagnostics and sanity checks

If there are no `PT_LOAD` segments, the function returns `0..0`.

## 6. Loader integration recipe (deterministic)

Pseudo-steps for a typical bootloader:

1. Load the full kernel file into memory as bytes.
2. `Elf64::parse(bytes)` and `validate_for_loading()`.
3. For every segment yielded by `load_segments()`:
   1. Ensure pages covering `vaddr_range` are mapped.
   2. If `CopyFromFile`:
      - copy the file range bytes into memory at `vaddr_range.start`
   3. Zero-fill bytes described by `zero_range`:
      - zero `[vaddr_range.start + zero_range.start, vaddr_range.start + zero_range.end)`
   4. Apply permissions (or record them for later permission tightening).
4. Jump to `header().entry()`.

Important: mapping/copying/zeroing may require architecture-specific details; this crate does not assume any.

## 7. Error handling policy

The error type is:

- allocation-free
- small and `Copy`
- stable via `ErrorKind`

Your loader should handle errors as “image invalid or unsupported” and either:

- abort boot (panic, reset, fallback)
- try an alternate image
- surface diagnostics over serial/log buffer

See `docs/ERROR_MODEL.md` for a detailed mapping from errors to actions.

## 8. Compatibility notes

- This crate focuses on ELF64 program headers and `PT_LOAD`.
- For many kernels:
  - `ET_EXEC` (fixed address) works
  - `ET_DYN` (PIE-style kernel) also works, but applying a base relocation is out of scope

## 9. Security notes

Parsing untrusted bytes is a security boundary. This crate:

- never reads out of bounds
- rejects overflow-prone layouts
- does not allocate based on file-controlled sizes

Fuzzing and additional hardening guidance is in `docs/SECURITY.md`.

