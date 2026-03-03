# Security

`os_image_lens` parses bytes. Parsing bytes is a security boundary.

This document describes the threat model and hardening considerations.

## 1) Threat model

Assume the input `&[u8]` can be attacker-controlled.

Examples:

- a bootloader loads a kernel file from an untrusted disk
- a hypervisor loads a guest kernel provided by an external user
- a network boot environment fetches a kernel image over the network

The attacker goal may include:

- causing memory corruption in the loader
- causing the loader to map/copy/zero the wrong memory range
- causing denial-of-service (hang, panic, extremely slow parsing)

## 2) What this crate guarantees

- **No out-of-bounds reads**: all structured reads are bounds checked.
- **Overflow checks**: ranges computed from file-controlled values use checked arithmetic.
- **No allocation**: the crate will not allocate based on attacker-controlled sizes.
- **No unsafe**: the crate forbids unsafe code.

## 3) What this crate does not guarantee

- It does not ensure the target virtual addresses are “safe” for your loader. You must enforce your own policies:
  - allowed virtual address windows
  - canonical address checks (for x86_64)
  - restrictions on executable mappings
- It does not detect overlapping segments.
- It does not validate relocations or dynamic linking metadata.

## 4) Recommended hardening in the loader

For a bootloader that executes the load plan:

- Enforce a strict allowed address window for `vaddr_range`.
- Reject or handle overlaps deterministically.
- Reject segments with RWX permissions if that violates your policy.
- If you support `ET_DYN`, define a relocation/base-address policy (relocations are out of scope of this crate).

## 5) Fuzzing

This crate is designed to be fuzz-friendly:

- deterministic behavior
- explicit error categories
- no allocation by the parser itself

If you fuzz it externally, focus on:

- “never panic”
- “never hang”
- “never read out of bounds”
- correct error classification for malformed inputs

