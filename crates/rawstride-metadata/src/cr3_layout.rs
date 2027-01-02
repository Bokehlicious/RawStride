//! Whether a CR3 can be read without its image data.
//!
//! A CR3 is an ISO base media file (ISO/IEC 14496-12): boxes after each other, each with its size
//! and type first. The image data is the `mdat` box, nearly the whole file. ExifTool goes through
//! up to 20 MB of it, but not with its option [`WITHOUT_IMAGE_DATA`]. The option is sent only when
//! nothing can be lost by it: when the image data is the last thing in the file.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// The option with which ExifTool does not go through the image data. It counts for the whole
/// command it is in, wherever it stands, and for that command only.
pub(crate) const WITHOUT_IMAGE_DATA: &str = "-fast";

/// The most boxes gone through at the top level; a file with more is read as any other.
const MAX_BOXES: usize = 64;

/// Whether `path` is a CR3 whose image data is the last box, with a stated size that ends exactly
/// at the end of the file. Only the headers of the top-level boxes are read. Everything that is
/// not certain is `false`: another kind of file, a file that cannot be read, a box that does not
/// fit in the file, one that has no stated size.
pub(crate) fn ends_with_image_data(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("cr3"))
        && File::open(path)
            .and_then(|mut file| {
                let len = file.metadata()?.len();
                last_box_is_image_data(&mut file, len)
            })
            .unwrap_or(false)
}

fn last_box_is_image_data(file: &mut (impl Read + Seek), len: u64) -> io::Result<bool> {
    let mut start = 0;
    for index in 0..MAX_BOXES {
        file.seek(SeekFrom::Start(start))?;
        let short = u64::from(u32::from_be_bytes(read_array(file)?));
        let kind: [u8; 4] = read_array(file)?;
        // Size 1: the size is in the 64 bits after the type. Size 0 (to the end of the file) is
        // smaller than its own header and is refused with the other sizes that are too small.
        let (size, header) = match short {
            1 => (u64::from_be_bytes(read_array(file)?), 16),
            size => (size, 8),
        };
        let Some(end) = start.checked_add(size).filter(|end| *end <= len) else {
            return Ok(false);
        };
        if size < header {
            return Ok(false);
        }
        if index == 0 {
            // The major brand is the first four bytes of `ftyp`'s content.
            if &kind != b"ftyp" || size < header + 4 || &read_array(file)? != b"crx " {
                return Ok(false);
            }
        } else if &kind == b"mdat" {
            // The first one must be the last box, so it is also the only one.
            return Ok(end == len);
        }
        start = end;
    }
    Ok(false)
}

