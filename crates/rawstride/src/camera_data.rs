//! Delayed reads and filtering of All Camera Data (ADR 0023 A2).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rawstride::{FileStamp, file_stamp};
use rawstride_metadata::{CameraData, RequestId, SubmitError};

use crate::camera_data_text::{camera_copy_line, camera_group_heading, camera_value_text};
use crate::inspector::{INSPECTOR_POLL_INTERVAL, INSPECTOR_READ_DELAY};
use crate::metadata::submit_error;

const KEPT_ANSWERS: usize = 64;

/// The search, collapsed groups and last answer's height for one All Camera Data section.
#[derive(Debug, Default)]
pub(crate) struct CameraDataView {
    pub search: String,
    pub last_height: Option<f32>,
    collapsed: Vec<String>,
}

impl CameraDataView {
    pub(crate) fn is_collapsed(&self, group: &str) -> bool {
        self.collapsed.iter().any(|name| name == group)
    }

    pub(crate) fn toggle(&mut self, group: &str) {
        if let Some(index) = self.collapsed.iter().position(|name| name == group) {
            self.collapsed.remove(index);
        } else {
            self.collapsed.push(group.to_owned());
        }
    }
}

pub(crate) struct ShownRow {
    pub name: String,
    pub value: String,
}

pub(crate) struct ShownGroup {
    pub name: String,
    pub heading: String,
    pub rows: Vec<ShownRow>,
}

pub(crate) fn shown_groups(data: &CameraData, search: &str) -> Vec<ShownGroup> {
    let search = search.trim().to_lowercase();
    data.groups
        .iter()
        .filter_map(|group| {
            let rows: Vec<_> = group
                .tags
                .iter()
                .filter_map(|tag| {
                    let value = camera_value_text(&tag.value);
                    (search.is_empty()
                        || tag.name.to_lowercase().contains(&search)
                        || value.to_lowercase().contains(&search))
                    .then(|| ShownRow {
                        name: tag.name.clone(),
                        value,
                    })
                })
                .collect();
            (!rows.is_empty()).then(|| ShownGroup {
                name: group.name.clone(),
                heading: camera_group_heading(&group.name, rows.len()),
                rows,
            })
        })
        .collect()
}

