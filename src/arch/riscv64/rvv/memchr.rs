/*!
RVV 1.0 implementations of `memchr` and friends.

The main types in this module are [`One`], [`Two`] and [`Three`]. They search
for one, two or three distinct bytes, respectively, in a haystack.

These are implemented directly rather than through `crate::vector::Vector`,
because RVV is vector-length-agnostic: the number of bytes per iteration is a
runtime value returned by `vsetvli`, and there is no `movemask` equivalent.
(`vfirst.m` instead yields the index of the first matching lane, or -1.)

# Safety

All routines here require the `V` extension. Callers must check for it at
runtime (see `crate::arch::riscv64::memchr`) before calling into this module.
*/

use crate::{arch::generic::memchr as generic, ext::Pointer};

/// Finds all occurrences of a single byte in a haystack.
#[derive(Clone, Copy, Debug)]
pub(crate) struct One {
    s1: u8,
}

impl One {
    /// Create a new searcher that finds occurrences of the byte given.
    ///
    /// # Safety
    ///
    /// Callers must guarantee that the `V` extension is available in the
    /// current environment.
    #[inline(always)]
    pub(crate) unsafe fn new_unchecked(needle: u8) -> One {
        One { s1: needle }
    }

    /// Returns the needle given to [`One::new_unchecked`].
    #[inline(always)]
    pub(crate) fn needle1(&self) -> u8 {
        self.s1
    }

    /// Return a pointer to the first occurrence of the needle in the given
    /// haystack. If no such occurrence exists, then `None` is returned.
    ///
    /// # Safety
    ///
    /// * `start` and `end` must be valid for reads and must point to the same
    ///   allocated object.
    /// * The distance between `start` and `end` must not overflow `isize`.
    /// * The `V` extension must be available.
    #[inline(always)]
    pub(crate) unsafe fn find_raw(
        &self,
        start: *const u8,
        end: *const u8,
    ) -> Option<*const u8> {
        if start >= end {
            return None;
        }
        let mut cur = start;
        let needle = self.s1;
        while cur < end {
            let remaining = end.distance(cur);
            let vl: usize;
            let idx: isize;
            // SAFETY: The caller guarantees that `start` and `end` are valid
            // for reads and that `V` is available. `vsetvli` clamps `vl` to
            // `remaining`, so `vle8ff.v` never reads past `end`. The
            // fault-only-first load also makes it safe for the vector to
            // straddle a page boundary, since only the first byte is
            // guaranteed to be dereferenced.
            unsafe {
                core::arch::asm!(
                    ".option push",
                    ".option arch, +v",
                    "vsetvli {vl}, {len}, e8, m1, ta, ma",
                    "vle8ff.v v8, ({p})",
                    "vmseq.vx v0, v8, {n}",
                    "vfirst.m {idx}, v0",
                    ".option pop",
                    vl = out(reg) vl,
                    idx = out(reg) idx,
                    p = in(reg) cur,
                    len = in(reg) remaining,
                    n = in(reg) needle,
                    out("v0") _, out("v8") _,
                    options(nostack),
                );
            }
            if idx >= 0 {
                return Some(cur.add(idx as usize));
            }
            cur = cur.add(vl);
        }
        None
    }

    /// Return a pointer to the last occurrence of the needle in the given
    /// haystack. If no such occurrence exists, then `None` is returned.
    ///
    /// # Safety
    ///
    /// Same as [`One::find_raw`].
    #[inline(always)]
    pub(crate) unsafe fn rfind_raw(
        &self,
        start: *const u8,
        end: *const u8,
    ) -> Option<*const u8> {
        if start >= end {
            return None;
        }
        let needle = self.s1;
        let mut base = end;
        while base > start {
            let remaining = base.distance(start);
            let mut vl: usize = 0;
            let idx: isize;
            // SAFETY: The caller guarantees that `start` and `end` are valid
            // for reads and that `V` is available. `vsetvli` clamps `vl` to
            // `remaining`, so the load at `base - vl` never reads before
            // `start`.
            unsafe {
                core::arch::asm!(
                    ".option push",
                    ".option arch, +v",
                    "vsetvli {vl}, {len}, e8, m1, ta, ma",
                    "sub {base}, {base}, {vl}",
                    "vle8ff.v v8, ({base})",
                    "vmseq.vx v0, v8, {n}",
                    "vfirst.m {idx}, v0",
                    ".option pop",
                    vl = inout(reg) vl,
                    idx = out(reg) idx,
                    base = inout(reg) base,
                    len = in(reg) remaining,
                    n = in(reg) needle,
                    out("v0") _, out("v8") _,
                    options(nostack),
                );
            }
            if idx >= 0 {
                // `vfirst.m` only reports the first match in the window, but
                // we want the last one. Walk backwards from the end of the
                // window, which stops at the first hit.
                let mut i = vl;
                while i > 0 {
                    i -= 1;
                    if *base.add(i) == needle {
                        return Some(base.add(i));
                    }
                }
            }
        }
        None
    }

