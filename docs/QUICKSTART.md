# Quickstart

This is a minimal “get it working” integration guide for `os_image_lens`.

## 1) Add the crate

```toml
[dependencies]
os_image_lens = "0.1"
```

If your project is `no_std`, this is already compatible.

If you want the error type to implement `std::error::Error` (host tools), enable the `std` feature:

```toml
[dependencies]
os_image_lens = { version = "0.1", features = ["std"] }
```

## 2) Parse and validate

```rust
use os_image_lens::Elf64;

fn validate_kernel_image(bytes: &[u8]) -> Result<(), os_image_lens::Error> {
    let elf = Elf64::parse(bytes)?;
    elf.validate_for_loading()?;
    Ok(())
}
```

## 3) Execute the load plan

In your loader, implement these primitives (architecture/platform specific):

- `map_pages(vaddr_range, permissions, align)`
- `copy_to_memory(dst_vaddr, src_bytes)`
- `zero_memory(dst_vaddr, len)`

Then:

```rust
use os_image_lens::{Elf64, LoadSegmentKind};

fn load_kernel(bytes: &[u8]) -> Result<u64, os_image_lens::Error> {
    let elf = Elf64::parse(bytes)?;
    elf.validate_for_loading()?;

    for seg in elf.load_segments() {
        let seg = seg?;

        // 1) Ensure memory is mapped for seg.vaddr_range().
        // 2) Copy file bytes (if any).
        match seg.kind() {
            LoadSegmentKind::CopyFromFile { file_range } => {
                let src = &bytes[file_range.start..file_range.end];
                let dst_vaddr = seg.vaddr_range().start;
                let _ = (src, dst_vaddr);
            }
            LoadSegmentKind::ZeroFill => {}
        }

        // 3) Zero-fill tail (BSS).
        let zr = seg.zero_range();
        if zr.start != zr.end {
            let dst_vaddr = seg.vaddr_range().start + zr.start;
            let len = zr.end - zr.start;
            let _ = (dst_vaddr, len);
        }

        // 4) Apply permissions derived from seg.permissions().
    }

    Ok(elf.header().entry())
}
```

## 4) Common pitfalls

- Forgetting to zero `memsz - filesz` bytes (BSS tail).
- Treating `p_align` as “always page size” (it is a hint/constraint, not always 4096).
- Assuming `ET_DYN` can be loaded at any address without relocations (relocation is out of scope).

