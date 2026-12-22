/*!
Wrapper routines for `memchr` and friends on `riscv64`.

This is the `riscv64` analogue of `crate::arch::x86_64::memchr`: it uses the
RISC-V Vector (`V`) extension when it is available at runtime, and falls back
to the architecture independent implementation when it isn't.

The `V` instructions are emitted with inline assembly inside an
`.option arch, +v` scope, so this module compiles without requiring
`-C target-feature=+v` (which is unstable). The compiler doesn't know which
vector registers the assembly clobbers, so each `asm!` block declares them
explicitly.
*/

use core::sync::atomic::{AtomicU8, Ordering};

use crate::arch::all;

/// The `riscv_hwprobe` system call number.
///
/// This is defined in the kernel UAPI headers as `__NR_riscv_hwprobe`.
const NR_RISCV_HWPROBE: usize = 258;

/// The `riscv_hwprobe` key for the "IMA extensions" bitmap.
const HWPROBE_KEY_IMA_EXT_0: i64 = 4;

/// The bit in `HWPROBE_KEY_IMA_EXT_0` that indicates support for the `V`
/// extension.
const HWPROBE_IMA_V: u64 = 1 << 2;

/// Cached result of the `V` extension probe.
///
/// The values are 0 = not probed yet, 1 = unavailable, 2 = available.
static V_STATE: AtomicU8 = AtomicU8::new(0);

/// Returns true if and only if the `V` extension is available.
///
/// The result is cached after the first call, since the set of available
/// extensions cannot change for the lifetime of the process.
#[inline]
fn has_v() -> bool {
    match V_STATE.load(Ordering::Relaxed) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    let available = probe_v();
    V_STATE.store(if available { 2 } else { 1 }, Ordering::Relaxed);
    available
}

/// Probes for the `V` extension via the `riscv_hwprobe` system call.
///
/// This returns false if the system call is unavailable (i.e., the kernel is
/// older than 6.4), which is the correct answer in that case.
fn probe_v() -> bool {
    // SAFETY: We pass a valid pointer to a two-element array that we own, and
    // the system call only writes to it. All other arguments are either
    // constants or null.
    let mut pairs = [Pair { key: HWPROBE_KEY_IMA_EXT_0, value: 0 }];
    let rc: isize;
    unsafe {
        core::arch::asm!(
            "li a7, {nr}",
            "ecall",
            "mv {rc}, a0",
            nr = const NR_RISCV_HWPROBE,
            in("a0") pairs.as_mut_ptr(),
            in("a1") 1usize,
            in("a2") 0usize,
            in("a3") 0usize,
            in("a4") 0usize,
            rc = out(reg) rc,
            lateout("a0") _,
            out("a7") _,
        );
    }
    // The syscall returns a negative errno on failure.
    rc == 0 && (pairs[0].value & HWPROBE_IMA_V) != 0
}

/// A single key/value pair for the `riscv_hwprobe` system call.
///
/// This mirrors `struct riscv_hwprobe` from the kernel UAPI headers.
#[repr(C)]
struct Pair {
    key: i64,
    value: u64,
}

/// Runs the RVV implementation if `V` is available, and the fallback
/// implementation otherwise.
///
/// This mirrors the `unsafe_ifunc!` macro in `crate::arch::x86_64::memchr`, but
/// is simpler because we don't need `#[target_feature]` (the `V` instructions
/// are confined to inline assembly).
macro_rules! dispatch {
    ($memchrty:ident, $find:ident, $hay_start:ident, $hay_end:ident, $($needle:ident),+) => {{
        if has_v() {
            // SAFETY: We just checked that `V` is available.
            unsafe {
                crate::arch::riscv64::rvv::memchr::$memchrty::new_unchecked(
                    $($needle),+
                )
                .$find($hay_start, $hay_end)
            }
        } else {
            // SAFETY: The architecture independent implementation has no
            // target feature requirements.
            unsafe {
                all::memchr::$memchrty::new($($needle),+)
                    .$find($hay_start, $hay_end)
            }
        }
    }};
}

/// memchr, but using raw pointers to represent the haystack.
///
/// # Safety
///
/// Pointers must be valid. See `One::find_raw`.
#[inline(always)]
pub(crate) unsafe fn memchr_raw(
    n1: u8,
    start: *const u8,
    end: *const u8,
) -> Option<*const u8> {
    dispatch!(One, find_raw, start, end, n1)
}

/// memrchr, but using raw pointers to represent the haystack.
///
/// # Safety
///
/// Pointers must be valid. See `One::rfind_raw`.
#[inline(always)]
pub(crate) unsafe fn memrchr_raw(
    n1: u8,
    start: *const u8,
    end: *const u8,
) -> Option<*const u8> {
    dispatch!(One, rfind_raw, start, end, n1)
}

/// memchr2, but using raw pointers to represent the haystack.
///
/// # Safety
///
/// Pointers must be valid. See `Two::find_raw`.
#[inline(always)]
pub(crate) unsafe fn memchr2_raw(
    n1: u8,
    n2: u8,
    start: *const u8,
    end: *const u8,
) -> Option<*const u8> {
    dispatch!(Two, find_raw, start, end, n1, n2)
}

/// memrchr2, but using raw pointers to represent the haystack.
///
/// # Safety
///
/// Pointers must be valid. See `Two::rfind_raw`.
#[inline(always)]
pub(crate) unsafe fn memrchr2_raw(
    n1: u8,
    n2: u8,
    start: *const u8,
    end: *const u8,
) -> Option<*const u8> {
    dispatch!(Two, rfind_raw, start, end, n1, n2)
}

/// memchr3, but using raw pointers to represent the haystack.
///
/// # Safety
///
/// Pointers must be valid. See `Three::find_raw`.
#[inline(always)]
pub(crate) unsafe fn memchr3_raw(
    n1: u8,
    n2: u8,
    n3: u8,
    start: *const u8,
    end: *const u8,
) -> Option<*const u8> {
    dispatch!(Three, find_raw, start, end, n1, n2, n3)
}

/// memrchr3, but using raw pointers to represent the haystack.
///
/// # Safety
///
/// Pointers must be valid. See `Three::rfind_raw`.
#[inline(always)]
pub(crate) unsafe fn memrchr3_raw(
    n1: u8,
    n2: u8,
    n3: u8,
    start: *const u8,
    end: *const u8,
) -> Option<*const u8> {
    dispatch!(Three, rfind_raw, start, end, n1, n2, n3)
}

/// Count all matching bytes, but using raw pointers to represent the haystack.
///
/// # Safety
///
/// Pointers must be valid. See `One::count_raw`.
#[inline(always)]
pub(crate) unsafe fn count_raw(
    n1: u8,
    start: *const u8,
    end: *const u8,
) -> usize {
    dispatch!(One, count_raw, start, end, n1)
}