pub(crate) fn copy_text(groups: &[ShownGroup]) -> String {
    groups
        .iter()
        .flat_map(|group| {
            group
                .rows
                .iter()
                .map(|row| camera_copy_line(&group.name, &row.name, &row.value))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What is known of one image's camera data (ADR 0023 A2).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CameraAnswer {
    Read(Arc<CameraData>),
    Failed(String),
}

#[derive(Debug)]
struct KeptAnswer {
    path: PathBuf,
    answer: CameraAnswer,
    stamp: Option<FileStamp>,
    retry_on_return: bool,
    /// RawStride wrote to this file, so the old answer stays visible during the refresh.
    written: bool,
}

#[derive(Debug)]
struct PendingRead {
    id: RequestId,
    path: PathBuf,
    stamp: Option<FileStamp>,
    written: bool,
    discard: bool,
}

#[derive(Debug, Default)]
pub(crate) struct CameraDataCache {
    answers: VecDeque<KeptAnswer>,
    paths: Vec<PathBuf>,
    waiting: Vec<(PathBuf, Instant)>,
    in_flight: Option<PendingRead>,
    arrived: bool,
}

impl CameraDataCache {
    pub(crate) fn answer(&self, path: &Path) -> Option<&CameraAnswer> {
        self.answers
            .iter()
            .find(|entry| entry.path == path)
            .map(|entry| &entry.answer)
    }

    pub(crate) fn request(
        &mut self,
        paths: &[&Path],
        now: Instant,
        mut send: impl FnMut(PathBuf) -> Result<RequestId, SubmitError>,
    ) -> Option<Duration> {
        if !self
            .paths
            .iter()
            .map(PathBuf::as_path)
            .eq(paths.iter().copied())
        {
            self.answers.retain(|entry| {
                let path = entry.path.as_path();
                entry.written
                    || !paths.contains(&path)
                    || self.paths.contains(&entry.path)
                    || (!entry.retry_on_return && entry.stamp == file_stamp(path))
            });
            self.paths = paths.iter().map(|path| path.to_path_buf()).collect();
            self.waiting
                .retain(|(path, _)| paths.contains(&path.as_path()));
        }

        for &path in paths {
            let due = match self.in_flight.as_ref() {
                Some(read) if read.path == path && !read.discard => read.written,
                _ => self
                    .answers
                    .iter()
                    .all(|entry| entry.path != path || entry.written),
            };
            if due && !self.waiting.iter().any(|(waiting, _)| waiting == path) {
                self.waiting.push((path.to_path_buf(), now));
            }
        }

        let remaining =
            |since| INSPECTOR_READ_DELAY.saturating_sub(now.saturating_duration_since(since));
        let mut poll = self.in_flight.is_some();
        if !poll {
            for &path in paths {
                if !self
                    .waiting
                    .iter()
                    .any(|(waiting, since)| waiting == path && remaining(*since).is_zero())
                {
                    continue;
                }
                let stamp = file_stamp(path);
                match send(path.to_path_buf()) {
                    Ok(id) => {
                        self.in_flight = Some(PendingRead {
                            id,
                            path: path.to_path_buf(),
                            stamp,
                            written: false,
                            discard: false,
                        });
                        self.waiting.retain(|(waiting, _)| waiting != path);
                        poll = true;
                        break;
                    }
                    Err(SubmitError::QueueFull) => {
                        poll = true;
                        break;
                    }
                    Err(SubmitError::Stopped) => {
                        self.waiting.retain(|(waiting, _)| waiting != path);
                        self.keep(KeptAnswer {
                            path: path.to_path_buf(),
                            answer: CameraAnswer::Failed(submit_error(SubmitError::Stopped)),
                            stamp,
                            retry_on_return: false,
                            written: false,
                        });
                    }
                }
            }
        }

        if std::mem::take(&mut self.arrived) {
            Some(Duration::ZERO)
        } else if poll {
            Some(INSPECTOR_POLL_INTERVAL)
        } else {
            self.waiting
                .iter()
                .map(|(_, since)| remaining(*since))
                .min()
        }
    }

    pub(crate) fn answered(&mut self, id: RequestId, result: Result<CameraData, String>) {
        if self.in_flight.as_ref().is_none_or(|read| read.id != id) {
            return;
        }
        if let Some(read) = self.in_flight.take()
            && !read.discard
        {
            let retry_on_return = result.is_err();
            let answer = match result {
                Ok(data) => CameraAnswer::Read(Arc::new(data)),
                Err(reason) => CameraAnswer::Failed(reason),
            };
            self.keep(KeptAnswer {
                path: read.path,
                answer,
                stamp: read.stamp,
                retry_on_return,
                written: read.written,
            });
        }
    }

    pub(crate) fn fail_in_flight(&mut self, reason: &str) {
        if let Some(read) = self.in_flight.take()
            && !read.discard
        {
            self.waiting.retain(|(path, _)| *path != read.path);
            self.keep(KeptAnswer {
                path: read.path,
                answer: CameraAnswer::Failed(reason.to_owned()),
                stamp: read.stamp,
                retry_on_return: false,
                written: false,
            });
        }
    }

    pub(crate) fn written(&mut self, path: &Path) {
        if let Some(entry) = self.answers.iter_mut().find(|entry| entry.path == path) {
            entry.written = true;
        }
        if let Some(read) = &mut self.in_flight
            && read.path == path
            && !read.discard
        {
            read.written = true;
        }
        self.waiting.retain(|(waiting, _)| waiting != path);
    }

    pub(crate) fn folder_loaded(&mut self, files: &[PathBuf], reload: bool) {
        if reload
            || !files.iter().any(|path| {
                self.paths.contains(path) || self.answers.iter().any(|entry| entry.path == *path)
            })
        {
            self.answers.clear();
            self.waiting.clear();
            self.paths.clear();
            self.arrived = false;
            if let Some(read) = &mut self.in_flight {
                read.discard = true;
            }
        }
    }

    pub(crate) fn forget(&mut self, keep: impl Fn(&Path) -> bool) {
        self.answers.retain(|entry| keep(&entry.path));
        self.waiting.retain(|(path, _)| keep(path));
        self.paths.retain(|path| keep(path));
        if let Some(read) = &mut self.in_flight
            && !keep(&read.path)
        {
            read.discard = true;
        }
    }

    fn keep(&mut self, entry: KeptAnswer) {
        self.answers.retain(|kept| kept.path != entry.path);
        self.answers.push_back(entry);
        if self.answers.len() > KEPT_ANSWERS {
            let oldest_hidden = self
                .answers
                .iter()
                .position(|kept| !self.paths.contains(&kept.path));
            self.answers.remove(oldest_hidden.unwrap_or(0));
        }
        self.arrived = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rawstride_metadata::{CameraGroup, CameraTag, CameraValue};

    const DELAY: Duration = INSPECTOR_READ_DELAY;
    const POLL: Duration = INSPECTOR_POLL_INTERVAL;

    fn tag(name: &str, value: &str) -> CameraTag {
        CameraTag {
            name: name.into(),
            value: CameraValue::Text(value.into()),
        }
    }

    fn example_data() -> CameraData {
        CameraData {
            groups: vec![
                CameraGroup {
                    name: "Sony".into(),
                    tags: vec![tag("FocusMode", "af-c"), tag("ShutterSpeed", "1/250")],
                },
                CameraGroup {
                    name: "Exif".into(),
                    tags: vec![
                        tag("Subject", "Focus Area"),
                        CameraTag {
                            name: "Flags".into(),
                            value: CameraValue::List(vec!["derived".into(), "saved".into()]),
                        },
                    ],
                },
            ],
        }
    }

    #[test]
    fn camera_data_views_keep_search_and_collapsed_group_names_independently() {
        let mut inspector = CameraDataView::default();
        let mut preview = CameraDataView::default();
        let data = example_data();
        assert!(inspector.search.is_empty());
        assert!(preview.search.is_empty());
        for group in &data.groups {
            assert!(!inspector.is_collapsed(&group.name));
            assert!(!preview.is_collapsed(&group.name));
        }

        inspector.search = "focus".into();
        inspector.toggle("Sony");
        assert!(inspector.is_collapsed("Sony"));
        assert!(!inspector.is_collapsed("Exif"));
        assert!(preview.search.is_empty());
        assert!(!preview.is_collapsed("Sony"));

        let next = CameraData {
            groups: vec![CameraGroup {
                name: "Sony".into(),
                tags: vec![tag("FocusMode", "manual")],
            }],
        };
        let groups = shown_groups(&next, &inspector.search);
        assert_eq!(groups.len(), 1);
        assert!(inspector.is_collapsed(&groups[0].name));
        assert_eq!(inspector.search, "focus");

        preview.toggle("Exif");
        inspector.toggle("Sony");
        assert!(!inspector.is_collapsed("Sony"));
        assert!(!inspector.is_collapsed("Exif"));
        assert!(preview.is_collapsed("Exif"));
    }

    #[test]
    fn blank_search_and_copy_preserve_all_rows_in_order() {
        let data = example_data();
        for search in ["", " \t "] {
            let groups = shown_groups(&data, search);
            assert_eq!(
                groups
                    .iter()
                    .map(|g| g.heading.as_str())
                    .collect::<Vec<_>>(),
                ["Sony (2)", "Exif (2)"]
            );
            assert_eq!(
                copy_text(&groups),
                "Sony FocusMode: af-c\nSony ShutterSpeed: 1/250\nExif Subject: Focus Area\nExif Flags: derived, saved"
            );
        }
    }

    #[test]
    fn search_matches_names_and_formatted_values_without_regard_to_case() {
        let data = example_data();
        let groups = shown_groups(&data, " focus ");
        assert_eq!(
            groups
                .iter()
                .map(|g| g.heading.as_str())
                .collect::<Vec<_>>(),
            ["Sony (1)", "Exif (1)"]
        );
        assert_eq!(
            copy_text(&groups),
            "Sony FocusMode: af-c\nExif Subject: Focus Area"
        );
        assert_eq!(
            copy_text(&shown_groups(&data, "AF-C")),
            "Sony FocusMode: af-c"
        );
        assert_eq!(
            copy_text(&shown_groups(&data, "derived, SAVED")),
            "Exif Flags: derived, saved"
        );
        assert!(shown_groups(&data, "Sony").is_empty());
        assert!(shown_groups(&data, "unknown").is_empty());
    }

    #[test]
    fn copy_replaces_each_line_break_with_one_space() {
        assert_eq!(
            camera_copy_line("Exif", "Comment", "one\ntwo\r\nthree\rfour"),
            "Exif Comment: one two three four"
        );
    }

    #[derive(Default)]
    struct Reads {
        requests: Vec<PathBuf>,
        responses: VecDeque<Result<RequestId, SubmitError>>,
    }

    impl Reads {
        fn request(
            &mut self,
            cache: &mut CameraDataCache,
            paths: &[&Path],
            now: Instant,
        ) -> Option<Duration> {
            cache.request(paths, now, |path| {
                self.requests.push(path);
                self.responses
                    .pop_front()
                    .unwrap_or(Ok(self.requests.len() as RequestId))
            })
        }
    }

    fn read_now(cache: &mut CameraDataCache, reads: &mut Reads, path: &Path, now: Instant) {
        reads.request(cache, &[path], now);
        reads.request(cache, &[path], now + DELAY);
    }

    #[test]
    fn requests_wait_and_send_one_at_a_time_in_order() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let (a, b) = (Path::new("first.jpg"), Path::new("second.jpg"));
        let paths = [a, a, b];
        let now = Instant::now();
        let one_ms = Duration::from_millis(1);
        assert_eq!(reads.request(&mut cache, &paths, now), Some(DELAY));
        assert_eq!(
            reads.request(&mut cache, &paths, now + DELAY - one_ms),
            Some(one_ms)
        );
        assert!(reads.requests.is_empty());
        assert_eq!(reads.request(&mut cache, &paths, now + DELAY), Some(POLL));
        cache.answered(99, Ok(CameraData::default()));
        assert!(cache.answer(a).is_none());
        assert_eq!(
            reads.request(&mut cache, &paths, now + DELAY + POLL),
            Some(POLL)
        );
        assert_eq!(reads.requests, [a]);
        cache.answered(1, Ok(CameraData::default()));
        assert_eq!(
            reads.request(&mut cache, &paths, now + DELAY + POLL),
            Some(Duration::ZERO)
        );
        assert_eq!(reads.requests, [a, b]);
        cache.answered(2, Ok(CameraData::default()));
        reads.request(&mut cache, &paths, now + DELAY + POLL);
        assert_eq!(reads.request(&mut cache, &paths, now + DELAY + POLL), None);
        assert_eq!(reads.requests, [a, b]);
    }

    #[test]
    fn shortest_wait_wins_and_leaving_cancels_a_wait() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let (a, b) = (Path::new("first.jpg"), Path::new("second.jpg"));
        let now = Instant::now();
        reads.request(&mut cache, &[a], now);
        assert_eq!(
            reads.request(&mut cache, &[b, a], now + DELAY / 2),
            Some(DELAY / 2)
        );
        assert_eq!(
            reads.request(&mut cache, &[b], now + DELAY),
            Some(DELAY / 2)
        );
        assert!(reads.requests.is_empty());
        reads.request(&mut cache, &[b], now + DELAY + DELAY / 2);
        assert_eq!(reads.requests, [b]);
    }

    #[test]
    fn queue_full_stops_the_call_and_retries_at_the_next_call() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let (a, b) = (Path::new("first.jpg"), Path::new("second.jpg"));
        let now = Instant::now();
        reads.responses.push_back(Err(SubmitError::QueueFull));
        reads.request(&mut cache, &[a, b], now);
        assert_eq!(reads.request(&mut cache, &[a, b], now + DELAY), Some(POLL));
        assert!(cache.answer(a).is_none());
        assert_eq!(reads.requests, [a]);
        assert_eq!(
            reads.request(&mut cache, &[a, b], now + DELAY + POLL),
            Some(POLL)
        );
        assert_eq!(reads.requests, [a, a]);
    }

    #[test]
    fn stopped_submission_is_kept_and_does_not_retry_on_return() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let path = Path::new("stopped.jpg");
        let now = Instant::now();
        reads.responses.push_back(Err(SubmitError::Stopped));
        reads.request(&mut cache, &[path, path], now);
        assert_eq!(
            reads.request(&mut cache, &[path, path], now + DELAY),
            Some(Duration::ZERO)
        );
        assert_eq!(
            cache.answer(path),
            Some(&CameraAnswer::Failed(submit_error(SubmitError::Stopped)))
        );
        reads.request(&mut cache, &[], now + DELAY);
        assert_eq!(reads.request(&mut cache, &[path], now + DELAY), None);
        assert_eq!(reads.requests, [path]);
    }

    #[test]
    fn successful_answer_is_kept_even_after_its_path_leaves() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let path = Path::new("hidden.jpg");
        let now = Instant::now();
        read_now(&mut cache, &mut reads, path, now);
        reads.request(&mut cache, &[], now + DELAY);
        cache.answered(1, Ok(example_data()));
        assert_eq!(
            reads.request(&mut cache, &[path], now + DELAY),
            Some(Duration::ZERO)
        );
        assert_eq!(
            cache.answer(path),
            Some(&CameraAnswer::Read(Arc::new(example_data())))
        );
        assert_eq!(reads.request(&mut cache, &[path], now + DELAY * 2), None);
        assert_eq!(reads.requests, [path]);
    }

    #[test]
    fn failed_read_can_retry_after_leaving_and_returning() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let path = Path::new("failed.jpg");
        let now = Instant::now();
        read_now(&mut cache, &mut reads, path, now);
        cache.answered(1, Err("read failure".into()));
        assert_eq!(
            reads.request(&mut cache, &[path], now + DELAY),
            Some(Duration::ZERO)
        );
        assert_eq!(
            cache.answer(path),
            Some(&CameraAnswer::Failed("read failure".into()))
        );
        assert_eq!(reads.request(&mut cache, &[path], now + DELAY * 2), None);
        reads.request(&mut cache, &[], now + DELAY * 2);
        assert_eq!(
            reads.request(&mut cache, &[path], now + DELAY * 2),
            Some(DELAY)
        );
        reads.request(&mut cache, &[path], now + DELAY * 3);
        assert_eq!(reads.requests, [path, path]);
    }

    #[test]
    fn disconnected_read_keeps_its_failure_reason() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let path = Path::new("disconnected.jpg");
        let now = Instant::now();
        read_now(&mut cache, &mut reads, path, now);
        cache.fail_in_flight("disconnected");
        assert_eq!(
            reads.request(&mut cache, &[], now + DELAY),
            Some(Duration::ZERO)
        );
        assert_eq!(reads.request(&mut cache, &[path], now + DELAY), None);
        assert_eq!(
            cache.answer(path),
            Some(&CameraAnswer::Failed("disconnected".into()))
        );
        assert_eq!(reads.requests, [path]);
    }

    #[test]
    fn returning_to_an_externally_modified_file_drops_its_old_answer() {
        let path =
            std::env::temp_dir().join(format!("rawstride-camera-data-{}.jpg", std::process::id()));
        std::fs::write(&path, b"one").unwrap();
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let now = Instant::now();
        read_now(&mut cache, &mut reads, &path, now);
        cache.answered(1, Ok(example_data()));
        reads.request(&mut cache, &[], now + DELAY);
        assert_eq!(reads.request(&mut cache, &[&path], now + DELAY), None);
        assert_eq!(reads.request(&mut cache, &[&path], now + DELAY * 2), None);
        assert_eq!(reads.requests, [path.as_path()]);

        std::fs::write(&path, b"one and more").unwrap();
        assert_eq!(reads.request(&mut cache, &[&path], now + DELAY * 3), None);
        reads.request(&mut cache, &[], now + DELAY * 3);
        assert!(matches!(cache.answer(&path), Some(CameraAnswer::Read(_))));
        assert_eq!(
            reads.request(&mut cache, &[&path], now + DELAY * 3),
            Some(DELAY)
        );
        assert!(cache.answer(&path).is_none());
        reads.request(&mut cache, &[&path], now + DELAY * 4);
        assert_eq!(reads.requests, [path.as_path(); 2]);
        assert!(cache.answer(&path).is_none());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn own_write_restarts_the_delay_and_keeps_the_old_answer_during_refresh() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let path = Path::new("written.jpg");
        let now = Instant::now();
        read_now(&mut cache, &mut reads, path, now);
        cache.answered(1, Ok(example_data()));
        reads.request(&mut cache, &[path], now + DELAY);
        cache.written(path);
        let next = now + DELAY * 3;
        assert_eq!(reads.request(&mut cache, &[path], next), Some(DELAY));
        assert_eq!(reads.requests, [path]);
        reads.request(&mut cache, &[path], next + DELAY);
        assert_eq!(reads.requests, [path, path]);
        assert_eq!(
            cache.answer(path),
            Some(&CameraAnswer::Read(Arc::new(example_data())))
        );
        cache.answered(2, Ok(CameraData::default()));
        assert_eq!(
            cache.answer(path),
            Some(&CameraAnswer::Read(Arc::default()))
        );
    }

    #[test]
    fn write_during_a_read_requires_one_more_read() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let path = Path::new("written.jpg");
        let now = Instant::now();
        read_now(&mut cache, &mut reads, path, now);
        cache.written(path);
        assert_eq!(reads.request(&mut cache, &[path], now + DELAY), Some(POLL));
        reads.request(&mut cache, &[path], now + DELAY * 2);
        assert_eq!(reads.requests, [path]);
        cache.answered(1, Ok(example_data()));
        reads.request(&mut cache, &[path], now + DELAY * 2);
        assert_eq!(reads.requests, [path, path]);
        assert_eq!(
            cache.answer(path),
            Some(&CameraAnswer::Read(Arc::new(example_data())))
        );
        cache.answered(2, Ok(CameraData::default()));
        reads.request(&mut cache, &[path], now + DELAY * 3);
        assert_eq!(reads.request(&mut cache, &[path], now + DELAY * 4), None);
        assert_eq!(reads.requests, [path, path]);
    }

    #[test]
    fn folder_change_or_reload_clears_answers_and_discards_the_pending_result() {
        for reload in [false, true] {
            let mut cache = CameraDataCache::default();
            let mut reads = Reads::default();
            let (a, b, other) = (
                Path::new("first.jpg"),
                Path::new("second.jpg"),
                Path::new("other.jpg"),
            );
            let now = Instant::now();
            read_now(&mut cache, &mut reads, a, now);
            cache.answered(1, Ok(CameraData::default()));
            cache.folder_loaded(&[a.into(), b.into()], false);
            assert!(cache.answer(a).is_some());
            read_now(&mut cache, &mut reads, b, now + DELAY);
            cache.folder_loaded(&[if reload { a } else { other }.into()], reload);
            assert!(cache.answer(a).is_none());
            read_now(&mut cache, &mut reads, a, now + DELAY * 2);
            assert_eq!(reads.requests, [a, b]);
            cache.answered(2, Ok(CameraData::default()));
            assert!(cache.answer(b).is_none());
            reads.request(&mut cache, &[a], now + DELAY * 3);
            assert_eq!(reads.requests, [a, b, a]);
        }
    }

    #[test]
    fn forget_clears_kept_waiting_and_pending_paths() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let (a, b, c) = (
            Path::new("kept.jpg"),
            Path::new("pending.jpg"),
            Path::new("waiting.jpg"),
        );
        let now = Instant::now();
        read_now(&mut cache, &mut reads, a, now);
        cache.answered(1, Ok(CameraData::default()));
        read_now(&mut cache, &mut reads, b, now + DELAY);
        reads.request(&mut cache, &[c], now + DELAY * 2);
        cache.forget(|_| false);
        assert!(cache.answer(a).is_none());
        cache.answered(2, Ok(CameraData::default()));
        assert!(cache.answer(b).is_none());
        reads.request(&mut cache, &[c], now + DELAY * 3);
        assert_eq!(reads.requests, [a, b]);
        reads.request(&mut cache, &[c], now + DELAY * 4);
        assert_eq!(reads.requests, [a, b, c]);
    }

    #[test]
    fn eviction_keeps_shown_paths_and_treats_a_replacement_as_newest() {
        let mut cache = CameraDataCache::default();
        let mut reads = Reads::default();
        let paths: Vec<_> = (0..KEPT_ANSWERS + 2)
            .map(|i| PathBuf::from(format!("image-{i}.jpg")))
            .collect();
        let now = Instant::now();
        for (index, path) in paths.iter().take(KEPT_ANSWERS).enumerate() {
            read_now(
                &mut cache,
                &mut reads,
                path,
                now + DELAY * (index as u32 * 2),
            );
            cache.answered(index as RequestId + 1, Ok(CameraData::default()));
        }
        let later = now + DELAY * (KEPT_ANSWERS as u32 * 2);
        let (shown, replaced) = (&paths[0], &paths[1]);
        cache.written(replaced);
        read_now(&mut cache, &mut reads, replaced, later);
        cache.answered(KEPT_ANSWERS as RequestId + 1, Err("read failure".into()));
        for (index, path) in paths.iter().enumerate().skip(KEPT_ANSWERS) {
            let now = later + DELAY * ((index - KEPT_ANSWERS + 1) as u32 * 2);
            reads.request(&mut cache, &[shown, path], now);
            reads.request(&mut cache, &[shown, path], now + DELAY);
            cache.answered(index as RequestId + 2, Ok(CameraData::default()));
        }
        assert_eq!(cache.answers.len(), KEPT_ANSWERS);
        assert!(cache.answer(shown).is_some());
        assert!(matches!(
            cache.answer(replaced),
            Some(CameraAnswer::Failed(_))
        ));
        assert!(cache.answer(&paths[2]).is_none());
        assert!(cache.answer(&paths[3]).is_none());
        assert!(cache.answer(&paths[4]).is_some());
    }
}
