//! Tests for the decoder: generated files (`tiff::encoder::TiffEncoder`, or by hand for a
//! palette TIFF), limits, the decode lock and error kinds.

use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use moxcms::ColorProfile;
use rawstride_colour::{Profile, TransformCache};
use tiff::encoder::compression::Lzw;
use tiff::encoder::{TiffEncoder, TiffValue, colortype};
use tiff::tags::Tag;

use super::*;

/// Removes `path`, the folder of one test file. Another program, such as a virus scanner,
/// can have a file open for a moment, so a removal that fails is tried again. The time
/// limit only stops a removal that would never end; the test then says what is left and
/// does not fail, since this also runs while a failed test unwinds.
fn remove_when_closed(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let error = match std::fs::remove_dir_all(path) {
            Ok(()) => return,
            Err(error) => error,
        };
        if matches!(path.try_exists(), Ok(false)) {
            return;
        }
        if Instant::now() >= deadline {
            // Not `eprintln!`: its text is hidden when the test passes.
            let _ = writeln!(
                std::io::stderr(),
                "a test could not remove {}: {error}",
                path.display()
            );
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A test file in a folder of its own, removed when this is dropped.
struct TempFile {
    folder: PathBuf,
    path: PathBuf,
}

impl std::ops::Deref for TempFile {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        remove_when_closed(&self.folder);
    }
}

/// Writes `bytes` to `name` in a folder of its own.
fn temp_file(name: &str, bytes: &[u8]) -> TempFile {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "rawstride-tiff-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&folder).unwrap();
    // Made before the write, so that a failed write leaves nothing.
    let file = TempFile {
        path: folder.join(name),
        folder,
    };
    std::fs::write(&file.path, bytes).unwrap();
    file
}

fn encode<C: colortype::ColorType>(width: u32, height: u32, data: &[C::Inner]) -> Vec<u8>
where
    [C::Inner]: TiffValue,
{
    let mut out = Cursor::new(Vec::new());
    TiffEncoder::new(&mut out)
        .unwrap()
        .write_image::<C>(width, height, data)
        .unwrap();
    out.into_inner()
}

fn encode_lzw<C: colortype::ColorType>(width: u32, height: u32, data: &[C::Inner]) -> Vec<u8>
where
    [C::Inner]: TiffValue,
{
    let mut out = Cursor::new(Vec::new());
    TiffEncoder::new(&mut out)
        .unwrap()
        .write_image_with_compression::<C, _>(width, height, Lzw, data)
        .unwrap();
    out.into_inner()
}

fn decode(path: &Path) -> Rgb8 {
    decode_rgb8(path, None).unwrap()
}

/// 2×2 RGB pixels, every byte different.
const RGB_2X2: [u8; 12] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];

#[test]
fn rgb8_decodes_to_the_same_bytes() {
    let path = temp_file("rgb8.tif", &encode::<colortype::RGB8>(2, 2, &RGB_2X2));
    let img = decode(&path);
    assert_eq!((img.width, img.height), (2, 2));
    assert_eq!(img.data, RGB_2X2.to_vec());
}

#[test]
fn rgb16_decodes_to_the_top_bytes() {
    let samples: Vec<u16> = RGB_2X2.iter().map(|&v| u16::from(v) << 8 | 0xAB).collect();
    let path = temp_file("rgb16.tif", &encode::<colortype::RGB16>(2, 2, &samples));
    assert_eq!(decode(&path).data, RGB_2X2.to_vec());
}

#[test]
fn gray8_decodes_to_grey_rgb() {
    let path = temp_file(
        "gray8.tif",
        &encode::<colortype::Gray8>(2, 2, &[0, 64, 128, 255]),
    );
    assert_eq!(
        decode(&path).data,
        vec![0, 0, 0, 64, 64, 64, 128, 128, 128, 255, 255, 255]
    );
}

#[test]
fn rgba8_drops_the_alpha() {
    let rgba = [
        10, 20, 30, 1, 40, 50, 60, 2, 70, 80, 90, 3, 100, 110, 120, 4,
    ];
    let path = temp_file("rgba8.tif", &encode::<colortype::RGBA8>(2, 2, &rgba));
    assert_eq!(decode(&path).data, RGB_2X2.to_vec());
}

#[test]
fn cmyk8_is_converted_naively() {
    let cmyk = [
        0, 0, 0, 0, // white
        255, 255, 255, 0, // black
        0, 255, 0, 0, // magenta -> (255, 0, 255)
        0, 0, 0, 255, // full black
    ];
    let path = temp_file("cmyk8.tif", &encode::<colortype::CMYK8>(2, 2, &cmyk));
    assert_eq!(
        decode(&path).data,
        vec![255, 255, 255, 0, 0, 0, 255, 0, 255, 0, 0, 0]
    );
}

#[test]
fn rgb_float_is_clamped_to_0_1() {
    let samples = [
        0.0f32, 1.0, 0.5, //
        2.0, -1.0, 0.25, //
        1.0, 1.0, 1.0, //
        0.0, 0.0, 0.0,
    ];
    let path = temp_file(
        "rgbf32.tif",
        &encode::<colortype::RGB32Float>(2, 2, &samples),
    );
    assert_eq!(
        decode(&path).data,
        vec![0, 255, 128, 255, 0, 64, 255, 255, 255, 0, 0, 0]
    );
}

#[test]
fn lzw_decodes_like_its_uncompressed_twin() {
    let (w, h) = (16u32, 8u32);
    let data: Vec<u8> = (0..w * h * 3).map(|i| (i * 7 % 251) as u8).collect();
    let plain = temp_file("twin-plain.tif", &encode::<colortype::RGB8>(w, h, &data));
    let lzw = temp_file("twin-lzw.tif", &encode_lzw::<colortype::RGB8>(w, h, &data));
    assert_ne!(
        std::fs::read(&*plain).unwrap(),
        std::fs::read(&*lzw).unwrap(),
        "the LZW file must really be compressed differently"
    );
    let a = decode(&plain);
    let b = decode(&lzw);
    assert_eq!(a.data, data);
    assert_eq!(b.data, a.data);
}

#[test]
fn dimensions_give_the_encoded_size() {
    let path = temp_file("dims.tif", &encode::<colortype::Gray8>(5, 3, &[0u8; 15]));
    assert_eq!(dimensions(&path).unwrap(), (5, 3));
}

