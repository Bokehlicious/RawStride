//! State and planning for Adjust Capture Time (ADR 0020 C5).

use std::path::{Path, PathBuf};

use rawstride_metadata::capture_time::CaptureTimeChange;

use crate::capture_shift::{
    CameraKey, CameraShiftGroup, KnownTimeBlock, ReadyShift, ShiftImage, ShiftPlan, camera_groups,
    known_shift, known_time_reference, parse_known_time, parse_shift_field, parse_zone, plan_shift,
    shift_seconds,
};
use crate::capture_time_text::shown_time_text;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptureInputs {
    pub use_known_time: bool,
    pub backwards: bool,
    pub shift_fields: [String; 4],
    pub known_time: String,
    pub zone: String,
    pub unticked: Vec<CameraKey>,
}

/// Exclusions from the submitted plan, for the batch summary.
#[derive(Debug, PartialEq, Eq)]
pub struct CaptureLeftOut {
    pub no_time: usize,
    pub unsupported: usize,
    pub shared_sidecar: Vec<PathBuf>,
    pub out_of_range: Vec<PathBuf>,
}

/// The paths use the tab's spelling until the caller resolves them for the worker.
#[derive(Debug)]
pub struct CaptureApply {
    pub rows: Vec<(PathBuf, CaptureTimeChange)>,
    pub left_out: CaptureLeftOut,
}

#[derive(Debug)]
pub struct CaptureWindow {
    paths: Vec<PathBuf>,
    reference: PathBuf,
    reading: (usize, usize),
    fixed: Option<FixedCapture>,
    inputs: CaptureInputs,
    #[cfg(test)]
    plans_made: usize,
}

#[derive(Debug)]
struct FixedCapture {
    images: Vec<ShiftImage>,
    tab_files: Vec<PathBuf>,
    groups: Vec<CameraShiftGroup>,
    preview: Option<ReadyShift>,
    shift: Option<i64>,
    reference_block: Option<KnownTimeBlock>,
}

impl CaptureWindow {
    pub fn new(paths: Vec<PathBuf>, reference: PathBuf) -> Self {
        Self {
            paths,
            reference,
            reading: (0, 0),
            fixed: None,
            inputs: CaptureInputs::default(),
            #[cfg(test)]
            plans_made: 0,
        }
    }

    pub fn reading(&self) -> Option<(usize, usize)> {
        self.fixed.is_none().then_some(self.reading)
    }

    /// Gather a fresh set after a read completes. Missing paths count as read without a time.
    /// Once every image is read, keep the full snapshot for the lifetime of the window.
    pub fn refresh(
        &mut self,
        tab_files: &impl crate::FileList,
        mut lookup: impl FnMut(&Path) -> Option<ShiftImage>,
    ) {
        if self.fixed.is_some() {
            return;
        }
        let images: Vec<_> = self
            .paths
            .iter()
            .map(|path| {
                tab_files
                    .holds(path)
                    .then(|| lookup(path))
                    .flatten()
                    .unwrap_or_else(|| ShiftImage {
                        path: path.clone(),
                        read: true,
                        time: None,
                        make: None,
                        model: None,
                        serial_number: None,
                    })
            })
            .collect();
        let (read, total) = images
            .iter()
            .filter(|image| rawstride_metadata::supports_rating(&image.path))
            .fold((0, 0), |(read, total), image| {
                (read + usize::from(image.read), total + 1)
            });
        if read < total {
            self.reading = (read, total);
            return;
        }
        // The plan waits only for the files it can write; the cameras need every image's read.
        let read = images.iter().filter(|image| image.read).count();
        if read < images.len() {
            self.reading = (read, images.len());
            return;
        }
        let tab_files = tab_files.to_vec();
        let ShiftPlan::Ready(preview) = plan_shift(&images, &tab_files, &[], 0, None) else {
            return;
        };
        if let Some(time) = images
            .iter()
            .find(|image| image.path == self.reference)
            .and_then(|image| image.time.as_ref())
        {
            self.inputs.known_time = shown_time_text(time.as_str());
        }
        self.fixed = Some(FixedCapture {
            groups: camera_groups(&images),
            images,
            tab_files,
            preview: Some(preview),
            shift: Some(0),
            reference_block: None,
        });
        #[cfg(test)]
        {
            self.plans_made += 1;
        }
    }

    pub fn groups(&self) -> &[CameraShiftGroup] {
        self.fixed.as_ref().map_or(&[], |fixed| &fixed.groups)
    }

    pub fn inputs(&self) -> &CaptureInputs {
        &self.inputs
    }

