//! The image comparison of `compare` and `save` (T406 point 4): two 8-bit RGB images in the
//! sensor's orientation are aligned by a small offset search, then compared on their common area,
//! once on the values as they come and once linear, after each image's own tone curve is undone.
//!
//! Every pixel access is bounds-checked (`get`): the images may differ in size, and an offset
//! may put one partly outside the other.

/// The PSNR written for two identical images (no difference, so an infinite ratio).
pub const PSNR_CAP_DB: f64 = 100.0;

/// The largest offset tried each way by [`find_offset`].
pub const MAX_OFFSET: i64 = 16;

/// The number of sampled pixels the offset search aims at per offset (the step between samples
/// grows with the image; a small image is searched on every pixel).
const SEARCH_SAMPLES: f64 = 250_000.0;

/// An 8-bit RGB image, 3 bytes per pixel, rows top to bottom.
#[derive(Clone, PartialEq, Eq)]
pub struct Image8 {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl std::fmt::Debug for Image8 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image8({}x{})", self.width, self.height)
    }
}

impl Image8 {
    /// An image whose data has exactly `width × height × 3` bytes.
    pub fn new(width: usize, height: usize, data: Vec<u8>) -> Result<Image8, String> {
        let expected = width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(3))
            .ok_or_else(|| format!("an image of {width} x {height} pixels is too large"))?;
        if data.len() != expected {
            return Err(format!(
                "an image of {width} x {height} pixels needs {expected} bytes, not {}",
                data.len()
            ));
        }
        Ok(Image8 {
            width,
            height,
            data,
        })
    }

    /// The bytes of `w` pixels of row `y` from column `x`, if they lie inside the image.
    fn span(&self, x: usize, y: usize, w: usize) -> Option<&[u8]> {
        if y >= self.height || x.checked_add(w)? > self.width {
            return None;
        }
        let start = y.checked_mul(self.width)?.checked_add(x)?.checked_mul(3)?;
        self.data.get(start..start.checked_add(w.checked_mul(3)?)?)
    }

    /// A copy of the region (`x`, `y`, `w`, `h`), or `None` if it does not lie inside the image.
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Option<Image8> {
        if y.checked_add(h)? > self.height {
            return None;
        }
        let mut data = Vec::with_capacity(w.checked_mul(h)?.checked_mul(3)?);
        for row in y..y + h {
            data.extend_from_slice(self.span(x, row, w)?);
        }
        Image8::new(w, h, data).ok()
    }
}

/// Where image `b` lies against image `a`: `a`'s pixel (x, y) is compared with `b`'s pixel
/// (x + dx, y + dy).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offset {
    pub dx: i64,
    pub dy: i64,
}

impl Offset {
    /// Whether the offset lies on the edge of the search: the true offset may then be larger.
    pub fn at_edge(self) -> bool {
        self.dx.abs() >= MAX_OFFSET || self.dy.abs() >= MAX_OFFSET
    }
}

/// The common area of two images at an offset: `w × h` pixels from (`ax`, `ay`) in `a` and from
/// (`bx`, `by`) in `b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overlap {
    pub ax: usize,
    pub ay: usize,
    pub bx: usize,
    pub by: usize,
    pub w: usize,
    pub h: usize,
}

/// One axis of [`overlap`]: (start in a, start in b, length), or `None` when nothing overlaps.
fn overlap_axis(a_len: usize, b_len: usize, d: i64) -> Option<(usize, usize, usize)> {
    let a_len = i64::try_from(a_len).ok()?;
    let b_len = i64::try_from(b_len).ok()?;
    // a's coordinate x maps to b's x + d; both must lie inside their image.
    let start = 0i64.max(-d);
    let end = a_len.min(b_len.checked_sub(d)?);
    if end <= start {
        return None;
    }
    let a0 = usize::try_from(start).ok()?;
    let b0 = usize::try_from(start.checked_add(d)?).ok()?;
    let len = usize::try_from(end - start).ok()?;
    Some((a0, b0, len))
}