    /// Counts all occurrences of the needle in the given haystack.
    ///
    /// # Safety
    ///
    /// Same as [`One::find_raw`].
    #[inline(always)]
    pub(crate) unsafe fn count_raw(
        &self,
        start: *const u8,
        end: *const u8,
    ) -> usize {
        if start >= end {
            return 0;
        }
        let mut cur = start;
        let needle = self.s1;
        let mut count = 0usize;
        while cur < end {
            let remaining = end.distance(cur);
            let vl: usize;
            let cnt: usize;
            // SAFETY: Same as `find_raw`.
            unsafe {
                core::arch::asm!(
                    ".option push",
                    ".option arch, +v",
                    "vsetvli {vl}, {len}, e8, m1, ta, ma",
                    "vle8ff.v v8, ({p})",
                    "vmseq.vx v0, v8, {n}",
                    "vcpop.m {cnt}, v0",
                    ".option pop",
                    vl = out(reg) vl,
                    cnt = out(reg) cnt,
                    p = in(reg) cur,
                    len = in(reg) remaining,
                    n = in(reg) needle,
                    out("v0") _, out("v8") _,
                    options(nostack),
                );
            }
            count += cnt;
            cur = cur.add(vl);
        }
        count
    }

    /// Returns an iterator over all occurrences of the needle bytes in the
    /// given haystack.
    ///
    /// The iterator returned implements `DoubleEndedIterator`. This means it
    /// can also be used to find occurrences in reverse order.
    #[inline]
    pub(crate) fn iter<'a, 'h>(
        &'a self,
        haystack: &'h [u8],
    ) -> OneIter<'a, 'h> {
        OneIter { searcher: self, it: generic::Iter::new(haystack) }
    }
}

/// An iterator over all occurrences of a single byte in a haystack.
///
/// This iterator implements `DoubleEndedIterator`, which means it can also
/// be used to find occurrences in reverse order.
#[derive(Clone, Debug)]
pub(crate) struct OneIter<'a, 'h> {
    searcher: &'a One,
    it: generic::Iter<'h>,
}

impl<'a, 'h> Iterator for OneIter<'a, 'h> {
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<usize> {
        // SAFETY: We rely on the generic iterator to provide valid start and
        // end pointers, but we guarantee that any pointer returned by
        // 'find_raw' falls within the bounds of those pointers.
        unsafe { self.it.next(|s, e| self.searcher.find_raw(s, e)) }
    }

    #[inline]
    fn count(self) -> usize {
        self.it.count(|s, e| {
            // SAFETY: We rely on the generic iterator to return valid start
            // and end pointers.
            unsafe { self.searcher.count_raw(s, e) }
        })
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.it.size_hint()
    }
}

impl<'a, 'h> DoubleEndedIterator for OneIter<'a, 'h> {
    #[inline]
    fn next_back(&mut self) -> Option<usize> {
        // SAFETY: We rely on the generic iterator to provide valid start and
        // end pointers, but we guarantee that any pointer returned by
        // 'rfind_raw' falls within the bounds of those pointers.
        unsafe { self.it.next_back(|s, e| self.searcher.rfind_raw(s, e)) }
    }
}

impl<'a, 'h> core::iter::FusedIterator for OneIter<'a, 'h> {}

/// Finds all occurrences of two bytes in a haystack.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Two {
    s1: u8,
    s2: u8,
}

impl Two {
    /// Create a new searcher that finds occurrences of either byte given.
    ///
    /// # Safety
    ///
    /// Callers must guarantee that the `V` extension is available in the
    /// current environment.
    #[inline(always)]
    pub(crate) unsafe fn new_unchecked(needle1: u8, needle2: u8) -> Two {
        Two { s1: needle1, s2: needle2 }
    }