    pub fn update_inputs(&mut self, inputs: CaptureInputs) -> bool {
        let Some(fixed) = &mut self.fixed else {
            return false;
        };
        if self.inputs == inputs {
            return false;
        }
        self.inputs = inputs;
        let inputs = &self.inputs;
        let plan = |shift, zone| match plan_shift(
            &fixed.images,
            &fixed.tab_files,
            &inputs.unticked,
            shift,
            zone,
        ) {
            ShiftPlan::Ready(plan) => Some(plan),
            ShiftPlan::Reading { .. } => None,
        };
        fixed.reference_block = None;
        fixed.shift = if inputs.use_known_time {
            plan(0, None).and_then(|reference_plan| {
                match known_time_reference(
                    &reference_plan,
                    &self.reference,
                    &fixed.images,
                    &inputs.unticked,
                ) {
                    Ok(current) => known_shift(&parse_known_time(&inputs.known_time)?, current),
                    Err(block) => {
                        fixed.reference_block = Some(block);
                        None
                    }
                }
            })
        } else {
            match inputs
                .shift_fields
                .each_ref()
                .map(|text| parse_shift_field(text))
            {
                [Some(days), Some(hours), Some(minutes), Some(seconds)] => Some(shift_seconds(
                    inputs.backwards,
                    days,
                    hours,
                    minutes,
                    seconds,
                )),
                _ => None,
            }
        };
        fixed.preview = fixed
            .shift
            .and_then(|shift| plan(shift, parse_zone(&inputs.zone).ok()?));
        #[cfg(test)]
        if fixed.preview.is_some() {
            self.plans_made += 1;
        }
        true
    }

    pub fn shift(&self) -> Option<i64> {
        self.fixed.as_ref()?.shift
    }

    pub fn reference_block(&self) -> Option<&KnownTimeBlock> {
        self.fixed.as_ref()?.reference_block.as_ref()
    }

    pub fn preview(&self) -> Option<&ReadyShift> {
        self.fixed.as_ref()?.preview.as_ref()
    }

    pub fn can_apply(&self) -> bool {
        self.preview().is_some_and(ReadyShift::can_apply)
    }

