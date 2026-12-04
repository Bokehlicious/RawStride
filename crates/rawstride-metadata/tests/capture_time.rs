//! Windows integration tests for capture-time corrections through ExifTool and the safe write.
#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};

use rawstride_metadata::edit::{EditError, EditOptions};
use rawstride_metadata::journal::Journal;
use rawstride_metadata::reconcile::IimDigest;
use rawstride_metadata::safe_write::{NoImageCheck, Stage};
use rawstride_metadata::{
    CaptureTimeChange, CaptureTimeReport, DateCreatedChange, ExifTool, sidecar_path,
};

#[path = "../../rawstride-thumbcache/src/jpeg_fixture.rs"]
mod jpeg_fixture;

const OLD: &str = "2026:10:27 23:28:37";
const NEW: &str = "2026:10:28 00:28:37";

struct Scratch {
    dir: PathBuf,
    journal: Journal,
    tool: ExifTool,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pw-capture-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let journal = Journal::open(&dir.join("journal")).unwrap();
        let mut tool = match std::env::var("PW_EXIFTOOL_PL") {
            Ok(pl) => ExifTool::start_with("perl", &[&pl]),
            Err(_) => ExifTool::start(),
        }
        .expect("ExifTool is required (docs/TESTING.md §4.5)");
        tool.execute(&["-ver".into()])
            .expect("ExifTool must answer");
        Self { dir, journal, tool }
    }

    fn jpeg(&self, name: &str) -> PathBuf {
        let file = self.dir.join(name).with_extension("jpg");
        fs::write(&file, jpeg_fixture::SMALL).unwrap();
        file
    }

    fn raw(&mut self, name: &str, tags: &[&str]) -> PathBuf {
        let jpeg = self.jpeg(name);
        if !tags.is_empty() {
            self.seed(&jpeg, tags);
        }
        let raw = jpeg.with_extension("ARW");
        fs::rename(jpeg, &raw).unwrap();
        raw
    }

    fn seed(&mut self, file: &Path, tags: &[&str]) {
        let args = ["-overwrite_original"]
            .into_iter()
            .chain(tags.iter().copied())
            .map(str::to_owned)
            .chain([file.to_string_lossy().into_owned()])
            .collect::<Vec<_>>();
        let response = self.tool.execute(&args).unwrap();
        assert!(response.contains("1 image files updated"), "{response}");
    }

    fn tags(&mut self, file: &Path, names: &[&str]) -> serde_json::Value {
        let args = ["-j", "-n", "-struct", "-api", "structformat=jsonq", "-G1"]
            .into_iter()
            .map(str::to_owned)
            .chain(names.iter().map(|name| format!("-{name}")))
            .chain([file.to_string_lossy().into_owned()])
            .collect::<Vec<_>>();
        let response = self.tool.execute(&args).unwrap();
        let stdout = response.split("--- stderr ---").next().unwrap();
        let objects: Vec<serde_json::Value> = serde_json::from_str(stdout).unwrap();
        objects.into_iter().next().unwrap()
    }

    fn shift(
        &mut self,
        file: &Path,
        expected: &str,
        seconds: i64,
        zone: Option<i16>,
    ) -> Result<CaptureTimeReport, EditError> {
        self.shift_with(file, expected, seconds, zone, EditOptions::default())
    }

    fn shift_with(
        &mut self,
        file: &Path,
        expected: &str,
        seconds: i64,
        zone: Option<i16>,
        options: EditOptions,
    ) -> Result<CaptureTimeReport, EditError> {
        self.tool.write_capture_time_safely(
            file,
            &CaptureTimeChange {
                expected: expected.into(),
                shift_seconds: seconds,
                zone_minutes: zone,
            },
            &options,
            &NoImageCheck,
            &self.journal,
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn assert_written(
    report: CaptureTimeReport,
    old: &str,
    new: &str,
    date_created: DateCreatedChange,
) {
    let CaptureTimeReport::Written {
        old: before,
        new: after,
        date_created: date,
        ..
    } = report
    else {
        panic!("expected a write, got {report:?}");
    };
    assert_eq!((&*before, &*after, date), (old, new, date_created));
}

fn assert_folder_time(tool: &mut ExifTool, file: &Path, expected: &str) {
    let values = tool.read_folder_values(&[file.to_owned()]).unwrap();
    assert_eq!(
        values.capture_times.get(file).map(String::as_str),
        Some(expected)
    );
}

#[test]
fn jpeg_dates_cross_midnight_and_round_trip_with_current_iim_checksum() {
    let mut scratch = Scratch::new("midnight");
    let jpeg = scratch.jpeg("bild ä");
    scratch.seed(
        &jpeg,
        &[
            "-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37",
            "-ExifIFD:CreateDate=2026:10:27 23:28:37",
            "-ExifIFD:SubSecTimeOriginal=252",
            "-ExifIFD:SubSecTimeDigitized=140",
            "-ExifIFD:OffsetTimeOriginal=+01:00",
            "-ExifIFD:OffsetTimeDigitized=+01:00",
            "-XMP-exif:DateTimeOriginal=2026-10-27T23:28:37.252+01:00",
            "-XMP-exif:DateTimeDigitized=2026-10-27T23:28:37.14+01:00",
            "-XMP-xmp:CreateDate=2026-10-27T23:28:37.40+01:00",
            "-XMP-photoshop:DateCreated=2026-10-27T23:28:37.252+01:00",
            "-IPTC:DateCreated=2026:10:27",
            "-IPTC:TimeCreated=23:28:37+01:00",
            "-IPTC:DigitalCreationDate=2025:10:27",
            "-IPTC:DigitalCreationTime=23:58:22+02:00",
            "-Photoshop:IPTCDigest=new",
            "-IFD0:ModifyDate=2026:10:21 20:22:31",
            "-ExifIFD:SubSecTime=20",
            "-ExifIFD:OffsetTime=+01:00",
            "-GPS:GPSDateStamp=2026:10:27",
            "-GPS:GPSTimeStamp=22:28:37",
        ],
    );
    let names = [
        "ExifIFD:all",
        "IFD0:ModifyDate",
        "XMP:all",
        "IPTC:all",
        "GPS:all",
    ];
    let before = scratch.tags(&jpeg, &names);
    assert_written(
        scratch.shift(&jpeg, OLD, 3600, None).unwrap(),
        OLD,
        NEW,
        DateCreatedChange::Moved,
    );
    let after = scratch.tags(&jpeg, &names);
    for (name, value) in [
        ("ExifIFD:DateTimeOriginal", NEW),
        ("ExifIFD:CreateDate", NEW),
        ("XMP-exif:DateTimeOriginal", "2026:10:28 00:28:37.252+01:00"),
        ("XMP-exif:DateTimeDigitized", "2026:10:28 00:28:37.14+01:00"),
        ("XMP-xmp:CreateDate", "2026:10:28 00:28:37.40+01:00"),
        ("XMP-photoshop:DateCreated", "2026:10:28 00:28:37.252+01:00"),
        ("IPTC:DateCreated", "2026:10:28"),
        ("IPTC:TimeCreated", "00:28:37+01:00"),
    ] {
        assert_eq!(after[name], value, "{name}");
    }
    for name in [
        "IFD0:ModifyDate",
        "ExifIFD:SubSecTime",
        "ExifIFD:SubSecTimeOriginal",
        "ExifIFD:SubSecTimeDigitized",
        "ExifIFD:OffsetTime",
        "GPS:GPSDateStamp",
        "GPS:GPSTimeStamp",
        "IPTC:DigitalCreationDate",
        "IPTC:DigitalCreationTime",
    ] {
        assert!(!before[name].is_null(), "{name}");
        assert_eq!(after[name], before[name], "{name}");
    }
    assert_eq!(
        scratch
            .tool
            .read_metadata(&jpeg, Default::default())
            .unwrap()
            .state
            .digest,
        IimDigest::Matches
    );
    assert_folder_time(&mut scratch.tool, &jpeg, NEW);
    let bytes = fs::read(&jpeg).unwrap();
    assert_eq!(
        scratch.shift(&jpeg, OLD, 3600, None).unwrap(),
        CaptureTimeReport::Changed { found: NEW.into() }
    );
    assert_eq!(fs::read(&jpeg).unwrap(), bytes);
    assert_written(
        scratch.shift(&jpeg, NEW, -3600, None).unwrap(),
        NEW,
        OLD,
        DateCreatedChange::Moved,
    );
    let restored = scratch.tags(&jpeg, &names);
    for (name, value) in before.as_object().unwrap() {
        assert_eq!(&restored[name], value, "{name}");
    }
    assert_eq!(
        scratch
            .tool
            .read_metadata(&jpeg, Default::default())
            .unwrap()
            .state
            .digest,
        IimDigest::Matches
    );
}

#[test]
fn zoneless_date_created_moves_within_the_day_and_removes_iim_time() {
    let mut scratch = Scratch::new("zoneless");
    let jpeg = scratch.jpeg("zoneless");
    // The tag writer supplies a local offset even with #, so seed the original datasets as bytes.
    let iim = scratch.dir.join("zoneless.iim");
    fs::write(
        &iim,
        b"\x1c\x02\x00\x00\x02\x00\x04\x1c\x02\x37\x00\x0820261027\x1c\x02\x3c\x00\x06162837",
    )
    .unwrap();
    scratch.seed(
        &jpeg,
        &[
            "-ExifIFD:DateTimeOriginal=2026:10:27 16:28:37",
            "-XMP-photoshop:DateCreated=2026-10-27T16:28:37",
            &format!("-IPTC<={}", iim.display()),
            "-Photoshop:IPTCDigest=new",
        ],
    );
    assert_eq!(
        scratch.tags(&jpeg, &["IPTC:TimeCreated"])["IPTC:TimeCreated"],
        "16:28:37"
    );
    assert_written(
        scratch
            .shift(&jpeg, "2026:10:27 16:28:37", 3600, None)
            .unwrap(),
        "2026:10:27 16:28:37",
        "2026:10:27 17:28:37",
        DateCreatedChange::Moved,
    );
    let tags = scratch.tags(&jpeg, &["XMP-photoshop:DateCreated", "IPTC:all"]);
    assert_eq!(tags["XMP-photoshop:DateCreated"], "2026:10:27 17:28:37");
    assert_eq!(tags["IPTC:DateCreated"], "2026:10:27");
    assert!(tags["IPTC:TimeCreated"].is_null());
}

#[test]
fn an_older_exif_version_gets_the_requested_zone_in_xmp() {
    let mut scratch = Scratch::new("old-exif");
    let jpeg = scratch.jpeg("old");
    scratch.seed(
        &jpeg,
        &[
            "-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37",
            "-ExifIFD:ExifVersion=0221",
        ],
    );
    assert_written(
        scratch.shift(&jpeg, OLD, 0, Some(120)).unwrap(),
        OLD,
        OLD,
        DateCreatedChange::NotPresent,
    );
    let tags = scratch.tags(&jpeg, &["ExifIFD:all", "XMP-exif:DateTimeOriginal"]);
    assert_eq!(tags["ExifIFD:ExifVersion"], "0221");
    assert!(tags["ExifIFD:OffsetTimeOriginal"].is_null());
    assert_eq!(
        tags["XMP-exif:DateTimeOriginal"],
        "2026:10:27 23:28:37+02:00"
    );
    let suggested = scratch
        .tool
        .read_metadata(&jpeg, Default::default())
        .unwrap()
        .reconciled
        .suggested_date_created
        .unwrap();
    assert_eq!(suggested.to_xmp(), "2026-10-27T23:28:37+02:00");
}

fn packet(content: &str) -> String {
    format!(
        r#"<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>
<x:xmpmeta xmlns:x='adobe:ns:meta/'>
  <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>
    <rdf:Description rdf:about='' xmlns:exif='http://ns.adobe.com/exif/1.0/' xmlns:xmp='http://ns.adobe.com/xap/1.0/' xmlns:photoshop='http://ns.adobe.com/photoshop/1.0/' xmlns:note='http://ns.example.org/note/'>
      {content}
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>
<?xpacket end='w'?>"#
    )
}

#[test]
fn raw_sidecar_is_created_or_updated_without_modifying_the_raw() {
    let mut scratch = Scratch::new("raw");
    for (name, has_sidecar) in [("new", false), ("existing", true)] {
        let raw = scratch.raw(
            name,
            &[
                "-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37",
                "-ExifIFD:SubSecTimeOriginal=252",
                "-ExifIFD:OffsetTimeOriginal=+01:00",
            ],
        );
        let sidecar = sidecar_path(&raw);
        if has_sidecar {
            fs::write(&sidecar, packet("<xmp:Rating>4</xmp:Rating><xmp:CreateDate>2026-10-27T23:28:37.50Z</xmp:CreateDate>")).unwrap();
        }
        let bytes = fs::read(&raw).unwrap();
        let modified = fs::metadata(&raw).unwrap().modified().unwrap();
        assert_written(
            scratch.shift(&raw, OLD, 3600, None).unwrap(),
            OLD,
            NEW,
            DateCreatedChange::NotPresent,
        );
        assert_eq!(fs::read(&raw).unwrap(), bytes);
        assert_eq!(fs::metadata(&raw).unwrap().modified().unwrap(), modified);
        let tags = scratch.tags(&sidecar, &["XMP:all"]);
        assert_eq!(
            tags["XMP-exif:DateTimeOriginal"],
            "2026:10:28 00:28:37.252+01:00"
        );
        if has_sidecar {
            assert_eq!(tags["XMP-xmp:Rating"], "4");
            assert_eq!(tags["XMP-xmp:CreateDate"], "2026:10:28 00:28:37.50Z");
        }
        assert_folder_time(&mut scratch.tool, &raw, NEW);
        let suggested = scratch
            .tool
            .read_metadata(&raw, Default::default())
            .unwrap()
            .reconciled
            .suggested_date_created
            .unwrap();
        assert_eq!(suggested.to_xmp(), "2026-10-28T00:28:37.252+01:00");
    }
}

#[test]
fn a_list_or_qualified_capture_time_in_a_sidecar_is_refused() {
    let mut scratch = Scratch::new("malformed");
    for (name, node) in [
        (
            "list",
            "<rdf:Seq><rdf:li>2026-10-27T23:28:37</rdf:li></rdf:Seq>",
        ),
        (
            "qualified",
            "<rdf:Description><rdf:value>2026-10-27T23:28:37</rdf:value><note:Note>qualifier</note:Note></rdf:Description>",
        ),
        (
            "qualified-without-value",
            "<rdf:Description><note:Note>qualifier</note:Note></rdf:Description>",
        ),
        (
            "underscore-qualifier",
            "<rdf:Description><rdf:value>2026-10-27T23:28:37</rdf:value><note:_x>qualifier</note:_x></rdf:Description>",
        ),
    ] {
        let raw = scratch.raw(name, &["-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37"]);
        let sidecar = sidecar_path(&raw);
        let xmp = packet(&format!(
            "<exif:DateTimeOriginal>{node}</exif:DateTimeOriginal>"
        ));
        fs::write(&sidecar, &xmp).unwrap();
        let tags = scratch.tags(&sidecar, &["XMP:all"]);
        if name == "qualified-without-value" {
            assert!(tags["XMP-exif:DateTimeOriginal"].is_null(), "{tags}");
            assert_eq!(tags["XMP-exif:DateTimeOriginalNote"], "qualifier", "{tags}");
        }
        if name == "underscore-qualifier" {
            assert_eq!(tags["XMP-exif:DateTimeOriginal_x"], "qualifier", "{tags}");
        }
        let bytes = fs::read(&raw).unwrap();
        assert!(
            matches!(scratch.shift(&raw, OLD, 3600, None), Err(EditError::Unsupported(reason)) if reason.contains("malformed")),
            "{name}"
        );
        assert_eq!(fs::read(&sidecar).unwrap(), xmp.as_bytes());
        assert_eq!(fs::read(&raw).unwrap(), bytes);
    }
}

#[test]
fn jpeg_date_created_list_and_its_iim_form_stay_while_capture_time_moves() {
    let mut scratch = Scratch::new("date-created-list");
    let jpeg = scratch.jpeg("list");
    let xmp = scratch.dir.join("input.xmp");
    fs::write(&xmp, packet("<photoshop:DateCreated><rdf:Seq><rdf:li>2026-10-27T23:28:37+01:00</rdf:li></rdf:Seq></photoshop:DateCreated>")).unwrap();
    scratch.seed(
        &jpeg,
        &[
            "-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37",
            "-IPTC:DateCreated=2026:10:27",
            "-IPTC:TimeCreated=23:28:37+01:00",
            &format!("-XMP<={}", xmp.display()),
        ],
    );
    let names = ["XMP-photoshop:DateCreated", "IPTC:all"];
    let before = scratch.tags(&jpeg, &names);
    assert!(before["XMP-photoshop:DateCreated"].is_array());
    assert_eq!(before["IPTC:TimeCreated"], "23:28:37+01:00");
    assert_written(
        scratch.shift(&jpeg, OLD, 3600, None).unwrap(),
        OLD,
        NEW,
        DateCreatedChange::Left,
    );
    assert_eq!(scratch.tags(&jpeg, &names), before);
}

#[test]
fn create_iim_adds_the_moved_date_created() {
    let mut scratch = Scratch::new("create-iim");
    let jpeg = scratch.jpeg("create");
    scratch.seed(
        &jpeg,
        &[
            "-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37",
            "-XMP-photoshop:DateCreated=2026-10-27T23:28:37+01:00",
        ],
    );
    assert!(scratch.tags(&jpeg, &["IPTC:DateCreated"])["IPTC:DateCreated"].is_null());
    let mut options = EditOptions::default();
    options.settings.create_iim = true;
    assert_written(
        scratch.shift_with(&jpeg, OLD, 3600, None, options).unwrap(),
        OLD,
        NEW,
        DateCreatedChange::Moved,
    );
    let tags = scratch.tags(&jpeg, &["IPTC:all"]);
    assert_eq!(tags["IPTC:DateCreated"], "2026:10:28");
    assert_eq!(tags["IPTC:TimeCreated"], "00:28:37+01:00");
    assert_eq!(
        scratch
            .tool
            .read_metadata(&jpeg, Default::default())
            .unwrap()
            .state
            .digest,
        IimDigest::Matches
    );
}

#[test]
fn stopped_changes_leave_raw_bytes_and_absent_sidecars_alone() {
    let mut scratch = Scratch::new("stop");
    let raw = scratch.raw(
        "time",
        &[
            "-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37",
            "-ExifIFD:OffsetTimeOriginal=+01:00",
        ],
    );
    let missing = scratch.raw("missing", &[]);
    for (file, seconds, zone, report) in [
        (&raw, 0, None, CaptureTimeReport::Unchanged),
        (&raw, 0, Some(60), CaptureTimeReport::Unchanged),
        (&raw, i64::MAX, None, CaptureTimeReport::OutOfRange),
        (&missing, 3600, None, CaptureTimeReport::NoCaptureTime),
    ] {
        let bytes = fs::read(file).unwrap();
        assert_eq!(scratch.shift(file, OLD, seconds, zone).unwrap(), report);
        assert!(!sidecar_path(file).exists());
        assert_eq!(fs::read(file).unwrap(), bytes);
    }
    let unsupported = scratch.dir.join("unsupported.png");
    fs::write(&unsupported, b"unreadable image").unwrap();
    let bytes = fs::read(&raw).unwrap();
    for zone in [-841, 841] {
        assert!(matches!(
            scratch.shift(&raw, OLD, 3600, Some(zone)),
            Err(EditError::Unsupported(_))
        ));
    }
    assert_eq!(fs::read(&raw).unwrap(), bytes);
    assert!(!sidecar_path(&raw).exists());
    assert!(matches!(
        scratch.shift(&unsupported, OLD, 3600, None),
        Err(EditError::Unsupported(_))
    ));
    assert_eq!(fs::read(&unsupported).unwrap(), b"unreadable image");
}

#[test]
fn read_only_jpeg_and_sidecar_fail_during_precheck() {
    let mut scratch = Scratch::new("read-only");
    let jpeg = scratch.jpeg("embedded");
    scratch.seed(&jpeg, &["-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37"]);
    let raw = scratch.raw(
        "sidecar",
        &["-ExifIFD:DateTimeOriginal=2026:10:27 23:28:37"],
    );
    let sidecar = sidecar_path(&raw);
    fs::write(&sidecar, packet("<xmp:Rating>4</xmp:Rating>")).unwrap();
    let original_raw = fs::read(&raw).unwrap();
    for (file, target) in [(&jpeg, &jpeg), (&raw, &sidecar)] {
        let bytes = fs::read(target).unwrap();
        let saved = fs::metadata(target).unwrap().permissions();
        let mut read_only = saved.clone();
        read_only.set_readonly(true);
        fs::set_permissions(target, read_only).unwrap();
        let result = scratch.shift(file, OLD, 3600, None);
        fs::set_permissions(target, saved).unwrap();
        assert!(
            matches!(&result, Err(EditError::Write(error)) if error.stage == Stage::Precheck),
            "{result:?}"
        );
        assert_eq!(fs::read(target).unwrap(), bytes);
    }
    assert_eq!(fs::read(&raw).unwrap(), original_raw);
}