    /// Returns the needles given to [`Two::new_unchecked`].
    #[inline(always)]
    pub(crate) fn needle1(&self) -> u8 {
        self.s1
    }

    /// Returns the needles given to [`Two::new_unchecked`].
    #[inline(always)]
    pub(crate) fn needle2(&self) -> u8 {
        self.s2
    }

    /// Return a pointer to the first occurrence of either needle.
    ///
    /// # Safety
    ///
    /// Same as [`One::find_raw`].
    #[inline(always)]
    pub(crate) unsafe fn find_raw(
        &self,
        start: *const u8,
        end: *const u8,
    ) -> Option<*const u8> {
        if start >= end {
            return None;
        }
        let mut cur = start;
        let (n1, n2) = (self.s1, self.s2);
        while cur < end {
            let remaining = end.distance(cur);
            let vl: usize;
            let idx: isize;
            // SAFETY: Same as `One::find_raw`.
            unsafe {
                core::arch::asm!(
                    ".option push",
                    ".option arch, +v",
                    "vsetvli {vl}, {len}, e8, m1, ta, ma",
                    "vle8ff.v v8, ({p})",
                    "vmseq.vx v0, v8, {n1}",
                    "vmseq.vx v1, v8, {n2}",
                    "vmor.mm v0, v0, v1",
                    "vfirst.m {idx}, v0",
                    ".option pop",
                    vl = out(reg) vl,
                    idx = out(reg) idx,
                    p = in(reg) cur,
                    len = in(reg) remaining,
                    n1 = in(reg) n1,
                    n2 = in(reg) n2,
                    out("v0") _, out("v1") _, out("v8") _,
                    options(nostack),
                );
            }
            if idx >= 0 {
                return Some(cur.add(idx as usize));
            }
            cur = cur.add(vl);
        }
        None
    }

    /// Return a pointer to the last occurrence of either needle.
    ///
    /// # Safety
    ///
    /// Same as [`One::find_raw`].
    #[inline(always)]
    pub(crate) unsafe fn rfind_raw(
        &self,
        start: *const u8,
        end: *const u8,
    ) -> Option<*const u8> {
        if start >= end {
            return None;
        }
        let (n1, n2) = (self.s1, self.s2);
        let mut base = end;
        while base > start {
            let remaining = base.distance(start);
            let mut vl: usize = 0;
            let idx: isize;
            // SAFETY: Same as `One::rfind_raw`.
            unsafe {
                core::arch::asm!(
                    ".option push",
                    ".option arch, +v",
                    "vsetvli {vl}, {len}, e8, m1, ta, ma",
                    "sub {base}, {base}, {vl}",
                    "vle8ff.v v8, ({base})",
                    "vmseq.vx v0, v8, {n1}",
                    "vmseq.vx v1, v8, {n2}",
                    "vmor.mm v0, v0, v1",
                    "vfirst.m {idx}, v0",
                    ".option pop",
                    vl = inout(reg) vl,
                    idx = out(reg) idx,
                    base = inout(reg) base,
                    len = in(reg) remaining,
                    n1 = in(reg) n1,
                    n2 = in(reg) n2,
                    out("v0") _, out("v1") _, out("v8") _,
                    options(nostack),
                );
            }
            if idx >= 0 {
                let mut i = vl;
                while i > 0 {
                    i -= 1;
                    let b = *base.add(i);
                    if b == n1 || b == n2 {
                        return Some(base.add(i));
                    }
                }
            }
        }
        None
    }

    /// Returns an iterator over all occurrences of either needle byte in the
    /// given haystack.
    #[inline]
    pub(crate) fn iter<'a, 'h>(
        &'a self,
        haystack: &'h [u8],
    ) -> TwoIter<'a, 'h> {
        TwoIter { searcher: self, it: generic::Iter::new(haystack) }
    }
}

/// An iterator over all occurrences of two possible bytes in a haystack.
#[derive(Clone, Debug)]
pub(crate) struct TwoIter<'a, 'h> {
    searcher: &'a Two,
    it: generic::Iter<'h>,
}

impl<'a, 'h> Iterator for TwoIter<'a, 'h> {
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<usize> {
        // SAFETY: Same as `OneIter::next`.
        unsafe { self.it.next(|s, e| self.searcher.find_raw(s, e)) }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.it.size_hint()
    }
}

impl<'a, 'h> DoubleEndedIterator for TwoIter<'a, 'h> {
    #[inline]
    fn next_back(&mut self) -> Option<usize> {
        // SAFETY: Same as `OneIter::next_back`.
        unsafe { self.it.next_back(|s, e| self.searcher.rfind_raw(s, e)) }
    }
}