/// The common area of `a` and `b` at `offset`, or `None` if they do not overlap.
pub fn overlap(a: &Image8, b: &Image8, offset: Offset) -> Option<Overlap> {
    let (ax, bx, w) = overlap_axis(a.width, b.width, offset.dx)?;
    let (ay, by, h) = overlap_axis(a.height, b.height, offset.dy)?;
    Some(Overlap {
        ax,
        ay,
        bx,
        by,
        w,
        h,
    })
}

/// The mean absolute difference of all three channels on a grid of samples of the overlap.
fn sampled_difference(a: &Image8, b: &Image8, ov: Overlap) -> Option<f64> {
    let area = (ov.w as f64) * (ov.h as f64);
    let step = ((area / SEARCH_SAMPLES).sqrt().ceil() as usize).max(1);
    let (mut sum, mut count) = (0u64, 0u64);
    for y in (0..ov.h).step_by(step) {
        let ra = a.span(ov.ax, ov.ay + y, ov.w)?;
        let rb = b.span(ov.bx, ov.by + y, ov.w)?;
        for (pa, pb) in ra
            .as_chunks::<3>()
            .0
            .iter()
            .step_by(step)
            .zip(rb.as_chunks::<3>().0.iter().step_by(step))
        {
            for (va, vb) in pa.iter().zip(pb) {
                sum += u64::from(va.abs_diff(*vb));
            }
            count += 3;
        }
    }
    (count > 0).then(|| sum as f64 / count as f64)
}

/// The offset of up to ±[`MAX_OFFSET`] pixels each way that gives the smallest mean difference
/// (on a grid of samples), or `None` if no offset leaves a common area. On a tie the offset
/// nearest to zero wins.
pub fn find_offset(a: &Image8, b: &Image8) -> Option<Offset> {
    let mut best: Option<(f64, i64, Offset)> = None;
    for dy in -MAX_OFFSET..=MAX_OFFSET {
        for dx in -MAX_OFFSET..=MAX_OFFSET {
            let offset = Offset { dx, dy };
            let Some(ov) = overlap(a, b, offset) else {
                continue;
            };
            let Some(diff) = sampled_difference(a, b, ov) else {
                continue;
            };
            let distance = dx.abs() + dy.abs();
            let better = match best {
                None => true,
                Some((d, dist, _)) => diff < d || (diff == d && distance < dist),
            };
            if better {
                best = Some((diff, distance, offset));
            }
        }
    }
    best.map(|(_, _, offset)| offset)
}

/// The result of comparing the common area of two images. The values are in levels of 255:
/// for a linear comparison, the linear value (0–1) × 255.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    /// The pixels compared.
    pub pixels: u64,
    /// Per channel (R, G, B), the mean absolute difference.
    pub mean_abs: [f64; 3],
    /// Per channel, the largest absolute difference.
    pub max_abs: [f64; 3],
    /// The share (0–1) of pixels where any channel differs by more than the threshold.
    pub share_over: f64,
    /// The PSNR in dB against a peak of 255, [`PSNR_CAP_DB`] for identical images.
    pub psnr_db: f64,
    /// Per channel, the mean of `a` divided by the mean of `b` (NaN when `b`'s mean is 0).
    pub mean_ratio: [f64; 3],
}

