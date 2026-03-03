# ELF64 Spec Summary (Practical Subset)

This is a practical summary of the ELF64 pieces `os_image_lens` uses.

It is not a replacement for the full ELF specification; it is the subset that is most relevant for OS kernel loaders.

## 1) ELF identification bytes (`e_ident`)

The first 16 bytes of an ELF file are `e_ident`.

`os_image_lens` checks:

- magic bytes: `0x7F 'E' 'L' 'F'`
- class (`EI_CLASS`):
  - must be `ELFCLASS64` (value `2`)
- data encoding (`EI_DATA`):
  - `1` = little endian
  - `2` = big endian
- version (`EI_VERSION`):
  - must be `1` (`EV_CURRENT`)
- OS ABI (`EI_OSABI`):
  - parsed and exposed but not used for validation decisions

## 2) ELF64 file header (64 bytes)

After `e_ident`, ELF64 fields are read as either little or big endian, depending on `EI_DATA`.

Important fields for loaders:

- `e_type` (`u16`): file type
  - `ET_EXEC` (2) executable
  - `ET_DYN` (3) shared object / PIE-style image
- `e_machine` (`u16`): target machine
  - exposed as an enum; unknown values are preserved as `Other(u16)`
- `e_entry` (`u64`): entry point virtual address
- `e_phoff` (`u64`): program header table file offset
- `e_phentsize` (`u16`): size of a program header entry
  - must be 56 for ELF64 in this crate when `e_phnum > 0`
- `e_phnum` (`u16`): number of program header entries

`os_image_lens` also checks:

- `e_ehsize == 64` (expected ELF64 header size)
- program header table bounds: `e_phoff + e_phentsize * e_phnum` must fit in the file

## 3) Program headers (ELF64)

Program headers are loader-facing descriptions of segments. Each entry is 56 bytes:

- `p_type` (`u32`): segment type
  - `PT_LOAD` (1): a loadable segment
- `p_flags` (`u32`): permissions
  - PF_X = 1, PF_W = 2, PF_R = 4
- `p_offset` (`u64`): file offset of segment bytes
- `p_vaddr` (`u64`): virtual address of segment in memory
- `p_paddr` (`u64`): physical address (often ignored)
- `p_filesz` (`u64`): bytes in file
- `p_memsz` (`u64`): bytes in memory after load
- `p_align` (`u64`): alignment constraint

Loaders generally implement:

- copy `p_filesz` bytes from file `p_offset` to memory `p_vaddr`
- zero bytes for `p_memsz - p_filesz` after the copy

## 4) Alignment rule used by this crate

`validate_for_loading()` uses the common requirement:

When `p_align > 1`:

`(p_vaddr % p_align) == (p_offset % p_align)`

Additionally, `p_align` must be `0` or a power of two.

