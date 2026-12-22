/*!
RISC-V Vector (RVV 1.0) implementations of `memchr` and friends.

This module contains routines that use the `V` extension to search for bytes.
The code is written using inline assembly instead of `core::arch::riscv64`
intrinsics, because Rust does not provide RVV intrinsics at all (as of
Rust 1.100). Inline assembly is stable, which means this module can be compiled
on stable Rust without requiring any `-C target-feature` flags.

The `V` instructions are scoped with `.option arch, +v` so that they assemble
even when the target doesn't have the `v` feature enabled at compile time.
Callers are responsible for only invoking these routines when the `V` extension
is actually available at runtime, which is what the runtime detection in
`crate::arch::riscv64::memchr` is for.
*/

pub(crate) mod memchr;