impl<'a, 'h> core::iter::FusedIterator for TwoIter<'a, 'h> {}

/// Finds all occurrences of three bytes in a haystack.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Three {
    s1: u8,
    s2: u8,
    s3: u8,
}

impl Three {
    /// Create a new searcher that finds occurrences of any byte given.
    ///
    /// # Safety
    ///
    /// Callers must guarantee that the `V` extension is available in the
    /// current environment.
    #[inline(always)]
    pub(crate) unsafe fn new_unchecked(n1: u8, n2: u8, n3: u8) -> Three {
        Three { s1: n1, s2: n2, s3: n3 }
    }

    /// Returns the first needle.
    #[inline(always)]
    pub(crate) fn needle1(&self) -> u8 {
        self.s1
    }

    /// Returns the second needle.
    #[inline(always)]
    pub(crate) fn needle2(&self) -> u8 {
        self.s2
    }

    /// Returns the third needle.
    #[inline(always)]
    pub(crate) fn needle3(&self) -> u8 {
        self.s3
    }

    /// Return a pointer to the first occurrence of any needle.
    ///
    /// # Safety
    ///
    /// Same as [`One::find_raw`].
    #[inline(always)]
    pub(crate) unsafe fn find_raw(
        &self,
        start: *const u8,
        end: *const u8,
    ) -> Option<*const u8> {
        if start >= end {
            return None;
        }
        let mut cur = start;
        let (n1, n2, n3) = (self.s1, self.s2, self.s3);
        while cur < end {
            let remaining = end.distance(cur);
            let vl: usize;
            let idx: isize;
            // SAFETY: Same as `One::find_raw`.
            unsafe {
                core::arch::asm!(
                    ".option push",
                    ".option arch, +v",
                    "vsetvli {vl}, {len}, e8, m1, ta, ma",
                    "vle8ff.v v8, ({p})",
                    "vmseq.vx v0, v8, {n1}",
                    "vmseq.vx v1, v8, {n2}",
                    "vmseq.vx v2, v8, {n3}",
                    "vmor.mm v0, v0, v1",
                    "vmor.mm v0, v0, v2",
                    "vfirst.m {idx}, v0",
                    ".option pop",
                    vl = out(reg) vl,
                    idx = out(reg) idx,
                    p = in(reg) cur,
                    len = in(reg) remaining,
                    n1 = in(reg) n1,
                    n2 = in(reg) n2,
                    n3 = in(reg) n3,
                    out("v0") _,
                    out("v1") _,
                    out("v2") _,
                    out("v8") _,
                    options(nostack),
                );
            }
            if idx >= 0 {
                return Some(cur.add(idx as usize));
            }
            cur = cur.add(vl);
        }
        None
    }

    /// Return a pointer to the last occurrence of any needle.
    ///
    /// # Safety
    ///
    /// Same as [`One::find_raw`].
    #[inline(always)]
    pub(crate) unsafe fn rfind_raw(
        &self,
        start: *const u8,
        end: *const u8,
    ) -> Option<*const u8> {
        if start >= end {
            return None;
        }
        let (n1, n2, n3) = (self.s1, self.s2, self.s3);
        let mut base = end;
        while base > start {
            let remaining = base.distance(start);
            let mut vl: usize = 0;
            let idx: isize;
            // SAFETY: Same as `One::rfind_raw`.
            unsafe {
                core::arch::asm!(
                    ".option push",
                    ".option arch, +v",
                    "vsetvli {vl}, {len}, e8, m1, ta, ma",
                    "sub {base}, {base}, {vl}",
                    "vle8ff.v v8, ({base})",
                    "vmseq.vx v0, v8, {n1}",
                    "vmseq.vx v1, v8, {n2}",
                    "vmseq.vx v2, v8, {n3}",
                    "vmor.mm v0, v0, v1",
                    "vmor.mm v0, v0, v2",
                    "vfirst.m {idx}, v0",
                    ".option pop",
                    vl = inout(reg) vl,
                    idx = out(reg) idx,
                    base = inout(reg) base,
                    len = in(reg) remaining,
                    n1 = in(reg) n1,
                    n2 = in(reg) n2,
                    n3 = in(reg) n3,
                    out("v0") _,
                    out("v1") _,
                    out("v2") _,
                    out("v8") _,
                    options(nostack),
                );
            }
            if idx >= 0 {
                let mut i = vl;
                while i > 0 {
                    i -= 1;
                    let b = *base.add(i);
                    if b == n1 || b == n2 || b == n3 {
                        return Some(base.add(i));
                    }
                }
            }
        }
        None
    }

