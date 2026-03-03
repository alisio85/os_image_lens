# Integration Guide

This guide covers practical integration patterns for bootloaders and kernels.

## 1) “Two-phase” loading (recommended)

Phase A: validate and plan.

- Read image bytes.
- `Elf64::parse`.
- `validate_for_loading`.
- Optionally compute `load_vaddr_span`.

Phase B: execute.

- Map memory.
- Copy file bytes.
- Zero fill.
- Tighten permissions.
- Jump to entry.

Keeping these phases separate makes it easier to:

- log useful diagnostics before touching memory mappings
- keep the “unsafe / arch-specific” part small and auditable

## 2) Address policy

Even if an ELF is structurally valid, it may request memory addresses that your loader must reject.

Common policies:

- Require all segments to be in a single fixed window, e.g. `KERNEL_BASE..KERNEL_TOP`.
- Require `vaddr_range` to be page-aligned (or alignable) if your paging requires it.
- Reject non-canonical addresses on x86_64.

Implement these checks in your loader while iterating load segments.

## 3) Permission strategy

Many loaders implement:

1. map segments RW (even if final permissions are RX)
2. copy and zero
3. remap or “tighten” permissions to the final value derived from ELF flags

This avoids problems when copying into non-writable pages.

## 4) Handling `ET_DYN`

`ET_DYN` kernels often assume they can be placed at a chosen base address, but:

- applying relocations is required for full generality
- relocations are out of scope for this crate

If your kernel build produces `ET_DYN`:

- ensure your toolchain config produces a fixed image, or
- add a relocation phase in your loader (separate crate/module)

## 5) Detecting segment overlap (optional)

If you want strict overlap checks, track ranges while loading:

- keep a list of already mapped ranges
- for each new segment, check intersection

Because `os_image_lens` is allocation-free, overlap tracking is best implemented in the loader
using whatever data structure is appropriate for your environment (fixed array, interval tree, etc.).