    pub fn apply(&self) -> Option<CaptureApply> {
        let preview = self.preview().filter(|preview| preview.can_apply())?;
        Some(CaptureApply {
            rows: preview
                .rows
                .iter()
                .map(|row| (row.path.clone(), row.change.clone()))
                .collect(),
            left_out: CaptureLeftOut {
                no_time: preview.no_time,
                unsupported: preview.unsupported,
                shared_sidecar: preview.shared_sidecar.clone(),
                out_of_range: preview.out_of_range.clone(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sort::CaptureTime;

    fn image(path: &str, time: &str) -> ShiftImage {
        ShiftImage {
            path: path.into(),
            read: true,
            time: CaptureTime::parse(time),
            make: Some("Nikon".into()),
            model: Some("Z9".into()),
            serial_number: Some("1".into()),
        }
    }

    fn window(images: &[ShiftImage]) -> (CaptureWindow, Vec<PathBuf>) {
        let files: Vec<_> = images.iter().map(|image| image.path.clone()).collect();
        (CaptureWindow::new(files.clone(), files[0].clone()), files)
    }

    fn deliver(window: &mut CaptureWindow, files: &[PathBuf], images: &[ShiftImage]) {
        window.refresh(&files.to_vec(), |path| {
            images.iter().find(|image| image.path == path).cloned()
        });
    }

    #[test]
    fn the_last_read_fixes_the_images_files_and_camera_groups() {
        let first = image("shoot/a.JPG", "2026:12:01 10:00:00");
        let mut last = image("shoot/b.JPG", "");
        last.read = false;
        let gone = image("shoot/gone.JPG", "");
        let (mut window, mut files) = window(&[first.clone(), last.clone(), gone]);
        files.retain(|path| path != Path::new("shoot/gone.JPG"));
        deliver(&mut window, &files, &[first.clone(), last.clone()]);
        assert_eq!(window.reading(), Some((2, 3)));
        assert!(window.groups().is_empty());
        assert!(window.apply().is_none());
        last.read = true;
        last.time = CaptureTime::parse("2026:12:01 11:00:00");
        deliver(&mut window, &files, &[first.clone(), last.clone()]);
        assert_eq!(window.reading(), None);
        assert_eq!(window.preview().unwrap().no_time, 1);
        let groups = window.groups().to_vec();
        let preview = window.preview().unwrap().clone();

        let changed = ShiftImage {
            serial_number: Some("2".into()),
            time: CaptureTime::parse("2026:12:01 12:00:00"),
            ..first.clone()
        };
        deliver(&mut window, std::slice::from_ref(&last.path), &[changed]);
        let fixed = window.fixed.as_ref().unwrap();
        assert_eq!(fixed.tab_files, files);
        assert_eq!(fixed.images[..2], [first, last]);
        assert!(fixed.images[2].read);
        assert!(fixed.images[2].time.is_none());
        assert_eq!(window.groups(), groups);
        assert_eq!(window.preview(), Some(&preview));
        assert_eq!(window.plans_made, 1);
    }

    #[test]
    fn an_unsupported_image_is_waited_for_so_its_camera_is_known() {
        let first = image("a.JPG", "2026:12:01 10:00:00");
        let mut unsupported = ShiftImage {
            read: false,
            make: None,
            model: None,
            ..image("b.PNG", "")
        };
        let (mut window, files) = window(&[first.clone(), unsupported.clone()]);
        deliver(&mut window, &files, &[first.clone(), unsupported.clone()]);
        assert_eq!(window.reading(), Some((1, 2)));
        assert!(window.groups().is_empty());
        unsupported.read = true;
        unsupported.make = first.make.clone();
        unsupported.model = first.model.clone();
        deliver(&mut window, &files, &[first, unsupported]);
        assert_eq!(window.reading(), None);
        assert_eq!(window.groups().len(), 1);
        assert_eq!(window.groups()[0].count, 2);
    }

    #[test]
    fn changes_replan_but_the_same_inputs_keep_the_plan() {
        let first = image("a.JPG", "2026:12:01 10:00:00");
        let other = ShiftImage {
            serial_number: Some("2".into()),
            ..image("b.JPG", "2026:12:01 11:00:00")
        };
        let images = [first, other];
        let (mut window, files) = window(&images);
        deliver(&mut window, &files, &images);
        assert_eq!(window.plans_made, 1);

        let mut inputs = window.inputs().clone();
        inputs.shift_fields[1] = "2".into();
        assert!(window.update_inputs(inputs.clone()));
        assert_eq!(window.plans_made, 2);
        assert_eq!(window.shift(), Some(7200));
        inputs.backwards = true;
        assert!(window.update_inputs(inputs.clone()));
        assert_eq!(window.plans_made, 3);
        assert_eq!(window.shift(), Some(-7200));
        inputs.use_known_time = true;
        assert!(window.update_inputs(inputs.clone()));
        assert_eq!(window.plans_made, 4);
        assert_eq!(window.shift(), Some(0));
        inputs.unticked.push(window.groups()[1].key.clone());
        assert!(window.update_inputs(inputs.clone()));
        assert_eq!(window.plans_made, 5);
        assert_eq!(window.preview().unwrap().rows.len(), 1);
        assert!(!window.update_inputs(inputs));
        assert_eq!(window.plans_made, 5);
    }

    #[test]
    fn known_time_starts_from_the_reference_and_switching_ways_preserves_fields() {
        let images = [image("a.JPG", "2026:12:01 10:00:00")];
        let (mut state, files) = window(&images);
        deliver(&mut state, &files, &images);
        let mut inputs = state.inputs().clone();
        assert_eq!(inputs.known_time, "2026-12-01 10:00:00");
        inputs.use_known_time = true;
        inputs.known_time = "2026-12-01 11:00:00".into();
        inputs.shift_fields[0] = "2".into();
        assert!(state.update_inputs(inputs.clone()));
        assert!(state.can_apply());
        inputs.unticked.push(state.groups()[0].key.clone());
        assert!(state.update_inputs(inputs.clone()));
        assert_eq!(state.reference_block(), Some(&KnownTimeBlock::NotShifted));
        assert!(!state.can_apply());
        assert_eq!(state.inputs().known_time, "2026-12-01 11:00:00");
        inputs.use_known_time = false;
        assert!(state.update_inputs(inputs.clone()));
        assert_eq!(state.shift(), Some(172800));
        assert!(state.reference_block().is_none());
        inputs.use_known_time = true;
        inputs.unticked.clear();
        assert!(state.update_inputs(inputs));
        assert_eq!(state.shift(), Some(3600));

        let without_time = [image("a.JPG", "")];
        let (mut missing, files) = window(&without_time);
        deliver(&mut missing, &files, &without_time);
        let mut inputs = missing.inputs().clone();
        assert!(inputs.known_time.is_empty());
        inputs.use_known_time = true;
        assert!(missing.update_inputs(inputs));
        assert_eq!(missing.reference_block(), Some(&KnownTimeBlock::NoTime));
        assert!(!missing.can_apply());
    }

    #[test]
    fn a_blocked_reference_stops_apply_although_another_image_could_be_shifted() {
        let timed = image("a.JPG", "2026:12:01 10:00:00");
        let other = ShiftImage {
            serial_number: Some("2".into()),
            ..image("b.JPG", "2026:12:01 11:00:00")
        };
        for (reference, untick, block) in [
            (timed, true, KnownTimeBlock::NotShifted),
            (image("a.JPG", ""), false, KnownTimeBlock::NoTime),
        ] {
            let images = [reference, other.clone()];
            let (mut window, files) = window(&images);
            deliver(&mut window, &files, &images);
            assert_eq!(window.groups().len(), 2);
            let mut inputs = window.inputs().clone();
            inputs.shift_fields[1] = "1".into();
            if untick {
                inputs.unticked.push(window.groups()[0].key.clone());
            }
            assert!(window.update_inputs(inputs.clone()));
            assert_eq!(window.apply().unwrap().rows[0].0, Path::new("b.JPG"));

            inputs.use_known_time = true;
            inputs.known_time = "2026-12-01 12:00:00".into();
            assert!(window.update_inputs(inputs));
            assert_eq!(window.reference_block(), Some(&block));
            assert!(!window.can_apply());
            assert!(window.apply().is_none());
        }
    }

    #[test]
    fn only_the_chosen_ways_fields_and_the_zone_stop_apply() {
        let images = [image("a.JPG", "2026:12:01 10:00:00")];
        let (mut window, files) = window(&images);
        deliver(&mut window, &files, &images);
        let good = CaptureInputs {
            shift_fields: [String::new(), "1".into(), String::new(), String::new()],
            known_time: "2026-12-01 12:00:00".into(),
            ..CaptureInputs::default()
        };
        for use_known_time in [false, true] {
            let mut inputs = CaptureInputs {
                use_known_time,
                ..good.clone()
            };
            // An error in the other way's field.
            if use_known_time {
                inputs.shift_fields[0] = "bad".into();
            } else {
                inputs.known_time = "bad".into();
            }
            assert!(window.update_inputs(inputs.clone()));
            let shift = if use_known_time { 7200 } else { 3600 };
            assert!(window.can_apply());
            assert_eq!(window.apply().unwrap().rows[0].1.shift_seconds, shift);

            inputs.zone = "bad".into();
            assert!(window.update_inputs(inputs));
            assert!(!window.can_apply());
            assert!(window.apply().is_none());
        }
    }

    #[test]
    fn apply_uses_each_rows_expected_time_and_preserves_the_exclusions() {
        let images = [
            image("shoot/b.JPG", "2026:12:01 11:00:00"),
            image("shoot/a.JPG", "2026:12:01 10:00:00"),
            image("shoot/shared.ARW", "2026:12:01 10:00:00"),
            image("shoot/missing.JPG", ""),
            image("shoot/future.JPG", "9999:12:31 23:59:59"),
            image("shoot/unsupported.PNG", ""),
        ];
        let (mut window, mut files) = window(&images);
        files.push("shoot/shared.NEF".into());
        deliver(&mut window, &files, &images);
        assert!(window.preview().unwrap().nothing_to_change);
        assert!(window.apply().is_none());
        let mut inputs = window.inputs().clone();
        inputs.shift_fields[3] = "1".into();
        inputs.zone = "+02:00".into();
        assert!(window.update_inputs(inputs.clone()));
        let result = window.apply().unwrap();
        assert_eq!(
            result.rows,
            images[..2]
                .iter()
                .map(|image| (
                    image.path.clone(),
                    CaptureTimeChange {
                        expected: image.time.as_ref().unwrap().as_str().into(),
                        shift_seconds: 1,
                        zone_minutes: Some(120),
                    },
                ))
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            result.left_out,
            CaptureLeftOut {
                no_time: 1,
                unsupported: 1,
                shared_sidecar: vec!["shoot/shared.ARW".into()],
                out_of_range: vec!["shoot/future.JPG".into()],
            }
        );
        inputs.zone = "bad".into();
        assert!(window.update_inputs(inputs.clone()));
        assert!(window.apply().is_none());
        inputs.zone.clear();
        inputs.shift_fields[3] = "bad".into();
        assert!(window.update_inputs(inputs.clone()));
        assert!(window.apply().is_none());
        inputs.use_known_time = true;
        inputs.known_time = "bad".into();
        assert!(window.update_inputs(inputs));
        assert!(window.apply().is_none());
    }
}