fn read_array<const N: usize>(file: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, Cursor, Write};
    use std::path::PathBuf;

    use super::*;
    use crate::ExifTool;
    use crate::iim::Fallback;

    const ENTRY: &str = "cr3_layout::tests::recording_exiftool_entry";
    const LOG_PREFIX: &str = "recording-exiftool-log=";
    const EXIT_PREFIX: &str = "recording-exiftool-exit=";
    /// The line after each command in the recording.
    const END: &str = "<end>";

    fn sized(size: u32, kind: &[u8; 4], content: &[u8]) -> Vec<u8> {
        [&size.to_be_bytes(), kind.as_slice(), content].concat()
    }

    fn boxed(kind: &[u8; 4], content: &[u8]) -> Vec<u8> {
        sized(content.len() as u32 + 8, kind, content)
    }

    fn sized_64(size: u64, kind: &[u8; 4], content: &[u8]) -> Vec<u8> {
        [
            &1u32.to_be_bytes(),
            kind.as_slice(),
            &size.to_be_bytes(),
            content,
        ]
        .concat()
    }

    fn boxed_64(kind: &[u8; 4], content: &[u8]) -> Vec<u8> {
        sized_64(content.len() as u64 + 16, kind, content)
    }

    fn ftyp() -> Vec<u8> {
        boxed(b"ftyp", b"crx \0\0\0\x01crx isom")
    }

    /// `ftyp`, `moov` and a `uuid`, as before the image data of a CR3.
    fn head() -> Vec<u8> {
        [
            ftyp(),
            boxed(b"moov", &[0; 40]),
            boxed(b"uuid", b"0123456789abcdef"),
        ]
        .concat()
    }

    /// A CR3 that ends with its image data.
    fn fast() -> Vec<u8> {
        [head(), boxed_64(b"mdat", &[7; 100])].concat()
    }

    /// A CR3 with something after its image data.
    fn slow() -> Vec<u8> {
        [fast(), boxed(b"free", &[0; 8])].concat()
    }

    fn ends(bytes: &[u8]) -> bool {
        last_box_is_image_data(&mut Cursor::new(bytes), bytes.len() as u64).unwrap_or(false)
    }

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "rawstride-cr3-layout-{name}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn file(&self, name: &str, content: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, content).unwrap();
            path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn image_data_at_the_end_is_found_with_both_forms_of_size() {
        let data = [7; 100];
        assert!(ends(&fast()));
        assert!(ends(&[head(), boxed(b"mdat", &data)].concat()));
        assert!(ends(&[head(), boxed(b"mdat", b"")].concat()));
        assert!(ends(&[head(), boxed_64(b"mdat", b"")].concat()));
        // The other boxes may state their size in 64 bits too.
        let long = [
            boxed_64(b"ftyp", b"crx \0\0\0\x01"),
            boxed_64(b"moov", &data),
            boxed(b"mdat", &data),
        ];
        assert!(ends(&long.concat()));
        // Bytes inside the image data that look like a box are not one.
        assert!(ends(&[ftyp(), boxed(b"mdat", &slow())].concat()));
    }

    #[test]
    fn anything_after_the_image_data_is_refused() {
        for after in [
            boxed(b"uuid", b"0123456789abcdef"),
            boxed(b"free", b""),
            boxed(b"mdat", &[7; 100]),
            boxed_64(b"mdat", &[7; 100]),
            sized(0, b"mdat", &[7; 100]),
            vec![0],
            b"trailer".to_vec(),
        ] {
            assert!(!ends(&[fast(), after.clone()].concat()), "{after:?}");
        }
        // The image data before the other boxes, and none at all.
        let first = [ftyp(), boxed(b"mdat", &[7; 100]), boxed(b"moov", &[0; 40])];
        assert!(!ends(&first.concat()));
        assert!(!ends(&head()));
    }

    #[test]
    fn a_box_without_a_right_size_is_refused() {
        let data = [7; 100];
        // Size 0: to the end of the file.
        assert!(!ends(&[head(), sized(0, b"mdat", &data)].concat()));
        assert!(!ends(&[head(), sized_64(0, b"mdat", &data)].concat()));
        assert!(!ends(&[ftyp(), sized(0, b"moov", &data)].concat()));
        // Smaller than the box's own header.
        for size in 2..8 {
            assert!(!ends(
                &[ftyp(), sized(size, b"free", b""), boxed(b"mdat", &data)].concat()
            ));
        }
        for size in 1..16 {
            assert!(!ends(
                &[ftyp(), sized_64(size, b"free", b""), boxed(b"mdat", &data)].concat()
            ));
        }
        // One byte more or less than the file has.
        for size in [107, 109] {
            assert!(!ends(&[head(), sized(size, b"mdat", &data)].concat()));
        }
        for size in [115, 117, u64::MAX, u64::MAX - 40] {
            assert!(!ends(&[head(), sized_64(size, b"mdat", &data)].concat()));
        }
        // A box before the image data that covers it, and more.
        assert!(!ends(
            &[ftyp(), sized(200, b"moov", b""), boxed(b"mdat", &data)].concat()
        ));
    }

    /// Each file here would end with its image data if the box were taken for as small as it says.
    #[test]
    fn a_box_smaller_than_its_header_does_not_make_the_next_bytes_a_box() {
        // After 4 bytes: a size of 12, `mdat` and four bytes.
        let four = [ftyp(), sized(4, &12u32.to_be_bytes(), b"mdat1234")];
        assert!(!ends(&four.concat()));
        // After 12 bytes: the lower half of the size, 12, is the size of the next box.
        let twelve = [ftyp(), sized_64(12, b"free", b"mdat1234")];
        assert!(!ends(&twelve.concat()));
        // An `ftyp` without content: `crx ` is the size of the next box, not the brand. The file
        // would be 1.6 GB long, so only its length is given.
        let brand = u64::from(u32::from_be_bytes(*b"crx "));
        let empty = [boxed(b"ftyp", b""), b"crx mdat".to_vec()].concat();
        assert!(!last_box_is_image_data(&mut Cursor::new(empty), 8 + brand).unwrap());
    }

    #[test]
    fn a_cut_file_is_refused_at_every_length() {
        let whole = fast();
        for len in 0..whole.len() {
            assert!(!ends(&whole[..len]), "{len} bytes");
        }
        assert!(!ends(b"1234567"));
    }

    #[test]
    fn only_the_brand_of_a_cr3_in_the_first_box_is_accepted() {
        let rest = [boxed(b"moov", &[0; 40]), boxed(b"mdat", &[7; 100])].concat();
        let with = |first: Vec<u8>| ends(&[first, rest.clone()].concat());
        assert!(with(ftyp()));
        assert!(with(boxed(b"ftyp", b"crx ")));
        assert!(!with(boxed(b"ftyp", b"heic\0\0\0\x01crx ")));
        assert!(!with(boxed(b"ftyp", b"CRX \0\0\0\x01")));
        assert!(!with(boxed(b"ftyp", b"")));
        assert!(!with(boxed(b"free", b"crx \0\0\0\x01")));
        assert!(!with([boxed(b"free", b""), ftyp()].concat()));
        assert!(!with(Vec::new()));
    }

    #[test]
    fn sixty_four_boxes_are_gone_through_and_no_more() {
        let with = |free: usize| {
            let boxes = [
                ftyp(),
                boxed(b"free", b"").repeat(free),
                boxed(b"mdat", b""),
            ];
            ends(&boxes.concat())
        };
        assert!(with(62));
        assert!(!with(63));
    }

    #[test]
    fn a_file_is_judged_by_its_extension_and_content() {
        let dir = TestDir::new("files");
        let data = [&[0xff, 0xd8, 0xff, 0xe0][..], &[0; 100]].concat();
        for (name, content, expected) in [
            ("fast.cr3", fast(), true),
            ("UPPER.CR3", fast(), true),
            ("slow.cr3", slow(), false),
            ("jpeg.cr3", data, false),
            ("empty.cr3", Vec::new(), false),
            ("cut.cr3", fast()[..150].to_vec(), false),
            ("fast.cr2", fast(), false),
            ("fast.jpg", fast(), false),
            ("cr3", fast(), false),
        ] {
            assert_eq!(
                ends_with_image_data(&dir.file(name, &content)),
                expected,
                "{name}"
            );
        }
        assert!(!ends_with_image_data(&dir.0.join("gone.cr3")));
        let folder = dir.0.join("folder.cr3");
        std::fs::create_dir(&folder).unwrap();
        assert!(!ends_with_image_data(&folder));
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_is_refused_and_the_check_locks_nobody_out() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = TestDir::new("locked");
        let file = dir.file("locked.cr3", &fast());
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&file)
            .unwrap();
        assert!(!ends_with_image_data(&file));
        drop(held);
        assert!(ends_with_image_data(&file));
    }

    /// A command sent to ExifTool: whether it has the option, and its files' names.
    type Sent = (bool, Vec<String>);

    /// An ExifTool stand-in that records each command and answers for every file it names. After
    /// `exit_at` commands other than `-ver` the next one ends it, unanswered.
    struct Recorder {
        tool: ExifTool,
        log: PathBuf,
    }

    impl Recorder {
        fn start(dir: &TestDir, exit_at: Option<usize>) -> Self {
            let log = dir.0.join("commands.txt");
            let log_arg = format!("{LOG_PREFIX}{}", log.display());
            let exit_arg = format!(
                "{EXIT_PREFIX}{}",
                exit_at.map(|at| at.to_string()).unwrap_or_default()
            );
            let args = [
                "--ignored",
                "--exact",
                "--test-threads=1",
                "--quiet",
                "--",
                ENTRY,
                &log_arg,
                &exit_arg,
            ];
            let program = std::env::current_exe().unwrap();
            let mut tool = ExifTool::start_with(&program.to_string_lossy(), &args).unwrap();
            // The first answer also holds the test harness's own first line.
            tool.version().expect("the stand-in answers");
            Self { tool, log }
        }

        /// The commands since the last call.
        fn sent(&self) -> Vec<Sent> {
            let text = std::fs::read_to_string(&self.log).unwrap_or_default();
            let _ = std::fs::remove_file(&self.log);
            text.split_terminator(&format!("{END}\n"))
                .map(|command| {
                    let fast = command.lines().any(|line| line == WITHOUT_IMAGE_DATA);
                    let files = command
                        .lines()
                        .map(Path::new)
                        .filter(|line| line.is_absolute())
                        .filter_map(Path::file_name)
                        .map(|name| name.to_string_lossy().into_owned())
                        .collect();
                    (fast, files)
                })
                .collect()
        }
    }

    fn command(fast: bool, files: &[&str]) -> Sent {
        (fast, files.iter().map(|file| file.to_string()).collect())
    }

    #[test]
    #[ignore = "helper process for other tests; they start it, it is not a test itself"]
    fn recording_exiftool_entry() {
        let argument = |prefix: &str| {
            std::env::args().find_map(|arg| arg.strip_prefix(prefix).map(str::to_owned))
        };
        let Some(log) = argument(LOG_PREFIX) else {
            return;
        };
        let exit_at: Option<usize> = argument(EXIT_PREFIX).and_then(|text| text.parse().ok());
        // Through the raw handle: libtest only captures the print! macros.
        let mut out = std::io::stdout();
        let mut command: Vec<String> = Vec::new();
        let mut commands = 0;
        for line in std::io::stdin().lock().lines() {
            let line = line.unwrap();
            if line == "False" {
                break;
            }
            let Some(seq) = line.strip_prefix("-execute") else {
                command.push(line);
                continue;
            };
            let lines = std::mem::take(&mut command);
            let answer = if lines.iter().any(|line| line == "-ver") {
                "13.64".to_owned()
            } else {
                let mut file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&log)
                    .unwrap();
                write!(file, "{}\n{END}\n", lines.join("\n")).unwrap();
                if exit_at == Some(commands) {
                    break;
                }
                commands += 1;
                let objects: Vec<_> = lines
                    .iter()
                    .filter(|line| Path::new(line).is_absolute())
                    .map(|line| {
                        let xmp = line.ends_with(".xmp");
                        let mime = if xmp {
                            "application/rdf+xml"
                        } else {
                            "image/jpeg"
                        };
                        serde_json::json!({"SourceFile": line, "File:MIMEType": mime})
                    })
                    .collect();
                serde_json::Value::Array(objects).to_string()
            };
            let stderr_end = crate::test_support::echo4(&lines);
            std::io::stderr().write_all(stderr_end.as_bytes()).unwrap();
            write!(out, "{answer}\n{{ready{seq}}}\n").unwrap();
            out.flush().unwrap();
        }
        std::process::exit(0);
    }

    #[test]
    fn each_read_of_one_image_sends_the_option_only_for_a_fast_cr3() {
        let dir = TestDir::new("one-image");
        let mut recorder = Recorder::start(&dir, None);
        let size_0 = [head(), sized(0, b"mdat", &[7; 100])].concat();
        for (name, content, fast) in [
            ("fast.cr3", fast(), true),
            ("UPPER.CR3", fast(), true),
            ("slow.cr3", slow(), false),
            ("size0.cr3", size_0, false),
            ("jpeg.cr3", vec![0xff, 0xd8], false),
            ("image.jpg", fast(), false),
            ("image.dng", fast(), false),
            ("image.orf", fast(), false),
            ("image.arw", fast(), false),
        ] {
            let image = dir.file(name, &content);
            let sidecar = dir.file(
                &Path::new(name).with_extension("xmp").to_string_lossy(),
                b"",
            );
            let fallback = Fallback::Windows1252;
            let raw = crate::supports_sidecar(&image);
            let mut expected = vec![command(fast, &[name])];
            if raw {
                let sidecar = sidecar.file_name().unwrap().to_string_lossy();
                // Never with the option, whatever the image is.
                expected.push(command(false, &[&sidecar]));
            }
            recorder.tool.read_metadata(&image, fallback).unwrap();
            assert_eq!(recorder.sent(), expected, "{name}, the window");
            recorder
                .tool
                .read_undamaged_metadata(&image, fallback)
                .unwrap();
            assert_eq!(recorder.sent(), expected, "{name}, before a write");
            recorder.tool.read_camera_data(&image).unwrap();
            assert_eq!(recorder.sent(), expected[..1], "{name}, the camera data");
            std::fs::remove_file(sidecar).unwrap();
        }
    }

    type BatchRead = fn(&mut ExifTool, &[PathBuf]) -> Vec<(PathBuf, bool)>;

    /// Every read of many images, each as the paths of its answer and whether each is read.
    const BATCH_READS: [(&str, BatchRead); 3] = [
        ("the filter", |tool, images| {
            tool.read_metadata_many(images, Fallback::Windows1252)
                .into_iter()
                .map(|(path, read)| (path, read.is_ok()))
                .collect()
        }),
        ("the catalog", |tool, images| {
            tool.read_catalog_metadata(images, Fallback::Windows1252)
                .unwrap()
                .into_iter()
                .map(|(path, read)| (path, read.is_ok()))
                .collect()
        }),
        ("times and positions", |tool, images| {
            tool.read_times_and_positions(images, Fallback::Windows1252)
                .unwrap()
                .into_iter()
                .map(|(path, read)| (path, read.is_ok()))
                .collect()
        }),
    ];

    #[test]
    fn a_batch_is_split_only_when_it_has_both_kinds() {
        let dir = TestDir::new("batches");
        let mut recorder = Recorder::start(&dir, None);
        let file = |name: &str, content: Vec<u8>| dir.file(name, &content);
        let fast_1 = file("fast1.cr3", fast());
        let fast_2 = file("fast2.CR3", fast());
        let slow_1 = file("slow1.cr3", slow());
        let slow_2 = file("slow2.cr3", slow());
        let jpeg = file("image.jpg", vec![0xff, 0xd8]);
        dir.file("fast1.xmp", b"");
        dir.file("slow1.xmp", b"");
        let cases: [(&[&PathBuf], Vec<Sent>); 6] = [
            (
                &[&fast_1, &jpeg, &slow_1, &fast_2],
                vec![
                    command(false, &["image.jpg", "slow1.cr3"]),
                    command(true, &["fast1.cr3", "fast2.CR3"]),
                    command(false, &["fast1.xmp", "slow1.xmp"]),
                ],
            ),
            (
                &[&fast_1, &fast_2],
                vec![
                    command(true, &["fast1.cr3", "fast2.CR3"]),
                    command(false, &["fast1.xmp"]),
                ],
            ),
            (
                &[&slow_2, &slow_1],
                vec![
                    command(false, &["slow2.cr3", "slow1.cr3"]),
                    command(false, &["slow1.xmp"]),
                ],
            ),
            (&[&jpeg], vec![command(false, &["image.jpg"])]),
            (
                &[&fast_2, &jpeg, &fast_2, &jpeg],
                vec![
                    command(false, &["image.jpg"]),
                    command(true, &["fast2.CR3"]),
                ],
            ),
            (&[], Vec::new()),
        ];
        for (read, batch_read) in BATCH_READS {
            for (images, expected) in &cases {
                let images: Vec<_> = images.iter().map(|image| (*image).clone()).collect();
                let answer = batch_read(&mut recorder.tool, &images);
                assert_eq!(&recorder.sent(), expected, "{read}, {images:?}");
                let all: Vec<_> = images.into_iter().map(|image| (image, true)).collect();
                assert_eq!(answer, all, "{read}");
            }
        }
    }

    #[test]
    fn a_failed_call_fails_the_whole_batch_and_nothing_more_is_sent() {
        for exit_at in [0, 1] {
            let dir = TestDir::new(&format!("failed-call-{exit_at}"));
            let images = [
                dir.file("fast.cr3", &fast()),
                dir.file("image.jpg", &[0xff, 0xd8]),
            ];
            dir.file("fast.xmp", b"");
            let both = [command(false, &["image.jpg"]), command(true, &["fast.cr3"])];
            let mut recorder = Recorder::start(&dir, Some(exit_at));
            let error = recorder
                .tool
                .read_catalog_metadata(&images, Fallback::Windows1252)
                .unwrap_err();
            // The first call's own error, not that of a command sent to a broken process.
            assert!(error.to_string().contains("exited unexpectedly"), "{error}");
            assert_eq!(recorder.sent(), both[..=exit_at]);

            // The filter's read has no outer error: every image has the call's error.
            let mut recorder = Recorder::start(&dir, Some(exit_at));
            let reads = recorder
                .tool
                .read_metadata_many(&images, Fallback::Windows1252);
            assert_eq!(reads.len(), 2);
            for (path, read) in reads {
                let error = read.unwrap_err().to_string();
                assert!(
                    error.contains("exited unexpectedly"),
                    "{}: {error}",
                    path.display()
                );
            }
            assert_eq!(recorder.sent(), both[..=exit_at]);
        }
    }
}
