//! The preview's focus point reads and their placement on the drawn image (ADR 0027 W9a).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rawstride_metadata::{FocusPoint, RequestId, SubmitError, reads_focus_point};
use rawstride_viewcore::ImageSize;

use crate::inspector::{INSPECTOR_POLL_INTERVAL, INSPECTOR_READ_DELAY};

const KEPT: usize = 32;
const MAX_IN_FLIGHT: usize = 2;

/// What is known of one image's focus point (ADR 0027 W9, T368).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusAnswer {
    /// The camera's point, from T365's read.
    Point(FocusPoint),
    /// The file has none or its format does not support the read.
    NoPoint,
    /// The read failed or the worker stopped.
    Failed,
}

#[derive(Debug)]
struct KeptAnswer {
    path: PathBuf,
    answer: FocusAnswer,
    /// A failed read can be tried again after leaving the image.
    retry_on_return: bool,
}

#[derive(Debug, Default)]
pub(crate) struct FocusPoints {
    answers: VecDeque<KeptAnswer>,
    paths: Vec<PathBuf>,
    waiting: Vec<(PathBuf, Instant)>,
    in_flight: Vec<(RequestId, PathBuf)>,
    arrived: bool,
}

impl FocusPoints {
    pub(crate) fn answer(&self, path: &Path) -> Option<FocusAnswer> {
        self.answers
            .iter()
            .find(|entry| entry.path == path)
            .map(|entry| entry.answer)
    }

    pub(crate) fn request(
        &mut self,
        paths: &[&Path],
        now: Instant,
        mut send: impl FnMut(PathBuf) -> Result<RequestId, SubmitError>,
    ) -> Option<Duration> {
        let paths_changed = !self
            .paths
            .iter()
            .map(PathBuf::as_path)
            .eq(paths.iter().copied());
        if paths_changed {
            self.paths = paths.iter().map(|path| path.to_path_buf()).collect();
            self.waiting
                .retain(|(path, _)| paths.contains(&path.as_path()));
        }
        // An in-flight read can fail after its path has already left the preview.
        if paths_changed || self.arrived {
            self.answers
                .retain(|entry| !entry.retry_on_return || paths.contains(&entry.path.as_path()));
        }

        let mut wait = None;
        for &path in paths {
            if self.answer(path).is_some() || self.in_flight.iter().any(|(_, p)| p == path) {
                continue;
            }
            if !reads_focus_point(path) {
                self.keep(path.to_path_buf(), FocusAnswer::NoPoint, false);
                continue;
            }

            let since = match self.waiting.iter().find(|(p, _)| p == path) {
                Some((_, since)) => *since,
                None => {
                    self.waiting.push((path.to_path_buf(), now));
                    now
                }
            };
            let delay = INSPECTOR_READ_DELAY.saturating_sub(now.saturating_duration_since(since));
            if !delay.is_zero() {
                wait = earlier(wait, delay);
                continue;
            }
            if self.in_flight.len() == MAX_IN_FLIGHT {
                continue;
            }
            match send(path.to_path_buf()) {
                Ok(id) => self.in_flight.push((id, path.to_path_buf())),
                Err(SubmitError::QueueFull) => {
                    wait = earlier(wait, INSPECTOR_POLL_INTERVAL);
                    continue;
                }
                Err(SubmitError::Stopped) => {
                    self.keep(path.to_path_buf(), FocusAnswer::Failed, false)
                }
            }
            self.waiting.retain(|(p, _)| p != path);
        }

        if std::mem::take(&mut self.arrived) {
            Some(Duration::ZERO)
        } else if self.in_flight.is_empty() {
            wait
        } else {
            earlier(wait, INSPECTOR_POLL_INTERVAL)
        }
    }

    pub(crate) fn answered(&mut self, id: RequestId, result: Result<Option<FocusPoint>, String>) {
        let Some(index) = self
            .in_flight
            .iter()
            .position(|(pending, _)| *pending == id)
        else {
            return;
        };
        let (_, path) = self.in_flight.swap_remove(index);
        match result {
            Ok(Some(point)) => self.keep(path, FocusAnswer::Point(point), false),
            Ok(None) => self.keep(path, FocusAnswer::NoPoint, false),
            Err(_) => self.keep(path, FocusAnswer::Failed, true),
        }
    }