/// Compares `a` and `b` on the overlap `ov`: each 8-bit value is first mapped through its
/// image's table (`lut_a`, `lut_b`, in levels of 255). A pixel counts in `share_over` when any
/// channel differs by more than `threshold`. `None` if the overlap does not lie inside both.
pub fn compare(
    a: &Image8,
    b: &Image8,
    ov: Overlap,
    lut_a: &[f64; 256],
    lut_b: &[f64; 256],
    threshold: f64,
) -> Option<Stats> {
    let mut sum_abs = [0f64; 3];
    let mut max_abs = [0f64; 3];
    let mut sum_a = [0f64; 3];
    let mut sum_b = [0f64; 3];
    let mut sum_sq = 0f64;
    let mut over = 0u64;
    let mut pixels = 0u64;
    for y in 0..ov.h {
        let ra = a.span(ov.ax, ov.ay + y, ov.w)?;
        let rb = b.span(ov.bx, ov.by + y, ov.w)?;
        for (pa, pb) in ra.as_chunks::<3>().0.iter().zip(rb.as_chunks::<3>().0) {
            let mut any = false;
            for c in 0..3 {
                let va = lut_a.get(usize::from(*pa.get(c)?))?;
                let vb = lut_b.get(usize::from(*pb.get(c)?))?;
                let d = (va - vb).abs();
                *sum_abs.get_mut(c)? += d;
                let m = max_abs.get_mut(c)?;
                *m = m.max(d);
                *sum_a.get_mut(c)? += va;
                *sum_b.get_mut(c)? += vb;
                sum_sq += d * d;
                any |= d > threshold;
            }
            over += u64::from(any);
            pixels += 1;
        }
    }
    if pixels == 0 {
        return None;
    }
    let n = pixels as f64;
    let mse = sum_sq / (n * 3.0);
    let psnr_db = if mse > 0.0 {
        (10.0 * (255.0 * 255.0 / mse).log10()).min(PSNR_CAP_DB)
    } else {
        PSNR_CAP_DB
    };
    let mut mean_ratio = [f64::NAN; 3];
    for ((r, sa), sb) in mean_ratio.iter_mut().zip(sum_a).zip(sum_b) {
        if sb > 0.0 {
            *r = sa / sb;
        }
    }
    Some(Stats {
        pixels,
        mean_abs: sum_abs.map(|s| s / n),
        max_abs,
        share_over: over as f64 / n,
        psnr_db,
        mean_ratio,
    })
}

/// The table that keeps the 8-bit values as they are.
pub fn identity_lut() -> [f64; 256] {
    std::array::from_fn(|v| v as f64)
}

/// The table that undoes a tone curve: each 8-bit value `v` becomes `inverse(v / 255) × 255`.
pub fn linear_lut(inverse: impl Fn(f64) -> f64) -> [f64; 256] {
    std::array::from_fn(|v| inverse(v as f64 / 255.0) * 255.0)
}

