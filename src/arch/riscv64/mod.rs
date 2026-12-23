/*!
Vector algorithms for the `riscv64` target.

The `rvv` submodule contains the RISC-V Vector (RVV 1.0) implementations. This
module also contains the runtime CPU feature detection that decides whether
those routines can be used.

Note that the `rvv` module is compiled unconditionally: the `V` instructions
inside it are wrapped in `.option arch, +v` assembly scopes, so no
`-C target-feature=+v` flag is needed at compile time.
*/

pub(crate) mod memchr;

pub(crate) mod rvv;