    pub(crate) fn fail_in_flight(&mut self) {
        for (_, path) in std::mem::take(&mut self.in_flight) {
            self.keep(path, FocusAnswer::Failed, false);
        }
    }

    fn keep(&mut self, path: PathBuf, answer: FocusAnswer, retry_on_return: bool) {
        self.answers.push_back(KeptAnswer {
            path,
            answer,
            retry_on_return,
        });
        if self.answers.len() > KEPT
            && let Some(index) = self
                .answers
                .iter()
                .position(|entry| !self.paths.contains(&entry.path))
        {
            self.answers.remove(index);
        }
        self.arrived = true;
    }
}

fn earlier(wait: Option<Duration>, next: Duration) -> Option<Duration> {
    Some(wait.map_or(next, |wait| wait.min(next)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FocusShape {
    /// The camera's frame, in screen points.
    Frame(egui::Rect),
    /// The centre of a point without a size, in screen points; a square of a fixed size on
    /// the screen is drawn there (W9-Q4, changed 2026-11-29).
    Spot(egui::Pos2),
}

pub(crate) fn focus_shape(
    point: &FocusPoint,
    size: ImageSize,
    image_uv: [[f32; 2]; 4],
    dest: egui::Rect,
) -> Option<FocusShape> {
    let [w, h] = point.image.map(f64::from);
    if w == 0.0 || h == 0.0 || size.w == 0 || size.h == 0 {
        return None;
    }
    let image_ratio = f64::from(size.w) / f64::from(size.h);
    if (w / h / image_ratio - 1.0).abs() > 0.01 {
        return None;
    }

    let [[left, top], [right_u, right_v], _, [down_u, down_v]] =
        image_uv.map(|uv| uv.map(f64::from));
    let across = [right_u - left, right_v - top];
    let down = [down_u - left, down_v - top];
    let determinant = across[0] * down[1] - across[1] * down[0];
    if determinant.abs() < 1e-9 {
        return None;
    }
    let screen = |u: f64, v: f64| {
        let u = u - left;
        let v = v - top;
        let s = (u * down[1] - v * down[0]) / determinant;
        let t = (across[0] * v - across[1] * u) / determinant;
        dest.min + egui::vec2(s as f32 * dest.width(), t as f32 * dest.height())
    };
    let [x, y] = point.at.map(f64::from);
    let (u, v) = (x / w, y / h);
    Some(match point.size {
        Some([frame_w, frame_h]) => {
            let du = f64::from(frame_w) / (2.0 * w);
            let dv = f64::from(frame_h) / (2.0 * h);
            FocusShape::Frame(egui::Rect::from_two_pos(
                screen(u - du, v - dv),
                screen(u + du, v + dv),
            ))
        }
        None => FocusShape::Spot(screen(u, v)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINT: FocusPoint = FocusPoint {
        image: [8640, 5760],
        at: [4698, 2460],
        size: Some([513, 516]),
    };
    const SIZE: ImageSize = ImageSize {
        w: 8640,
        h: 5760,
        flip: 0,
    };
    const WHOLE: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    #[derive(Default)]
    struct Reads {
        paths: Vec<PathBuf>,
        responses: VecDeque<Result<RequestId, SubmitError>>,
    }

    impl Reads {
        fn send(&mut self, path: PathBuf) -> Result<RequestId, SubmitError> {
            self.paths.push(path);
            self.responses
                .pop_front()
                .expect("unexpected focus point read")
        }
    }

    #[test]
    fn an_unsupported_file_has_no_point_without_a_read() {
        let mut cache = FocusPoints::default();
        let mut reads = Reads::default();
        let now = Instant::now();
        let raw = Path::new("image.RW2");
        assert_eq!(
            cache.request(&[raw], now, |p| reads.send(p)),
            Some(Duration::ZERO)
        );
        assert_eq!(cache.answer(raw), Some(FocusAnswer::NoPoint));
        assert_eq!(cache.request(&[raw], now, |p| reads.send(p)), None);
        assert!(reads.paths.is_empty());
    }

    #[test]
    fn reads_after_200_ms_and_only_once_for_a_shown_image() {
        let mut cache = FocusPoints::default();
        let mut reads = Reads {
            responses: VecDeque::from([Ok(42)]),
            ..Reads::default()
        };
        let t0 = Instant::now();
        let image = Path::new("image.ARW");
        assert_eq!(
            cache.request(&[image], t0, |p| reads.send(p)),
            Some(Duration::from_millis(200))
        );
        assert_eq!(
            cache.request(&[image], t0 + Duration::from_millis(199), |p| reads.send(p)),
            Some(Duration::from_millis(1))
        );
        assert!(reads.paths.is_empty());

        let due = t0 + Duration::from_millis(200);
        assert_eq!(
            cache.request(&[image], due, |p| reads.send(p)),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        assert_eq!(cache.answer(image), None);
        cache.answered(99, Ok(None));
        assert_eq!(cache.answer(image), None);
        assert_eq!(
            cache.request(&[image], due, |p| reads.send(p)),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        cache.answered(42, Ok(Some(POINT)));
        assert_eq!(cache.answer(image), Some(FocusAnswer::Point(POINT)));
        assert_eq!(
            cache.request(&[image], due, |p| reads.send(p)),
            Some(Duration::ZERO)
        );
        assert_eq!(cache.request(&[image], due, |p| reads.send(p)), None);
        assert_eq!(reads.paths, [image]);
    }

    #[test]
    fn browsing_forgets_images_before_the_delay() {
        let mut cache = FocusPoints::default();
        let mut reads = Reads::default();
        let t0 = Instant::now();
        let first = Path::new("first.arw");
        let second = Path::new("second.arw");
        cache.request(&[first], t0, |p| reads.send(p));
        let t1 = t0 + Duration::from_millis(199);
        assert_eq!(
            cache.request(&[second], t1, |p| reads.send(p)),
            Some(INSPECTOR_READ_DELAY)
        );
        assert_eq!(
            cache.request(&[first], t1 + Duration::from_millis(1), |p| reads.send(p)),
            Some(INSPECTOR_READ_DELAY)
        );
        assert!(reads.paths.is_empty());
    }

    #[test]
    fn two_reads_in_flight_hold_the_next_read_until_one_answers() {
        let mut cache = FocusPoints::default();
        let mut reads = Reads {
            responses: VecDeque::from([Ok(1), Ok(2), Ok(3)]),
            ..Reads::default()
        };
        let t0 = Instant::now();
        let first = Path::new("first.arw");
        let second = Path::new("second.arw");
        let third = Path::new("third.arw");
        let due = t0 + INSPECTOR_READ_DELAY;
        cache.request(&[first, second], t0, |p| reads.send(p));
        cache.request(&[first, second], due, |p| reads.send(p));
        assert_eq!(
            cache.request(&[third], due, |p| reads.send(p)),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        let later = due + INSPECTOR_READ_DELAY;
        assert_eq!(
            cache.request(&[third], later, |p| reads.send(p)),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        assert_eq!(reads.paths, [first, second]);

        cache.answered(2, Ok(None));
        assert_eq!(cache.answer(second), Some(FocusAnswer::NoPoint));
        assert_eq!(cache.answer(third), None);
        assert_eq!(
            cache.request(&[third], later, |p| reads.send(p)),
            Some(Duration::ZERO)
        );
        assert_eq!(reads.paths, [first, second, third]);
        assert_eq!(
            cache.request(&[third], later, |p| reads.send(p)),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        cache.answered(3, Ok(Some(POINT)));
        cache.answered(1, Ok(None));
        assert_eq!(
            cache.request(&[third], later, |p| reads.send(p)),
            Some(Duration::ZERO)
        );
        assert_eq!(cache.request(&[third], later, |p| reads.send(p)), None);
    }

    #[test]
    fn full_queue_retries_and_stopped_worker_failure_survives_leaving() {
        let mut cache = FocusPoints::default();
        let mut reads = Reads {
            responses: VecDeque::from([Err(SubmitError::QueueFull), Err(SubmitError::Stopped)]),
            ..Reads::default()
        };
        let t0 = Instant::now();
        let image = Path::new("image.arw");
        cache.request(&[image], t0, |p| reads.send(p));
        let due = t0 + INSPECTOR_READ_DELAY;
        assert_eq!(
            cache.request(&[image], due, |p| reads.send(p)),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        assert_eq!(cache.answer(image), None);
        assert_eq!(
            cache.request(&[image], due, |p| reads.send(p)),
            Some(Duration::ZERO)
        );
        assert_eq!(cache.answer(image), Some(FocusAnswer::Failed));
        assert_eq!(cache.request(&[], due, |p| reads.send(p)), None);
        assert_eq!(cache.answer(image), Some(FocusAnswer::Failed));
        assert_eq!(cache.request(&[image], due, |p| reads.send(p)), None);
        assert_eq!(reads.paths, [image, image]);
    }

    #[test]
    fn failed_read_is_retried_after_leaving_the_image() {
        let mut cache = FocusPoints::default();
        let mut reads = Reads {
            responses: VecDeque::from([Ok(1), Ok(2)]),
            ..Reads::default()
        };
        let t0 = Instant::now();
        let image = Path::new("image.arw");
        cache.request(&[image], t0, |p| reads.send(p));
        let due = t0 + INSPECTOR_READ_DELAY;
        cache.request(&[image], due, |p| reads.send(p));
        cache.answered(1, Err("read failed".to_owned()));
        assert_eq!(cache.answer(image), Some(FocusAnswer::Failed));
        assert_eq!(
            cache.request(&[image], due, |p| reads.send(p)),
            Some(Duration::ZERO)
        );
        assert_eq!(cache.request(&[image], due, |p| reads.send(p)), None);
        assert_eq!(cache.request(&[], due, |p| reads.send(p)), None);
        assert_eq!(cache.answer(image), None);
        assert_eq!(
            cache.request(&[image], due, |p| reads.send(p)),
            Some(INSPECTOR_READ_DELAY)
        );
        cache.request(&[image], due + INSPECTOR_READ_DELAY, |p| reads.send(p));
        assert_eq!(reads.paths, [image, image]);
    }

    #[test]
    fn the_33rd_answer_evicts_the_oldest_answer_outside_the_preview() {
        let mut cache = FocusPoints::default();
        let t0 = Instant::now();
        let images: Vec<_> = (0..=KEPT)
            .map(|i| PathBuf::from(format!("{i}.RW2")))
            .collect();
        for image in &images[..KEPT] {
            cache.request(&[image], t0, |_| unreachable!("RW2 needs no read"));
        }
        for image in &images[..KEPT] {
            assert_eq!(cache.answer(image), Some(FocusAnswer::NoPoint));
        }
        cache.request(&[&images[0], &images[KEPT]], t0, |_| {
            unreachable!("RW2 needs no read")
        });
        assert_eq!(cache.answer(&images[0]), Some(FocusAnswer::NoPoint));
        assert_eq!(cache.answer(&images[1]), None);
        for image in &images[2..] {
            assert_eq!(cache.answer(image), Some(FocusAnswer::NoPoint));
        }
    }

    #[test]
    fn failing_in_flight_reads_leaves_existing_answers_and_waiting_paths_alone() {
        let mut cache = FocusPoints::default();
        let mut reads = Reads {
            responses: VecDeque::from([Ok(1)]),
            ..Reads::default()
        };
        let t0 = Instant::now();
        let answered = Path::new("answered.RW2");
        let in_flight = Path::new("in-flight.arw");
        let waiting = Path::new("waiting.arw");
        cache.request(&[answered, in_flight], t0, |p| reads.send(p));
        let due = t0 + INSPECTOR_READ_DELAY;
        cache.request(&[waiting, in_flight], due, |p| reads.send(p));
        cache.fail_in_flight();
        assert_eq!(cache.answer(answered), Some(FocusAnswer::NoPoint));
        assert_eq!(cache.answer(in_flight), Some(FocusAnswer::Failed));
        assert_eq!(cache.answer(waiting), None);
        assert_eq!(
            cache.request(&[waiting], due, |p| reads.send(p)),
            Some(Duration::ZERO)
        );
        cache.fail_in_flight();
        assert_eq!(
            cache.request(&[waiting], due, |p| reads.send(p)),
            Some(INSPECTOR_READ_DELAY)
        );
        assert_eq!(cache.request(&[], due, |p| reads.send(p)), None);
        assert_eq!(cache.answer(in_flight), Some(FocusAnswer::Failed));
    }

    fn dest(width: f32, height: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))
    }

    fn close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() <= 0.01, "{actual} vs {expected}");
    }

    #[test]
    fn focus_frame_uses_the_size_from_the_camera() {
        let Some(FocusShape::Frame(frame)) = focus_shape(&POINT, SIZE, WHOLE, dest(600.0, 400.0))
        else {
            panic!("expected a focus frame");
        };
        // Centre: 4698 / 8640 × 600 = 326.25, 2460 / 5760 × 400 ≈ 170.83.
        // Size: 513 / 8640 × 600 = 35.625, 516 / 5760 × 400 ≈ 35.83.
        close(frame.center().x, 326.25);
        close(frame.center().y, 170.83);
        close(frame.width(), 35.625);
        close(frame.height(), 35.83);
    }

    #[test]
    fn focus_point_without_a_size_is_a_spot_at_the_same_centre() {
        let point = FocusPoint {
            size: None,
            ..POINT
        };
        let Some(FocusShape::Spot(centre)) = focus_shape(&point, SIZE, WHOLE, dest(600.0, 400.0))
        else {
            panic!("expected a focus spot");
        };
        // 4698 / 8640 × 600 = 326.25, 2460 / 5760 × 400 ≈ 170.83.
        close(centre.x, 326.25);
        close(centre.y, 170.83);
    }

    #[test]
    fn focus_spot_follows_a_turned_image() {
        let point = FocusPoint {
            image: [9504, 6336],
            at: [5197, 3168],
            size: None,
        };
        let size = ImageSize {
            w: 9504,
            h: 6336,
            flip: 6,
        };
        let uv = [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        let Some(FocusShape::Spot(centre)) = focus_shape(&point, size, uv, dest(400.0, 600.0))
        else {
            panic!("expected a focus spot");
        };
        // s = 1 − 3168 / 6336 = 0.5, t = 5197 / 9504; hence (200.00, 328.09).
        close(centre.x, 200.0);
        close(centre.y, 328.09);
    }

    #[test]
    fn focus_spot_can_map_outside_the_zoomed_destination() {
        let point = FocusPoint {
            at: [864, 2880],
            size: None,
            ..POINT
        };
        let uv = [[0.25, 0.25], [0.75, 0.25], [0.75, 0.75], [0.25, 0.75]];
        let area = dest(600.0, 400.0).translate(egui::vec2(20.0, 30.0));
        let Some(FocusShape::Spot(centre)) = focus_shape(&point, SIZE, uv, area) else {
            panic!("expected a focus spot");
        };
        // s = (0.1 − 0.25) / 0.5 = −0.3 and t = (0.5 − 0.25) / 0.5 = 0.5.
        // With this destination's origin, x = 20 − 180 and y = 30 + 200.
        close(centre.x, -160.0);
        close(centre.y, 230.0);
        assert!(centre.x < area.min.x);
    }

    #[test]
    fn focus_shape_requires_a_matching_image_ratio_within_one_percent() {
        let area = dest(600.0, 400.0);
        // 6000 / 4000 = 8640 / 5760 = 1.5; 4000 / 4000 = 1.0.
        let same_ratio = ImageSize {
            w: 6000,
            h: 4000,
            ..SIZE
        };
        assert!(focus_shape(&POINT, same_ratio, WHOLE, area).is_some());
        assert!(
            focus_shape(
                &POINT,
                ImageSize {
                    w: 4000,
                    ..same_ratio
                },
                WHOLE,
                area
            )
            .is_none()
        );

        // 8640 / 8718 − 1 ≈ −0.89%; 8640 / 8736 − 1 ≈ −1.10%.
        assert!(focus_shape(&POINT, ImageSize { w: 8718, ..SIZE }, WHOLE, area).is_some());
        assert!(focus_shape(&POINT, ImageSize { w: 8736, ..SIZE }, WHOLE, area).is_none());
    }

    #[test]
    fn focus_shape_rejects_zero_dimensions_and_singular_uvs() {
        let area = dest(600.0, 400.0);
        // A zero dimension gives a zero or undefined ratio, and coincident UVs give determinant 0.
        for image in [[0, 5760], [8640, 0]] {
            assert!(focus_shape(&FocusPoint { image, ..POINT }, SIZE, WHOLE, area).is_none());
        }
        for size in [ImageSize { w: 0, ..SIZE }, ImageSize { h: 0, ..SIZE }] {
            assert!(focus_shape(&POINT, size, WHOLE, area).is_none());
        }
        assert!(focus_shape(&POINT, SIZE, [[0.0, 0.0]; 4], area).is_none());
    }
}