    /// Returns an iterator over all occurrences of any needle byte in the
    /// given haystack.
    #[inline]
    pub(crate) fn iter<'a, 'h>(
        &'a self,
        haystack: &'h [u8],
    ) -> ThreeIter<'a, 'h> {
        ThreeIter { searcher: self, it: generic::Iter::new(haystack) }
    }
}

/// An iterator over all occurrences of three possible bytes in a haystack.
#[derive(Clone, Debug)]
pub(crate) struct ThreeIter<'a, 'h> {
    searcher: &'a Three,
    it: generic::Iter<'h>,
}

impl<'a, 'h> Iterator for ThreeIter<'a, 'h> {
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<usize> {
        // SAFETY: Same as `OneIter::next`.
        unsafe { self.it.next(|s, e| self.searcher.find_raw(s, e)) }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.it.size_hint()
    }
}

impl<'a, 'h> DoubleEndedIterator for ThreeIter<'a, 'h> {
    #[inline]
    fn next_back(&mut self) -> Option<usize> {
        // SAFETY: Same as `OneIter::next_back`.
        unsafe { self.it.next_back(|s, e| self.searcher.rfind_raw(s, e)) }
    }
}

impl<'a, 'h> core::iter::FusedIterator for ThreeIter<'a, 'h> {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exercises the RVV searchers against the architecture independent
    /// implementations on a variety of haystack shapes.
    ///
    /// Note that these tests only exercise the RVV path when the test binary
    /// is running on hardware (or an emulator) with the `V` extension.
    #[test]
    fn one_forward() {
        crate::tests::memchr::Runner::new(1).forward_iter(
            |haystack, needles| {
                Some(
                    unsafe { One::new_unchecked(needles[0]) }
                        .iter(haystack)
                        .collect(),
                )
            },
        );
    }

    #[test]
    fn one_reverse() {
        crate::tests::memchr::Runner::new(1).reverse_iter(
            |haystack, needles| {
                Some(
                    unsafe { One::new_unchecked(needles[0]) }
                        .iter(haystack)
                        .rev()
                        .collect(),
                )
            },
        );
    }

    #[test]
    fn one_count() {
        crate::tests::memchr::Runner::new(1).count_iter(
            |haystack, needles| {
                Some(
                    unsafe { One::new_unchecked(needles[0]) }
                        .iter(haystack)
                        .count(),
                )
            },
        );
    }

    #[test]
    fn two_forward() {
        crate::tests::memchr::Runner::new(2).forward_iter(
            |haystack, needles| {
                let n1 = needles.get(0).copied()?;
                let n2 = needles.get(1).copied()?;
                Some(
                    unsafe { Two::new_unchecked(n1, n2) }
                        .iter(haystack)
                        .collect(),
                )
            },
        );
    }

    #[test]
    fn two_reverse() {
        crate::tests::memchr::Runner::new(2).reverse_iter(
            |haystack, needles| {
                let n1 = needles.get(0).copied()?;
                let n2 = needles.get(1).copied()?;
                Some(
                    unsafe { Two::new_unchecked(n1, n2) }
                        .iter(haystack)
                        .rev()
                        .collect(),
                )
            },
        );
    }

    #[test]
    fn three_forward() {
        crate::tests::memchr::Runner::new(3).forward_iter(
            |haystack, needles| {
                let n1 = needles.get(0).copied()?;
                let n2 = needles.get(1).copied()?;
                let n3 = needles.get(2).copied()?;
                Some(
                    unsafe { Three::new_unchecked(n1, n2, n3) }
                        .iter(haystack)
                        .collect(),
                )
            },
        );
    }

    #[test]
    fn three_reverse() {
        crate::tests::memchr::Runner::new(3).reverse_iter(
            |haystack, needles| {
                let n1 = needles.get(0).copied()?;
                let n2 = needles.get(1).copied()?;
                let n3 = needles.get(2).copied()?;
                Some(
                    unsafe { Three::new_unchecked(n1, n2, n3) }
                        .iter(haystack)
                        .rev()
                        .collect(),
                )
            },
        );
    }
}