/// The sRGB curve (IEC 61966-2-1: 2.4, 12.92, linear crossover 0.0031308), linear → encoded.
/// Only the tests use the forward curve: the tool undoes curves, it does not apply them.
#[cfg(test)]
pub fn srgb_encode(l: f64) -> f64 {
    if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

/// The inverse of [`srgb_encode`], encoded → linear.
pub fn srgb_decode(v: f64) -> f64 {
    if v <= 0.003_130_8 * 12.92 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// A power curve with a linear toe, `V = slope × L` below `toe` and `(1 + a) L^power − a`
/// above, with the toe and `a` chosen so that the two parts meet with the same slope. With
/// power 0.45 and slope 4.5 this is LibRaw's default output curve (BT.709-like), which
/// `rawstride-libraw` leaves as it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToeCurve {
    pub power: f64,
    pub slope: f64,
    /// The linear value where the toe ends.
    pub toe: f64,
    /// The offset `a` of the power part.
    pub offset: f64,
}

impl ToeCurve {
    /// Solves for the toe: from the equal slope, `a = slope × t × (1/power − 1)`, and from the
    /// equal value, `1 + a = slope × t^(1 − power) / power`; `t` is found by bisection.
    /// `None` for a power outside (0, 1) or a slope not above 1.
    pub fn new(power: f64, slope: f64) -> Option<ToeCurve> {
        if !(power > 0.0 && power < 1.0 && slope > 1.0) {
            return None;
        }
        let f =
            |t: f64| 1.0 + slope * t * (1.0 / power - 1.0) - slope * t.powf(1.0 - power) / power;
        // f is positive near 0 (it tends to 1) and negative at 1/slope for these parameters.
        let (mut lo, mut hi) = (1e-12, 1.0 / slope);
        if f(lo) <= 0.0 || f(hi) >= 0.0 {
            return None;
        }
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if f(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let toe = 0.5 * (lo + hi);
        Some(ToeCurve {
            power,
            slope,
            toe,
            offset: slope * toe * (1.0 / power - 1.0),
        })
    }

    /// LibRaw's default output curve: power 0.45, toe slope 4.5.
    pub fn libraw_default() -> Option<ToeCurve> {
        ToeCurve::new(0.45, 4.5)
    }

    /// Linear → encoded (used by the tests only, as [`srgb_encode`]).
    #[cfg(test)]
    pub fn encode(&self, l: f64) -> f64 {
        if l < self.toe {
            l * self.slope
        } else {
            (1.0 + self.offset) * l.powf(self.power) - self.offset
        }
    }

    /// Encoded → linear (the inverse of [`encode`](Self::encode)).
    pub fn decode(&self, v: f64) -> f64 {
        if v < self.toe * self.slope {
            v / self.slope
        } else {
            ((v + self.offset) / (1.0 + self.offset)).powf(1.0 / self.power)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A textured test image: every pixel and channel a different pseudo-random value.
    fn noise(width: usize, height: usize, seed: u64) -> Image8 {
        let mut data = Vec::with_capacity(width * height * 3);
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for _ in 0..width * height * 3 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            data.push((s >> 24) as u8);
        }
        Image8::new(width, height, data).expect("test image")
    }

    #[test]
    fn identical_images_give_zero_difference_and_the_psnr_cap() {
        let a = noise(48, 32, 1);
        let b = a.clone();
        let offset = find_offset(&a, &b).expect("offset");
        assert_eq!(offset, Offset { dx: 0, dy: 0 });
        let ov = overlap(&a, &b, offset).expect("overlap");
        let lut = identity_lut();
        let s = compare(&a, &b, ov, &lut, &lut, 8.0).expect("stats");
        assert_eq!(s.pixels, 48 * 32);
        assert_eq!(s.mean_abs, [0.0; 3]);
        assert_eq!(s.max_abs, [0.0; 3]);
        assert_eq!(s.share_over, 0.0);
        assert_eq!(s.psnr_db, PSNR_CAP_DB);
        for r in s.mean_ratio {
            assert!((r - 1.0).abs() < 1e-12, "{r}");
        }
    }

    #[test]
    fn a_shifted_image_is_found_at_its_offset() {
        let big = noise(80, 70, 7);
        // a is the region from (10, 12); b the region from (13, 10). a's (x, y) is big's
        // (x + 10, y + 12) = b's (x − 3, y + 2).
        let a = big.crop(10, 12, 50, 40).expect("crop a");
        let b = big.crop(13, 10, 50, 40).expect("crop b");
        let offset = find_offset(&a, &b).expect("offset");
        assert_eq!(offset, Offset { dx: -3, dy: 2 });
        assert!(!offset.at_edge());
        let ov = overlap(&a, &b, offset).expect("overlap");
        assert_eq!((ov.w, ov.h), (47, 38));
        let lut = identity_lut();
        let s = compare(&a, &b, ov, &lut, &lut, 8.0).expect("stats");
        assert_eq!(s.max_abs, [0.0; 3]);
    }

    #[test]
    fn an_offset_on_the_search_edge_is_flagged() {
        assert!(Offset { dx: 16, dy: 0 }.at_edge());
        assert!(Offset { dx: 0, dy: -16 }.at_edge());
        assert!(!Offset { dx: 15, dy: -15 }.at_edge());
    }

    #[test]
    fn a_red_channel_scaled_by_1_1_gives_a_red_mean_ratio_of_1_1() {
        // Values up to 200 so that × 1.1 stays below 255 and is not clipped.
        let mut b = noise(40, 30, 3);
        for v in &mut b.data {
            *v = (u32::from(*v) * 200 / 255) as u8;
        }
        let mut a = b.clone();
        for px in a.data.as_chunks_mut::<3>().0 {
            px[0] = (f64::from(px[0]) * 1.1).round() as u8;
        }
        let ov = overlap(&a, &b, Offset { dx: 0, dy: 0 }).expect("overlap");
        let lut = identity_lut();
        let s = compare(&a, &b, ov, &lut, &lut, 8.0).expect("stats");
        assert!((s.mean_ratio[0] - 1.1).abs() < 0.01, "{:?}", s.mean_ratio);
        assert!((s.mean_ratio[1] - 1.0).abs() < 1e-12, "{:?}", s.mean_ratio);
        assert!((s.mean_ratio[2] - 1.0).abs() < 1e-12, "{:?}", s.mean_ratio);
        assert!(s.mean_abs[0] > 0.0);
        assert_eq!(s.mean_abs[1], 0.0);
        assert_eq!(s.mean_abs[2], 0.0);
    }

    #[test]
    fn images_of_different_sizes_are_compared_on_their_common_area() {
        let a = noise(40, 30, 5);
        let b = noise(50, 20, 6);
        for (dx, dy) in [(0, 0), (16, 16), (-16, -16), (16, -16), (-16, 16), (5, -3)] {
            let offset = Offset { dx, dy };
            let ov = overlap(&a, &b, offset).expect("overlap");
            // The common area lies inside both images.
            assert!(
                ov.ax + ov.w <= a.width && ov.ay + ov.h <= a.height,
                "{ov:?}"
            );
            assert!(
                ov.bx + ov.w <= b.width && ov.by + ov.h <= b.height,
                "{ov:?}"
            );
            let lut = identity_lut();
            let s = compare(&a, &b, ov, &lut, &lut, 8.0).expect("stats");
            assert_eq!(s.pixels, (ov.w * ov.h) as u64);
        }
        // The search itself runs over every offset without leaving either image.
        assert!(find_offset(&a, &b).is_some());
        // Images that cannot overlap at an offset give no common area.
        let tiny = noise(4, 4, 9);
        assert_eq!(overlap(&tiny, &tiny, Offset { dx: 4, dy: 0 }), None);
        assert_eq!(overlap(&tiny, &tiny, Offset { dx: 0, dy: -5 }), None);
    }

    #[test]
    fn a_crop_outside_the_image_is_refused() {
        let a = noise(10, 10, 2);
        assert!(a.crop(5, 5, 5, 5).is_some());
        assert!(a.crop(6, 5, 5, 5).is_none());
        assert!(a.crop(5, 6, 5, 5).is_none());
        assert!(Image8::new(2, 2, vec![0; 11]).is_err());
    }

    #[test]
    fn each_inverse_tone_curve_undoes_its_forward_curve() {
        let curve = ToeCurve::libraw_default().expect("curve");
        // LibRaw's 0.45 / 4.5 curve meets BT.709's published constants.
        assert!((curve.toe - 0.018).abs() < 0.0005, "{curve:?}");
        assert!((curve.offset - 0.099).abs() < 0.001, "{curve:?}");
        for v in 0..=255u32 {
            let enc = f64::from(v) / 255.0;
            let back = (srgb_encode(srgb_decode(enc)) * 255.0).round();
            assert!((back - f64::from(v)).abs() <= 1.0, "sRGB {v} -> {back}");
            let back = (curve.encode(curve.decode(enc)) * 255.0).round();
            assert!((back - f64::from(v)).abs() <= 1.0, "LibRaw {v} -> {back}");
        }
        // And the other way round: linear values through the curve and back.
        for i in 0..=1000u32 {
            let l = f64::from(i) / 1000.0;
            assert!((srgb_decode(srgb_encode(l)) - l).abs() < 1e-9);
            assert!((curve.decode(curve.encode(l)) - l).abs() < 1e-9);
        }
        // The tables map 0 and 255 to 0 and 255.
        let lut = linear_lut(srgb_decode);
        assert_eq!(lut[0], 0.0);
        assert!((lut[255] - 255.0).abs() < 1e-9);
    }
}
