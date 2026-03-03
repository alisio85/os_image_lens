# FAQ

## Why no dependencies?

OS and bootloader projects often have strict constraints:

- `no_std`
- minimal supply chain
- deterministic build environments

Keeping `os_image_lens` dependency-free makes it easier to reuse anywhere.

## Why only ELF64?

ELF64 is the dominant format for modern kernel images on many architectures.

ELF32 support could be added in a separate crate to avoid complicating the API and validation rules here.

## Does it support relocations / PIE?

It parses `ET_DYN`, but it does not apply relocations. If your kernel relies on relocation processing,
you need an additional relocation step.

## Does it support section headers?

No. Section headers are linker-facing metadata and are not required to load `PT_LOAD` segments.

## Why does the load segment iterator yield `Result`?

The crate decodes program headers on demand without allocation and keeps all reads bounds checked.
The iterator yields `Result` so parsing errors can be reported precisely without panicking.

## What about overlapping segments?

The crate does not currently reject overlaps. Many toolchains never produce them for kernels.
If you need strict enforcement, implement overlap checks in your loader.

