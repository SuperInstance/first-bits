//! The two loops that take the time. Both add up `q[i] * code[i]`, where every
//! byte holds two codes from 0 to 15: number `i` in the lower half of byte `i`,
//! number `i + half` in the upper.

/// For all vectors: a query in steps of 7 bits.
pub(crate) type Rough = fn(&[i8], &[i8], &[u8]) -> i32;
/// For the few that are left: a query in steps of 11 bits.
pub(crate) type Fine = fn(&[i16], &[i16], &[u8]) -> i32;

macro_rules! plain {
    ($name:ident, $step:ty) => {
        #[inline(always)]
        fn $name(lower: &[$step], upper: &[$step], codes: &[u8]) -> i32 {
            let n = codes.len();
            let (lower, upper) = (&lower[..n], &upper[..n]);
            let mut sum = 0i32;
            for i in 0..n {
                sum += i32::from(lower[i]) * i32::from(codes[i] & 15);
                sum += i32::from(upper[i]) * i32::from(codes[i] >> 4);
            }
            sum
        }
    };
}
plain!(rough, i8);
plain!(fine, i16);

/// The fastest loops that this machine can run. All give the same whole numbers.
pub(crate) fn best() -> (Rough, Fine) {
    #[cfg(target_arch = "x86_64")]
    if let Some(found) = x86::best() {
        return found;
    }
    (rough, fine)
}

#[cfg(target_arch = "x86_64")]
#[allow(unsafe_code)]
mod x86 {
    use super::{Fine, Rough};
    use std::arch::{is_x86_feature_detected, x86_64::*};

    pub fn best() -> Option<(Rough, Fine)> {
        // SAFETY of the calls: only after checking that the machine can.
        let avx2 = is_x86_feature_detected!("avx2");
        avx2.then_some((
            |l, u, c| unsafe { rough(l, u, c) },
            |l, u, c| unsafe { fine(l, u, c) },
        ))
    }

    #[target_feature(enable = "avx2")]
    unsafe fn fine(lower: &[i16], upper: &[i16], codes: &[u8]) -> i32 {
        super::fine(lower, upper, codes)
    }

    /// Compilers do not find this one: bytes times bytes, added in pairs.
    ///
    /// A pair is at most 2 * 15 * 128, so 8 of them stay within 16 bits: two
    /// halves of four blocks.
    #[target_feature(enable = "avx2")]
    unsafe fn rough(lower: &[i8], upper: &[i8], codes: &[u8]) -> i32 {
        let n = codes.len();
        let (lower, upper) = (&lower[..n], &upper[..n]);
        let (nibble, one) = (_mm256_set1_epi8(15), _mm256_set1_epi16(1));
        let mut sum = _mm256_setzero_si256();
        let whole = n / 32 * 32;
        let mut i = 0;
        while i < whole {
            let end = whole.min(i + 128);
            let mut pairs = _mm256_setzero_si256();
            while i < end {
                // SAFETY: i + 32 <= whole <= n, the length of all three.
                let c = _mm256_loadu_si256(codes.as_ptr().add(i).cast());
                let l = _mm256_loadu_si256(lower.as_ptr().add(i).cast());
                let u = _mm256_loadu_si256(upper.as_ptr().add(i).cast());
                let low = _mm256_and_si256(c, nibble);
                let high = _mm256_and_si256(_mm256_srli_epi16::<4>(c), nibble);
                pairs = _mm256_add_epi16(pairs, _mm256_maddubs_epi16(low, l));
                pairs = _mm256_add_epi16(pairs, _mm256_maddubs_epi16(high, u));
                i += 32;
            }
            sum = _mm256_add_epi32(sum, _mm256_madd_epi16(pairs, one));
        }
        let mut parts = [0i32; 8];
        _mm256_storeu_si256(parts.as_mut_ptr().cast(), sum);
        parts.iter().sum::<i32>() + super::rough(&lower[whole..], &upper[whole..], &codes[whole..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slowly(q: &[i64], codes: &[u8]) -> i64 {
        let n = codes.len();
        (0..n)
            .map(|i| q[i] * i64::from(codes[i] % 16) + q[n + i] * i64::from(codes[i] / 16))
            .sum()
    }

    #[test]
    fn all_loops_agree_and_none_overflows() {
        let (rough, fine) = best();
        for n in (0..300).chain([32_768]) {
            for kind in 0..3 {
                let code = |i: usize| if kind == 0 { (i * 37 % 256) as u8 } else { 255 };
                let codes: Vec<u8> = (0..n).map(code).collect();
                let steps = |most: i64| -> Vec<i64> {
                    let step = |i: usize| match kind {
                        0 => (i as i64 * 7919) % (most + 1) * if i % 3 == 0 { -1 } else { 1 },
                        1 => most,
                        _ => -most,
                    };
                    (0..2 * n).map(step).collect()
                };
                let q = steps(127);
                let small: Vec<i8> = q.iter().map(|&q| q as i8).collect();
                let want = slowly(&q, &codes);
                assert_eq!(i64::from(rough(&small[..n], &small[n..], &codes)), want);
                assert_eq!(
                    i64::from(super::rough(&small[..n], &small[n..], &codes)),
                    want
                );
                let q = steps(2047);
                let large: Vec<i16> = q.iter().map(|&q| q as i16).collect();
                let want = slowly(&q, &codes);
                assert_eq!(i64::from(fine(&large[..n], &large[n..], &codes)), want);
                assert_eq!(
                    i64::from(super::fine(&large[..n], &large[n..], &codes)),
                    want
                );
            }
        }
    }
}