/// A 2×2 8-bit palette TIFF (PhotometricInterpretation 3 with a ColorMap), built by hand.
fn palette_tiff() -> Vec<u8> {
    const ENTRIES: u16 = 10;
    let ifd_end = 8 + 2 + 12 * u32::from(ENTRIES) + 4;
    let colormap_at = ifd_end;
    let pixels_at = colormap_at + 3 * 256 * 2;
    let mut b = Vec::new();
    b.extend_from_slice(b"II");
    b.extend_from_slice(&42u16.to_le_bytes());
    b.extend_from_slice(&8u32.to_le_bytes());
    b.extend_from_slice(&ENTRIES.to_le_bytes());
    let mut entry = |tag: u16, kind: u16, count: u32, value: u32| {
        b.extend_from_slice(&tag.to_le_bytes());
        b.extend_from_slice(&kind.to_le_bytes());
        b.extend_from_slice(&count.to_le_bytes());
        b.extend_from_slice(&value.to_le_bytes());
    };
    const SHORT: u16 = 3;
    const LONG: u16 = 4;
    entry(256, SHORT, 1, 2); // ImageWidth
    entry(257, SHORT, 1, 2); // ImageLength
    entry(258, SHORT, 1, 8); // BitsPerSample
    entry(259, SHORT, 1, 1); // Compression: none
    entry(262, SHORT, 1, 3); // PhotometricInterpretation: palette
    entry(273, LONG, 1, pixels_at); // StripOffsets
    entry(277, SHORT, 1, 1); // SamplesPerPixel
    entry(278, SHORT, 1, 2); // RowsPerStrip
    entry(279, LONG, 1, 4); // StripByteCounts
    entry(320, SHORT, 3 * 256, colormap_at); // ColorMap
    b.extend_from_slice(&0u32.to_le_bytes()); // no next IFD
    assert_eq!(b.len() as u32, colormap_at);
    for channel in 0..3u32 {
        for i in 0..256u32 {
            let v = ((i * (channel + 1)) % 256) as u16 * 257;
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    assert_eq!(b.len() as u32, pixels_at);
    b.extend_from_slice(&[0, 1, 2, 3]);
    b
}

#[test]
fn a_palette_tiff_is_unsupported() {
    let path = temp_file("palette.tif", &palette_tiff());
    let err = decode_rgb8(&path, None).unwrap_err();
    assert!(
        matches!(err, TiffError::Unsupported(_)),
        "expected Unsupported, got {err:?}"
    );
}

#[test]
fn a_truncated_file_gives_an_error() {
    let (w, h) = (32u32, 32u32);
    let data: Vec<u8> = (0..w * h * 3).map(|i| (i % 256) as u8).collect();
    let full = encode::<colortype::RGB8>(w, h, &data);
    let path = temp_file("truncated.tif", &full[..full.len() / 2]);
    assert!(decode_rgb8(&path, None).is_err());
}

#[test]
fn a_limit_smaller_than_the_image_gives_too_large() {
    let (w, h) = (64u32, 64u32);
    let data = vec![100u8; (w * h * 3) as usize];
    let path = temp_file("limit.tif", &encode::<colortype::RGB8>(w, h, &data));

    let err = decode_rgb8(&path, Some(1024)).unwrap_err();
    assert_eq!(err, TiffError::TooLarge { limit: 1024 });

    assert_eq!(decode_rgb8(&path, None).unwrap().data, data);
    assert_eq!(decode_rgb8(&path, Some(1024 * 1024)).unwrap().data, data);
}

#[test]
fn too_large_names_the_limit_in_mb() {
    let err = TiffError::TooLarge {
        limit: 512 * 1024 * 1024,
    };
    assert_eq!(
        err.to_string(),
        "TIFF: the file needs more memory than the limit of 512 MB"
    );
}

#[test]
fn a_decode_waits_for_the_decode_lock() {
    let file = temp_file("lock.tif", &encode::<colortype::RGB8>(2, 2, &RGB_2X2));
    let path = file.to_path_buf();
    let guard = hold_decode_lock();
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _ = tx.send(decode_rgb8(&path, None));
    });
    assert!(matches!(
        rx.recv_timeout(Duration::from_millis(200)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    drop(guard);
    let img = rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
    assert_eq!(img.data, RGB_2X2.to_vec());
    worker.join().unwrap();
}

#[test]
fn dimensions_do_not_take_the_decode_lock() {
    let path = temp_file("lock-dims.tif", &encode::<colortype::RGB8>(2, 2, &RGB_2X2));
    let _guard = hold_decode_lock();
    assert_eq!(dimensions(&path).unwrap(), (2, 2));
}

#[test]
fn a_missing_file_gives_io() {
    let path = std::env::temp_dir().join("rawstride-tiff-does-not-exist.tif");
    let err = decode_rgb8(&path, None).unwrap_err();
    assert!(matches!(err, TiffError::Io(_)), "expected Io, got {err:?}");
    assert!(err.to_string().starts_with(&path.display().to_string()));
    assert!(matches!(dimensions(&path), Err(TiffError::Io(_))));
}

// --- decode_rgb8_for_display (ADR 0016 C3, T70) ---

/// (input, expected output), 8-bit RGB. Copied from `rawstride-colour`'s tests (T68); computed
/// independently of moxcms. Each channel must be within 1.
type Pair = ([u8; 3], [u8; 3]);

const SRGB_TO_ADOBE: [Pair; 8] = [
    ([255, 0, 0], [219, 0, 0]),
    ([0, 255, 0], [144, 255, 60]),
    ([0, 0, 255], [0, 0, 250]),
    ([255, 255, 255], [255, 255, 255]),
    ([0, 0, 0], [0, 0, 0]),
    ([128, 128, 128], [127, 127, 127]),
    ([200, 100, 50], [177, 100, 56]),
    ([30, 160, 220], [93, 159, 217]),
];

const PRO_PHOTO_TO_SRGB: [Pair; 7] = [
    ([255, 255, 255], [255, 255, 255]),
    ([0, 0, 0], [0, 0, 0]),
    ([128, 128, 128], [146, 146, 146]),
    ([150, 110, 90], [200, 118, 105]),
    ([100, 140, 120], [64, 165, 136]),
    ([180, 160, 140], [213, 171, 154]),
    ([120, 120, 160], [125, 139, 181]),
];

fn pro_photo_icc() -> Vec<u8> {
    ColorProfile::new_pro_photo_rgb().encode().unwrap()
}

fn gray_icc() -> Vec<u8> {
    ColorProfile::new_gray_with_gamma(2.2).encode().unwrap()
}

fn inputs(pairs: &[Pair]) -> Vec<u8> {
    pairs.iter().flat_map(|(input, _)| *input).collect()
}

fn inputs16(pairs: &[Pair]) -> Vec<u16> {
    inputs(pairs).iter().map(|&v| u16::from(v) * 257).collect()
}

/// Like `encode`, with the ICC profile written to tag 34675 (as type BYTE).
fn encode_icc<C: colortype::ColorType>(
    width: u32,
    height: u32,
    data: &[C::Inner],
    icc: &[u8],
) -> Vec<u8>
where
    [C::Inner]: TiffValue,
{
    let mut out = Cursor::new(Vec::new());
    {
        let mut encoder = TiffEncoder::new(&mut out).unwrap();
        let mut image = encoder.new_image::<C>(width, height).unwrap();
        image
            .encoder()
            .write_tag(Tag::Unknown(ICC_PROFILE_TAG), icc)
            .unwrap();
        image.write_data(data).unwrap();
    }
    out.into_inner()
}

/// An 8-bit RGB TIFF of `pixels.len() / 3` × 1 pixels with the ICC profile in tag 34675 as type
/// UNDEFINED (7), as Lightroom writes it, built by hand.
fn undefined_icc_tiff(pixels: &[u8], icc: &[u8]) -> Vec<u8> {
    const ENTRIES: u16 = 10;
    let width = (pixels.len() / 3) as u32;
    let ifd_end = 8 + 2 + 12 * u32::from(ENTRIES) + 4;
    let bits_at = ifd_end;
    let icc_at = bits_at + 6;
    let pixels_at = icc_at + icc.len() as u32 + (icc.len() as u32 % 2);
    let mut b = Vec::new();
    b.extend_from_slice(b"II");
    b.extend_from_slice(&42u16.to_le_bytes());
    b.extend_from_slice(&8u32.to_le_bytes());
    b.extend_from_slice(&ENTRIES.to_le_bytes());
    let mut entry = |tag: u16, kind: u16, count: u32, value: u32| {
        b.extend_from_slice(&tag.to_le_bytes());
        b.extend_from_slice(&kind.to_le_bytes());
        b.extend_from_slice(&count.to_le_bytes());
        b.extend_from_slice(&value.to_le_bytes());
    };
    const SHORT: u16 = 3;
    const LONG: u16 = 4;
    const UNDEFINED: u16 = 7;
    entry(256, LONG, 1, width); // ImageWidth
    entry(257, SHORT, 1, 1); // ImageLength
    entry(258, SHORT, 3, bits_at); // BitsPerSample 8, 8, 8
    entry(259, SHORT, 1, 1); // Compression: none
    entry(262, SHORT, 1, 2); // PhotometricInterpretation: RGB
    entry(273, LONG, 1, pixels_at); // StripOffsets
    entry(277, SHORT, 1, 3); // SamplesPerPixel
    entry(278, SHORT, 1, 1); // RowsPerStrip
    entry(279, LONG, 1, pixels.len() as u32); // StripByteCounts
    entry(ICC_PROFILE_TAG, UNDEFINED, icc.len() as u32, icc_at); // InterColorProfile
    b.extend_from_slice(&0u32.to_le_bytes()); // no next IFD
    assert_eq!(b.len() as u32, bits_at);
    for _ in 0..3 {
        b.extend_from_slice(&8u16.to_le_bytes());
    }
    assert_eq!(b.len() as u32, icc_at);
    b.extend_from_slice(icc);
    b.resize(pixels_at as usize, 0);
    b.extend_from_slice(pixels);
    b
}

fn display(path: &Path, destination: &Profile) -> (Rgb8, SourceColour) {
    decode_rgb8_for_display(path, None, destination, &TransformCache::default()).unwrap()
}

/// Each channel of each pixel within 1 of the expected output.
fn assert_pairs(data: &[u8], pairs: &[Pair], what: &str) {
    assert_eq!(data.len(), pairs.len() * 3, "{what}: length");
    for (pixel, (input, expected)) in data.chunks(3).zip(pairs) {
        for c in 0..3 {
            assert!(
                pixel[c].abs_diff(expected[c]) <= 1,
                "{what}: {input:?} gave {pixel:?}, expected {expected:?} within 1"
            );
        }
    }
}

#[test]
fn rgb8_with_a_pro_photo_profile_is_converted_to_srgb() {
    let pixels = inputs(&PRO_PHOTO_TO_SRGB);
    let width = PRO_PHOTO_TO_SRGB.len() as u32;
    let path = temp_file(
        "icc-rgb8-prophoto.tif",
        &encode_icc::<colortype::RGB8>(width, 1, &pixels, &pro_photo_icc()),
    );
    let (image, colour) = display(&path, &Profile::srgb());
    assert_eq!(colour, SourceColour::Embedded);
    assert_eq!((image.width, image.height), (width, 1));
    assert_pairs(&image.data, &PRO_PHOTO_TO_SRGB, "8-bit ProPhoto → sRGB");
}

#[test]
fn an_undefined_icc_tag_as_lightroom_writes_it_is_read() {
    let pixels = inputs(&PRO_PHOTO_TO_SRGB);
    let path = temp_file(
        "icc-undefined.tif",
        &undefined_icc_tiff(&pixels, &pro_photo_icc()),
    );
    // Without colour management the hand-built file decodes to its own pixels.
    assert_eq!(decode(&path).data, pixels);
    let (image, colour) = display(&path, &Profile::srgb());
    assert_eq!(colour, SourceColour::Embedded);
    assert_pairs(
        &image.data,
        &PRO_PHOTO_TO_SRGB,
        "UNDEFINED tag ProPhoto → sRGB",
    );
}

#[test]
fn rgb16_with_a_pro_photo_profile_is_converted_to_srgb() {
    let samples = inputs16(&PRO_PHOTO_TO_SRGB);
    let width = PRO_PHOTO_TO_SRGB.len() as u32;
    let path = temp_file(
        "icc-rgb16-prophoto.tif",
        &encode_icc::<colortype::RGB16>(width, 1, &samples, &pro_photo_icc()),
    );
    let (image, colour) = display(&path, &Profile::srgb());
    assert_eq!(colour, SourceColour::Embedded);
    assert_pairs(&image.data, &PRO_PHOTO_TO_SRGB, "16-bit ProPhoto → sRGB");
}

#[test]
fn rgba16_with_a_pro_photo_profile_is_converted_and_drops_the_alpha() {
    let samples: Vec<u16> = inputs16(&PRO_PHOTO_TO_SRGB)
        .chunks(3)
        .flat_map(|p| [p[0], p[1], p[2], 0x1234])
        .collect();
    let width = PRO_PHOTO_TO_SRGB.len() as u32;
    let path = temp_file(
        "icc-rgba16-prophoto.tif",
        &encode_icc::<colortype::RGBA16>(width, 1, &samples, &pro_photo_icc()),
    );
    let (image, colour) = display(&path, &Profile::srgb());
    assert_eq!(colour, SourceColour::Embedded);
    assert_pairs(
        &image.data,
        &PRO_PHOTO_TO_SRGB,
        "16-bit RGBA ProPhoto → sRGB",
    );
}

#[test]
fn rgb8_without_a_profile_is_treated_as_srgb() {
    let pixels = inputs(&SRGB_TO_ADOBE);
    let width = SRGB_TO_ADOBE.len() as u32;
    let path = temp_file(
        "noicc-rgb8-adobe.tif",
        &encode::<colortype::RGB8>(width, 1, &pixels),
    );
    let (image, colour) = display(&path, &Profile::adobe_rgb());
    assert_eq!(colour, SourceColour::AssumedSrgb);
    assert_pairs(&image.data, &SRGB_TO_ADOBE, "sRGB (assumed) → Adobe RGB");
}

#[test]
fn without_a_profile_srgb_to_srgb_equals_decode_rgb8() {
    let rgb8: Vec<u8> = (0..=255u8).flat_map(|v| [v, 255 - v, v / 2]).collect();
    let rgb16: Vec<u16> = (0..256 * 3).map(|i| (i * 85 + 7) as u16).collect();
    let gray: Vec<u8> = (0..=255u8).collect();
    let cmyk: Vec<u8> = (0..256 * 4).map(|i| (i * 37 % 256) as u8).collect();
    let files = [
        ("id-rgb8.tif", encode::<colortype::RGB8>(16, 16, &rgb8)),
        ("id-rgb16.tif", encode::<colortype::RGB16>(16, 16, &rgb16)),
        ("id-gray8.tif", encode::<colortype::Gray8>(16, 16, &gray)),
        ("id-cmyk8.tif", encode::<colortype::CMYK8>(16, 16, &cmyk)),
    ];
    for (name, bytes) in files {
        let path = temp_file(name, &bytes);
        let (image, colour) = display(&path, &Profile::srgb());
        assert_eq!(colour, SourceColour::AssumedSrgb, "{name}");
        let plain = decode(&path);
        assert_eq!((image.width, image.height), (plain.width, plain.height));
        assert_eq!(image.data, plain.data, "{name}: not byte for byte");
    }
}

#[test]
fn a_garbage_or_gray_profile_on_an_rgb_file_is_unusable() {
    let pixels = inputs(&PRO_PHOTO_TO_SRGB);
    let width = PRO_PHOTO_TO_SRGB.len() as u32;
    let garbage: Vec<u8> = (0..100u32).map(|i| (i * 131 % 251) as u8).collect();
    for (name, icc) in [("bad-garbage.tif", garbage), ("bad-gray.tif", gray_icc())] {
        let path = temp_file(
            name,
            &encode_icc::<colortype::RGB8>(width, 1, &pixels, &icc),
        );
        let (image, colour) = display(&path, &Profile::srgb());
        assert!(
            matches!(colour, SourceColour::Unusable(_)),
            "{name}: expected Unusable, got {colour:?}"
        );
        assert_eq!(image.data, decode(&path).data, "{name}");
    }
}

#[test]
fn a_gray_file_with_a_gray_profile_is_treated_as_srgb() {
    let gray: Vec<u8> = (0..=255u8).collect();
    let path = temp_file(
        "gray-with-icc.tif",
        &encode_icc::<colortype::Gray8>(16, 16, &gray, &gray_icc()),
    );
    let (image, colour) = display(&path, &Profile::srgb());
    assert_eq!(colour, SourceColour::AssumedSrgb);
    assert_eq!(image.data, decode(&path).data);
}

#[test]
fn display_decode_errors_are_those_of_decode_rgb8() {
    let cache = TransformCache::default();
    let srgb = Profile::srgb();

    let (w, h) = (64u32, 64u32);
    let data = vec![100u8; (w * h * 3) as usize];
    let path = temp_file(
        "display-limit.tif",
        &encode_icc::<colortype::RGB8>(w, h, &data, &pro_photo_icc()),
    );
    let err = decode_rgb8_for_display(&path, Some(1024), &srgb, &cache).unwrap_err();
    assert_eq!(err, TiffError::TooLarge { limit: 1024 });
    assert_eq!(err, decode_rgb8(&path, Some(1024)).unwrap_err());

    let (w, h) = (32u32, 32u32);
    let data: Vec<u8> = (0..w * h * 3).map(|i| (i % 256) as u8).collect();
    let full = encode_icc::<colortype::RGB8>(w, h, &data, &pro_photo_icc());
    let path = temp_file("display-truncated.tif", &full[..full.len() / 2]);
    let err = decode_rgb8_for_display(&path, None, &srgb, &cache).unwrap_err();
    assert_eq!(err, decode_rgb8(&path, None).unwrap_err());

    let path = std::env::temp_dir().join("rawstride-tiff-display-does-not-exist.tif");
    let err = decode_rgb8_for_display(&path, None, &srgb, &cache).unwrap_err();
    assert!(matches!(err, TiffError::Io(_)), "expected Io, got {err:?}");
    assert_eq!(err, decode_rgb8(&path, None).unwrap_err());
}

#[test]
fn sixteen_bit_converted_before_the_reduction_keeps_more_steps() {
    // 4 096 dark grey values (0 to 4 095) as a 64 × 64 16-bit ProPhoto image, and the same ramp
    // reduced to 8 bit first (`v >> 8`, as `u16_to_u8`).
    let ramp: Vec<u16> = (0..4096u16).flat_map(|v| [v, v, v]).collect();
    let reduced = u16_to_u8(&ramp);
    let icc = pro_photo_icc();
    let wide = temp_file(
        "ramp16.tif",
        &encode_icc::<colortype::RGB16>(64, 64, &ramp, &icc),
    );
    let narrow = temp_file(
        "ramp8.tif",
        &encode_icc::<colortype::RGB8>(64, 64, &reduced, &icc),
    );
    let distinct = |data: &[u8]| data.iter().collect::<std::collections::BTreeSet<_>>().len();
    let (from_16, colour_16) = display(&wide, &Profile::srgb());
    let (from_8, colour_8) = display(&narrow, &Profile::srgb());
    assert_eq!(colour_16, SourceColour::Embedded);
    assert_eq!(colour_8, SourceColour::Embedded);
    let (n16, n8) = (distinct(&from_16.data), distinct(&from_8.data));
    println!("distinct 8-bit values: converted at 16 bit {n16}, reduced first {n8}");
    assert!(
        n16 >= n8,
        "the 16-bit path gave {n16} distinct values, the 8-bit path {n8}"
    );
}

// --- The memory limit counts the whole decode, and JPEG data is checked (T702) ---

const SHORT: u16 = 3;
const LONG: u16 = 4;

/// A TIFF built by hand: the strips or tiles, then the tags (number, type, values). The offsets
/// and byte counts of the strips or tiles are added, under the two given tag numbers.
fn built_tiff(tags: &[(u16, u16, Vec<u32>)], chunks: &[Vec<u8>], chunk_tags: [u16; 2]) -> Vec<u8> {
    let mut b = b"II\x2A\0\0\0\0\0".to_vec();
    let mut offsets = Vec::new();
    for chunk in chunks {
        offsets.push(b.len() as u32);
        b.extend_from_slice(chunk);
    }
    let counts = chunks.iter().map(|chunk| chunk.len() as u32).collect();
    let [offset_tag, count_tag] = chunk_tags;
    let mut tags = tags.to_vec();
    tags.push((offset_tag, LONG, offsets));
    tags.push((count_tag, LONG, counts));
    let mut ifd = (tags.len() as u16).to_le_bytes().to_vec();
    for (tag, kind, values) in tags {
        let mut bytes: Vec<u8> = values
            .iter()
            .flat_map(|&value| match kind {
                SHORT => (value as u16).to_le_bytes().to_vec(),
                LONG => value.to_le_bytes().to_vec(),
                _ => vec![value as u8],
            })
            .collect();
        if bytes.len() > 4 {
            let at = b.len() as u32;
            b.append(&mut bytes);
            bytes = at.to_le_bytes().to_vec();
        }
        bytes.resize(4, 0);
        ifd.extend_from_slice(&tag.to_le_bytes());
        ifd.extend_from_slice(&kind.to_le_bytes());
        ifd.extend_from_slice(&(values.len() as u32).to_le_bytes());
        ifd.extend_from_slice(&bytes);
    }
    ifd.extend_from_slice(&[0; 4]); // no next IFD
    let ifd_at = b.len() as u32;
    b[4..8].copy_from_slice(&ifd_at.to_le_bytes());
    b.extend_from_slice(&ifd);
    b
}

const STRIPS: [u16; 2] = [273, 279];
const TILES: [u16; 2] = [324, 325];

/// A TIFF of a few hundred bytes that says it is one uncompressed 8-bit strip of this size.
fn made_up_tiff(width: u32, height: u32, photometric: u32, channels: u32) -> Vec<u8> {
    let tags = [
        (256, LONG, vec![width]),
        (257, LONG, vec![height]),
        (258, SHORT, vec![8; channels as usize]),
        (259, SHORT, vec![1]), // Compression: none
        (262, SHORT, vec![photometric]),
        (277, SHORT, vec![channels]),
        (278, LONG, vec![height]), // RowsPerStrip
    ];
    built_tiff(&tags, &[vec![7; 100]], STRIPS)
}

/// The errors of both decodes, which must be the same.
fn refused(path: &Path, limit: Option<usize>, what: &str) -> TiffError {
    let plain = decode_rgb8(path, limit).expect_err(what);
    let cache = TransformCache::default();
    let display = decode_rgb8_for_display(path, limit, &Profile::srgb(), &cache).expect_err(what);
    assert_eq!(plain, display, "{what}");
    plain
}

#[test]
fn exactly_the_memory_that_is_needed_is_allowed() {
    // 4 × 3 pixels. The bytes needed at the worst moment, by `decode_rgb8` and for the display.
    let (w, h) = (4, 3);
    let u8s: Vec<u8> = (0..48).map(|i| i * 5).collect();
    let u16s: Vec<u16> = (0..48).map(|i| i * 1300).collect();
    let f32s: Vec<f32> = (0..48u8).map(|i| f32::from(i) / 48.0).collect();
    let files = [
        // 12 and the RGB of 36
        (
            "gray8",
            encode::<colortype::Gray8>(w, h, &u8s[..12]),
            48,
            48,
        ),
        // no second buffer
        ("rgb8", encode::<colortype::RGB8>(w, h, &u8s[..36]), 36, 36),
        ("rgba8", encode::<colortype::RGBA8>(w, h, &u8s), 48, 48),
        ("cmyk8", encode::<colortype::CMYK8>(w, h, &u8s), 48, 48),
        // 24 and 12, then 12 and 36
        (
            "gray16",
            encode::<colortype::Gray16>(w, h, &u16s[..12]),
            48,
            48,
        ),
        // 72 and 36
        (
            "rgb16",
            encode::<colortype::RGB16>(w, h, &u16s[..36]),
            108,
            108,
        ),
        // 96 and 48; for the display 96 and 16-bit RGB of 72
        ("rgba16", encode::<colortype::RGBA16>(w, h, &u16s), 144, 168),
        ("cmyk16", encode::<colortype::CMYK16>(w, h, &u16s), 144, 144),
        // 48 and 12
        (
            "gray32f",
            encode::<colortype::Gray32Float>(w, h, &f32s[..12]),
            60,
            60,
        ),
        // 144 and 36
        (
            "rgb32f",
            encode::<colortype::RGB32Float>(w, h, &f32s[..36]),
            180,
            180,
        ),
    ];
    let cache = TransformCache::default();
    let srgb = Profile::srgb();
    for (name, bytes, plain, for_display) in files {
        let path = temp_file("need.tif", &bytes);
        let expected = decode(&path).data;
        assert_eq!(expected.len(), 36, "{name}");

        let image = decode_rgb8(&path, Some(plain)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(image.data, expected, "{name}");
        assert_eq!(image.data.capacity(), 36, "{name}: memory that is not used");
        let limit = plain - 1;
        let error = decode_rgb8(&path, Some(limit)).expect_err(name);
        assert_eq!(error, TiffError::TooLarge { limit }, "{name}");

        let (image, _) = decode_rgb8_for_display(&path, Some(for_display), &srgb, &cache)
            .unwrap_or_else(|e| panic!("{name} for the display: {e}"));
        assert_eq!(image.data, expected, "{name} for the display");
        assert_eq!(image.data.capacity(), 36, "{name}: memory that is not used");
        let limit = for_display - 1;
        let error = decode_rgb8_for_display(&path, Some(limit), &srgb, &cache).expect_err(name);
        assert_eq!(
            error,
            TiffError::TooLarge { limit },
            "{name} for the display"
        );
    }
}

#[test]
fn a_small_file_that_says_it_is_huge_is_too_large() {
    let limit = 4 << 30;
    let path = temp_file("huge.tif", &made_up_tiff(65_000, 65_000, 1, 1));
    let error = refused(&path, Some(limit), "65,000 × 65,000 gray");
    assert_eq!(error, TiffError::TooLarge { limit });

    for (photometric, channels) in [(1, 1), (2, 3), (2, 4), (5, 4)] {
        let bytes = made_up_tiff(u32::MAX, u32::MAX, photometric, channels);
        let path = temp_file("max.tif", &bytes);
        for limit in [1, limit, usize::MAX] {
            let error = refused(&path, Some(limit), "the largest size");
            assert_eq!(error, TiffError::TooLarge { limit }, "{channels} channels");
        }
    }
}

#[test]
fn an_unsupported_file_over_the_limit_is_unsupported() {
    let sample_format = "TIFF sample format is not supported yet";
    let files = [
        ("palette", palette_tiff(), "TIFF: "),
        (
            "u32",
            encode::<colortype::Gray32>(2, 1, &[1, 2]),
            sample_format,
        ),
        (
            "rgb u32",
            encode::<colortype::RGB32>(1, 1, &[1, 2, 3]),
            sample_format,
        ),
        (
            "i8",
            encode::<colortype::GrayI8>(2, 1, &[1, 2]),
            sample_format,
        ),
        (
            "i32",
            encode::<colortype::GrayI32>(2, 1, &[1, 2]),
            sample_format,
        ),
        (
            "f64",
            encode::<colortype::Gray64Float>(2, 1, &[0.5, 1.0]),
            sample_format,
        ),
    ];
    for (name, bytes, text) in files {
        let path = temp_file("unsupported.tif", &bytes);
        for limit in [None, Some(1 << 20), Some(1)] {
            let error = refused(&path, limit, name);
            assert!(
                matches!(&error, TiffError::Unsupported(m) if m.starts_with(text)),
                "{name} with {limit:?}: {error:?}"
            );
        }
    }
}

/// The samples of one row as the floating-point predictor stores them: the first bytes of all
/// samples, then the second and so on, each byte less the one of the pixel before.
fn float_predicted(row: &[f32], channels: usize) -> Vec<u8> {
    let bytes: Vec<u8> = (0..4)
        .flat_map(|i| row.iter().map(move |sample| sample.to_be_bytes()[i]))
        .collect();
    let before = [&vec![0; channels], &*bytes].concat();
    bytes
        .iter()
        .zip(before)
        .map(|(b, a)| b.wrapping_sub(a))
        .collect()
}

/// An uncompressed 32-bit float RGB TIFF with the floating-point predictor, in one strip, or in
/// one tile of this size.
fn float_tiff(width: u32, height: u32, tile: Option<[u32; 2]>, data: Vec<u8>) -> Vec<u8> {
    let mut tags = vec![
        (256, LONG, vec![width]),
        (257, LONG, vec![height]),
        (258, SHORT, vec![32; 3]),
        (259, SHORT, vec![1]), // Compression: none
        (262, SHORT, vec![2]),
        (277, SHORT, vec![3]),
        (317, SHORT, vec![3]), // Predictor: floating point
        (339, SHORT, vec![3; 3]),
    ];
    if let Some([width, length]) = tile {
        tags.push((322, LONG, vec![width]));
        tags.push((323, LONG, vec![length]));
    }
    let chunk_tags = if tile.is_some() { TILES } else { STRIPS };
    built_tiff(&tags, &[data], chunk_tags)
}

#[test]
fn the_row_of_the_float_predictor_is_counted() {
    // 8 × 2 RGB pixels: 192 bytes in the TIFF's buffer, and one row as wide as the tile (12
    // pixels) or the strip (8).
    let pixels: Vec<u8> = (0..48).map(|i| i * 5).collect();
    let files = [
        ("tile", Some([12, 2]), 192 + 144),
        ("strip", None, 192 + 96),
    ];
    let cache = TransformCache::default();
    let srgb = Profile::srgb();
    for (what, tile, need) in files {
        let mut data = Vec::new();
        for row in pixels.chunks(24) {
            let mut row: Vec<f32> = row.iter().map(|&v| f32::from(v) / 255.0).collect();
            row.resize(if tile.is_some() { 36 } else { 24 }, 0.75);
            data.extend(float_predicted(&row, 3));
        }
        let path = temp_file("float.tif", &float_tiff(8, 2, tile, data));
        for limit in [None, Some(need)] {
            let image = decode_rgb8(&path, limit).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(image.data, pixels, "{what}");
            let (image, _) = decode_rgb8_for_display(&path, limit, &srgb, &cache)
                .unwrap_or_else(|e| panic!("{what} for the display: {e}"));
            assert_eq!(image.data, pixels, "{what} for the display");
        }
        let limit = need - 1;
        let error = refused(&path, Some(limit), what);
        assert_eq!(error, TiffError::TooLarge { limit }, "{what}");
    }
}

#[test]
fn a_very_wide_tile_with_the_float_predictor_is_too_large() {
    let limit = 4 << 30;
    let bytes = float_tiff(8, 8, Some([4_000_000_000, 16]), vec![0; 4096]);
    let path = temp_file("wide-tile.tif", &bytes);
    let error = refused(&path, Some(limit), "a tile 4,000,000,000 wide");
    assert_eq!(error, TiffError::TooLarge { limit });
}

/// One JPEG segment, with its length.
fn segment(marker: u8, content: &[u8]) -> Vec<u8> {
    let mut b = vec![0xFF, marker];
    b.extend_from_slice(&(content.len() as u16 + 2).to_be_bytes());
    b.extend_from_slice(content);
    b
}

const SOI: [u8; 2] = [0xFF, 0xD8];
const EOI: [u8; 2] = [0xFF, 0xD9];
const BASELINE: u8 = 0xC0;
const PROGRESSIVE: u8 = 0xC2;

/// A quantization table, and Huffman tables in which the bit 0 is a difference of 0 (DC) and the
/// end of a block (AC).
fn jpeg_tables() -> Vec<u8> {
    let mut b = segment(0xDB, &[vec![0], vec![1; 64]].concat());
    for class in [0x00, 0x10] {
        let mut table = vec![class, 1];
        table.resize(1 + 16 + 1, 0);
        b.extend(segment(0xC4, &table));
    }
    b
}

/// A frame header.
fn sof(kind: u8, width: u16, height: u16, components: u8) -> Vec<u8> {
    let mut b = vec![8];
    b.extend_from_slice(&height.to_be_bytes());
    b.extend_from_slice(&width.to_be_bytes());
    b.push(components);
    b.extend((1..=components).flat_map(|id| [id, 0x11, 0]));
    segment(kind, &b)
}

/// The scan of a JPEG whose samples are all 128. For a progressive one it has the DC values only,
/// which the decoder accepts.
fn scan(kind: u8, width: u16, height: u16, components: u8) -> Vec<u8> {
    let mut b = vec![components];
    b.extend((1..=components).flat_map(|id| [id, 0]));
    b.extend(if kind == PROGRESSIVE {
        [0, 0, 0]
    } else {
        [0, 63, 0]
    });
    let mut b = segment(0xDA, &b);
    let blocks = usize::from(width.div_ceil(8) * height.div_ceil(8)) * usize::from(components);
    let bits = if kind == PROGRESSIVE {
        blocks
    } else {
        2 * blocks
    };
    b.resize(b.len() + bits / 8, 0);
    b.push(0xFF >> (bits % 8));
    // A byte 0xFF in the data would need a 0 after it.
    b.extend_from_slice(if bits % 8 == 0 { &[0] } else { &[] });
    b
}

/// A whole JPEG, without its tables if they are shared.
fn jpeg(kind: u8, width: u16, height: u16, components: u8, shared: bool) -> Vec<u8> {
    let tables = if shared { Vec::new() } else { jpeg_tables() };
    let frame = sof(kind, width, height, components);
    let scan = scan(kind, width, height, components);
    [&SOI, &*tables, &*frame, &*scan, &EOI].concat()
}

fn shared_tables() -> Vec<u8> {
    [&SOI, &*jpeg_tables(), &EOI].concat()
}

/// The tags of a TIFF with JPEG compression.
fn jpeg_tags(
    width: u32,
    height: u32,
    channels: u32,
    tables: Option<&[u8]>,
) -> Vec<(u16, u16, Vec<u32>)> {
    let mut tags = vec![
        (256, LONG, vec![width]),
        (257, LONG, vec![height]),
        (258, SHORT, vec![8; channels as usize]),
        (259, SHORT, vec![7]), // Compression: JPEG
        (262, SHORT, vec![if channels == 1 { 1 } else { 2 }]),
        (277, SHORT, vec![channels]),
    ];
    if let Some(tables) = tables {
        tags.push((347, 7, tables.iter().map(|&b| u32::from(b)).collect()));
    }
    tags
}

/// A TIFF with a JPEG in each strip of `rows` rows.
fn jpeg_strips(
    [width, height, rows, channels]: [u32; 4],
    tables: Option<&[u8]>,
    strips: &[Vec<u8>],
) -> TempFile {
    let mut tags = jpeg_tags(width, height, channels, tables);
    tags.push((278, LONG, vec![rows]));
    temp_file("jpeg.tif", &built_tiff(&tags, strips, STRIPS))
}

#[test]
fn right_jpeg_strips_and_tiles_open() {
    let shared = shared_tables();
    for kind in [BASELINE, PROGRESSIVE] {
        for (channels, tables) in [
            (1, None),
            (1, Some(&*shared)),
            (3, None),
            (3, Some(&*shared)),
        ] {
            let what = format!(
                "{kind:#X}, {channels} channels, shared {}",
                tables.is_some()
            );
            let part = |width, height| jpeg(kind, width, height, channels, tables.is_some());
            let size = |rows| [10, 12, rows, u32::from(channels)];
            let mut tags = jpeg_tags(20, 12, u32::from(channels), tables);
            tags.push((322, SHORT, vec![16]));
            tags.push((323, SHORT, vec![16]));
            let tiles = built_tiff(&tags, &[part(16, 16), part(16, 16)], TILES);
            let files = [
                // the last strip as low as it is, and filled up
                (
                    jpeg_strips(size(8), tables, &[part(10, 8), part(10, 4)]),
                    10,
                ),
                (
                    jpeg_strips(size(8), tables, &[part(10, 8), part(10, 8)]),
                    10,
                ),
                (jpeg_strips(size(16), tables, &[part(10, 16)]), 10),
                (jpeg_strips(size(u32::MAX), tables, &[part(10, 12)]), 10),
                (temp_file("tiles.tif", &tiles), 20),
            ];
            for (path, width) in files {
                for limit in [None, Some(1 << 20)] {
                    let image = decode_rgb8(&path, limit).unwrap_or_else(|e| panic!("{what}: {e}"));
                    assert_eq!((image.width, image.height), (width, 12), "{what}");
                    assert_eq!(image.data, vec![128; width as usize * 12 * 3], "{what}");
                }
                assert_eq!(display(&path, &Profile::srgb()).0.data, decode(&path).data);
            }
        }
    }
}

/// Refused by both decodes, with a limit and without, as a JPEG that does not fit.
fn assert_does_not_fit(path: &Path, text: &str, what: &str) {
    for limit in [None, Some(1 << 20)] {
        let error = refused(path, limit, what);
        assert!(
            matches!(&error, TiffError::Decode(m) if m.contains(text)),
            "{what} with {limit:?}: {error:?}"
        );
    }
}

#[test]
fn a_jpeg_that_says_a_larger_size_than_its_strip_is_refused() {
    let shared = shared_tables();
    let image = [8, 16, 8, 1];
    for kind in [BASELINE, PROGRESSIVE] {
        let right = jpeg(kind, 8, 8, 1, true);
        for (width, height) in [(8, 9), (9, 8), (24, 40)] {
            let what = format!("{kind:#X}, {width} × {height}");
            let says = format!("says {width} × {height} pixels, but the strip has 8 × 8");
            let large = jpeg(kind, width, height, 1, true);
            for strips in [
                [large.clone(), right.clone()],
                [right.clone(), large.clone()],
            ] {
                let path = jpeg_strips(image, Some(&shared), &strips);
                assert_does_not_fit(&path, &says, &what);
            }
            let whole = jpeg(kind, width, height, 1, false);
            let path = jpeg_strips(image, None, &[jpeg(kind, 8, 8, 1, false), whole]);
            assert_does_not_fit(&path, &says, &what);

            // The frame header in the shared tables is the one the decoder uses, also when the
            // strip has a right one of its own.
            let frame = sof(kind, width, height, 1);
            let tables = [&SOI, &*jpeg_tables(), &*frame, &EOI].concat();
            let bare = [&SOI, &*scan(kind, width, height, 1), &EOI].concat();
            for strip in [bare, right.clone()] {
                let path = jpeg_strips(image, Some(&tables), &[strip.clone(), strip]);
                assert_does_not_fit(&path, &says, &format!("{what} in the shared tables"));
            }
        }
    }

    let mut tags = jpeg_tags(8, 8, 1, None);
    tags.push((322, SHORT, vec![16]));
    tags.push((323, SHORT, vec![16]));
    let tile = jpeg(BASELINE, 24, 16, 1, false);
    let path = temp_file("tile.tif", &built_tiff(&tags, &[tile], TILES));
    let says = "says 24 × 16 pixels, but the tile has 16 × 16";
    assert_does_not_fit(&path, says, "a tile");
}

#[test]
fn a_jpeg_with_other_components_than_the_tiff_is_refused() {
    for (channels, components) in [(1, 3), (3, 1)] {
        let strip = jpeg(BASELINE, 8, 8, components, false);
        let path = jpeg_strips([8, 8, 8, channels], None, &[strip]);
        let says = format!("says {components} components, but the strip has {channels}");
        assert_does_not_fit(&path, &says, "components");
    }
}

#[test]
fn the_jpeg_header_is_found_as_the_decoder_finds_it() {
    // Before the frame header: other bytes, fill bytes, 0xFF 0x00, and a comment and
    // application data that hold a right frame header.
    let right = sof(BASELINE, 8, 8, 1);
    let before = [
        vec![1, 2, 3, 0xFF, 0x00, 4, 0xFF, 0xFF, 0xFF],
        segment(0xFE, &right)[1..].to_vec(),
        segment(0xE1, &right),
        segment(0xDD, &[0, 0]),
    ]
    .concat();
    let strip = |height, more: &[u8]| {
        let frame = sof(BASELINE, 8, height, 1);
        let scan = scan(BASELINE, 8, height, 1);
        [&SOI, &*jpeg_tables(), &*before, &*frame, more, &*scan, &EOI].concat()
    };
    let path = jpeg_strips([8, 8, 8, 1], None, &[strip(8, &[])]);
    assert_eq!(decode(&path).data, vec![128; 8 * 8 * 3]);
    // A second frame header does not count.
    for more in [&[][..], &right] {
        let path = jpeg_strips([8, 8, 8, 1], None, &[strip(16, more)]);
        assert_does_not_fit(&path, "says 8 × 16 pixels", "a larger JPEG");
    }

    // The tables end within a comment, which goes on in the strip.
    let comment = segment(0xFE, &[9; 20]);
    let tables = [&SOI, &*jpeg_tables(), &comment[..14], &EOI].concat();
    let rest = |height| {
        let frame = sof(BASELINE, 8, height, 1);
        [
            &SOI,
            &comment[14..],
            &*frame,
            &*scan(BASELINE, 8, height, 1),
            &EOI,
        ]
        .concat()
    };
    let path = jpeg_strips([8, 8, 8, 1], Some(&tables), &[rest(8)]);
    assert_eq!(decode(&path).data, vec![128; 8 * 8 * 3]);
    let path = jpeg_strips([8, 8, 8, 1], Some(&tables), &[rest(16)]);
    assert_does_not_fit(&path, "says 8 × 16 pixels", "after a split comment");
}

#[test]
fn a_jpeg_header_the_decoder_refuses_is_left_to_it() {
    let sixteen = |kind| sof(kind, 8, 16, 1);
    let mut wrong_length = sixteen(BASELINE);
    wrong_length[3] += 1;
    let headers = [
        ("no header", Vec::new()),
        ("a height of 0", sof(BASELINE, 8, 0, 1)),
        ("a width of 0", sof(BASELINE, 0, 8, 1)),
        ("arithmetic", sixteen(0xC9)),
        ("hierarchical", sixteen(0xC5)),
        ("a wrong length", wrong_length),
        (
            "a restart marker",
            [&[0xFF, 0xD0], &*sixteen(BASELINE)].concat(),
        ),
        ("a second start", [&SOI, &*sixteen(BASELINE)].concat()),
        ("an end", [&EOI, &*sixteen(BASELINE)].concat()),
    ];
    for (what, header) in headers {
        let scan = scan(BASELINE, 8, 8, 1);
        let strip = [&SOI, &*jpeg_tables(), &*header, &*scan, &EOI].concat();
        let path = jpeg_strips([8, 8, 8, 1], None, &[strip]);
        let error = refused(&path, None, what);
        assert!(
            matches!(&error, TiffError::Decode(m) if !m.contains("the JPEG data of a strip")),
            "{what}: {error:?}"
        );
    }
}

#[test]
fn strips_that_share_long_headers_are_not_read_for_ever() {
    // 20,000 strips of 1 row that share two JPEGs, each with 40,000 other bytes before its
    // frame header.
    let one = [&SOI, &*vec![0; 40_000], &*sof(BASELINE, 1, 1, 1)].concat();
    let count = one.len() as u32;
    let mut tags = jpeg_tags(1, 20_000, 1, None);
    tags.push((278, LONG, vec![1]));
    tags.push((273, LONG, [8, 8 + count].repeat(10_000)));
    tags.push((279, LONG, vec![count; 20_000]));
    // The builder's own two lists get numbers that mean nothing.
    let path = temp_file(
        "shared.tif",
        &built_tiff(&tags, &[one.repeat(2)], [65_000, 65_001]),
    );
    assert_does_not_fit(
        &path,
        "the JPEG headers of the strips are too long to check",
        "shared",
    );
}

#[test]
fn a_jpeg_that_needs_more_than_the_limit_is_too_large() {
    let tables = shared_tables();
    // One strip of 16 × 16 pixels.
    let files = [
        // The TIFF's buffer, and the coefficients (2 bytes), the samples and the image of the JPEG.
        ("gray, progressive", PROGRESSIVE, 1, 256 + 4 * 256),
        // The TIFF's buffer, and the samples and the image of the JPEG.
        ("RGB", BASELINE, 3, 768 + 2 * 768),
        ("RGB, progressive", PROGRESSIVE, 3, 768 + 4 * 768),
    ];
    for (what, kind, channels, need) in files {
        let strip = jpeg(kind, 16, 16, channels, true);
        let path = jpeg_strips([16, 16, 16, u32::from(channels)], Some(&tables), &[strip]);
        let image = decode_rgb8(&path, Some(need)).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(image.data, vec![128; 16 * 16 * 3], "{what}");
        let limit = need - 1;
        let error = refused(&path, Some(limit), what);
        assert_eq!(error, TiffError::TooLarge { limit }, "{what}");
    }
}

/// Every TIFF (`.tif` or `.tiff`, any case) in `PW_TESTDATA`; at least one must exist.
fn real_tiff_files() -> Vec<PathBuf> {
    let directory = std::env::var_os("PW_TESTDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| panic!("PW_TESTDATA is not set"));
    let mut files: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path.extension().is_some_and(|e| {
                    e.eq_ignore_ascii_case("tif") || e.eq_ignore_ascii_case("tiff")
                })
        })
        .collect();
    files.sort();
    assert!(
        !files.is_empty(),
        "no .tif file in PW_TESTDATA: {}",
        directory.display()
    );
    files
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn real_tiffs_decode_with_their_embedded_profile() {
    let cache = TransformCache::default();
    for path in real_tiff_files() {
        let (image, colour) = decode_rgb8_for_display(&path, None, &Profile::srgb(), &cache)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        println!(
            "{}: {}×{}, {colour:?}",
            path.display(),
            image.width,
            image.height
        );
        assert_eq!(colour, SourceColour::Embedded, "{}", path.display());
    }
}
