//! Background reads of the catalog's display thumbnails.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use rawstride_catalog::Reader;
use rawstride_colour::{Profile, TransformCache};
use rawstride_thumbcache::{Decoder, Rgb8, Scale};

#[derive(Debug)]
pub struct CatalogThumbnailRequest {
    pub index: usize,
    pub export: bool,
    pub volume_key: String,
    pub folder: String,
    pub file_name: String,
}

struct Batch {
    generation: u64,
    files: Vec<CatalogThumbnailRequest>,
    context: egui::Context,
}

type Answer = (u64, usize, bool, Rgb8);

fn next_group(waiting: &Receiver<Batch>, active: &AtomicU64) -> Option<(u64, Vec<Batch>)> {
    let first = waiting.recv().ok()?;
    let mut batches: Vec<_> = std::iter::once(first).chain(waiting.try_iter()).collect();
    let generation = active.load(Relaxed);
    batches.retain(|batch| batch.generation == generation);
    Some((generation, batches))
}

#[derive(Debug)]
pub struct CatalogThumbnails {
    requests: Option<Sender<Batch>>,
    answers: Receiver<Answer>,
    generation: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl CatalogThumbnails {
    pub fn start(path: PathBuf, profile: Profile, generation: u64) -> io::Result<Self> {
        let (requests, waiting) = mpsc::channel::<Batch>();
        let (reply, answers) = mpsc::channel();
        let generation = Arc::new(AtomicU64::new(generation));
        let active = generation.clone();
        let thread = thread::Builder::new()
            .name("catalog-thumbnails".into())
            .spawn(move || {
                let Ok(mut decoder) = Decoder::new() else {
                    return;
                };
                let cache = TransformCache::default();
                let Ok(transform) = cache.get(&Profile::srgb(), &profile) else {
                    return;
                };
                while let Some((generation, batches)) = next_group(&waiting, &active) {
                    let current = || active.load(Relaxed) == generation;
                    if batches.is_empty() || !current() {
                        continue;
                    }
                    let Ok(reader) = Reader::open(&path) else {
                        continue;
                    };
                    let mut results = Vec::new();
                    'batches: for batch in batches {
                        if !current() {
                            break;
                        }
                        let mut decoded = Vec::new();
                        for file in batch.files {
                            if !current() {
                                break 'batches;
                            }
                            if let Ok(Some(jpeg)) =
                                reader.thumbnail(&file.volume_key, &file.folder, &file.file_name)
                                && let Ok(mut image) = decoder.decode(&jpeg, Scale::Full)
                                && transform.convert_rgb8(&mut image.data).is_ok()
                            {
                                decoded.push((generation, file.index, file.export, image));
                            }
                        }
                        if !decoded.is_empty() {
                            results.push((batch.context, decoded));
                        }
                    }
                    // Release both databases before waking the UI or waiting for more requests.
                    drop(reader);
                    'answers: for (context, decoded) in results {
                        for answer in decoded {
                            if !current() {
                                break 'answers;
                            }
                            if reply.send(answer).is_err() {
                                return;
                            }
                        }
                        context.request_repaint();
                    }
                }
            })?;
        Ok(Self {
            requests: Some(requests),
            answers,
            generation,
            thread: Some(thread),
        })
    }

    pub fn request(
        &self,
        generation: u64,
        files: Vec<CatalogThumbnailRequest>,
        context: &egui::Context,
    ) {
        if !files.is_empty()
            && let Some(requests) = &self.requests
        {
            let _ = requests.send(Batch {
                generation,
                files,
                context: context.clone(),
            });
        }
    }

    pub fn set_generation(&self, generation: u64) {
        self.generation.store(generation, Relaxed);
    }

    pub fn try_recv(&self) -> Option<Answer> {
        self.answers
            .try_iter()
            .find(|(generation, _, _, _)| *generation == self.generation.load(Relaxed))
    }
}

impl Drop for CatalogThumbnails {
    fn drop(&mut self) {
        self.generation.fetch_add(1, Relaxed);
        drop(self.requests.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    use rawstride_catalog::{Change, ImageRecord, Writer};
    use rawstride_thumbcache::Encoder;

    use super::*;

    const VOLUME: &str = "test-volume";
    const FOLDER: &str = "photos";
    const GOOD: &str = "picture.jpg";
    const NO_THUMBNAIL: &str = "no-thumbnail.jpg";
    const STALE: &str = "changed.jpg";
    const DAMAGED: &str = "damaged.jpg";

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "rawstride-catalog-thumbs-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Relaxed),
            ));
            fs::create_dir(&root).unwrap();
            let fixture = Self(root);
            let writer = Writer::start(&fixture.path()).unwrap();
            let jpeg = Encoder::new()
                .unwrap()
                .encode(
                    &Rgb8 {
                        width: 16,
                        height: 8,
                        data: [64, 128, 192].repeat(16 * 8),
                    },
                    85,
                )
                .unwrap();
            let mut changes = vec![Change::Upsert(record(NO_THUMBNAIL))];
            for (file, jpeg) in [
                (GOOD, jpeg.clone()),
                (STALE, jpeg),
                (DAMAGED, b"damaged JPEG".to_vec()),
            ] {
                let image = record(file);
                let thumbnail = Change::SetThumbnail {
                    volume_key: image.volume_key.clone(),
                    folder: image.folder.clone(),
                    file_name: image.file_name.clone(),
                    size: image.size,
                    mtime: image.mtime_ns,
                    orientation: image.orientation,
                    jpeg: Some(jpeg),
                };
                changes.extend([Change::Upsert(image), thumbnail]);
            }
            writer.write(changes).unwrap().recv().unwrap().unwrap();
            let mut changed = record(STALE);
            changed.mtime_ns += 1;
            writer
                .write(vec![Change::Upsert(changed)])
                .unwrap()
                .recv()
                .unwrap()
                .unwrap();
            writer.close().unwrap();
            fixture
        }

        fn path(&self) -> PathBuf {
            self.0.join("catalog.sqlite")
        }

        fn worker(&self) -> CatalogThumbnails {
            CatalogThumbnails::start(self.path(), Profile::srgb(), 1).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn record(file: &str) -> ImageRecord {
        ImageRecord {
            volume_key: VOLUME.into(),
            folder: FOLDER.into(),
            file_name: file.into(),
            size: 100,
            mtime_ns: 200,
            sidecar_size: None,
            sidecar_mtime_ns: None,
            unreadable: false,
            file_type: None,
            stars: None,
            label: None,
            capture_time: None,
            xmp_capture_time: None,
            orientation: Some(6),
            camera: None,
            lens: None,
            focal_length: None,
            aperture: None,
            exposure_time: None,
            iso: None,
            title: None,
            headline: None,
            description: None,
            copyright_notice: None,
            city: None,
            country: None,
            location: None,
            latitude: None,
            longitude: None,
            keywords: Vec::new(),
            person_shown: Vec::new(),
            creators: Vec::new(),
            other_languages: Vec::new(),
        }
    }

    fn request(worker: &CatalogThumbnails, generation: u64, files: &[&str]) {
        worker.request(
            generation,
            files
                .iter()
                .enumerate()
                .map(|(index, file)| CatalogThumbnailRequest {
                    index,
                    export: false,
                    volume_key: VOLUME.into(),
                    folder: FOLDER.into(),
                    file_name: (*file).into(),
                })
                .collect(),
            &egui::Context::default(),
        );
    }

    fn answer(worker: &CatalogThumbnails) -> Answer {
        worker.answers.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn a_group_drains_all_waiting_batches_and_keeps_only_the_active_generation() {
        let context = egui::Context::default();
        let (sender, waiting) = mpsc::channel();
        for (generation, index) in [(1, 0), (2, 1), (2, 2), (1, 3)] {
            sender
                .send(Batch {
                    generation,
                    files: vec![CatalogThumbnailRequest {
                        index,
                        export: false,
                        volume_key: VOLUME.into(),
                        folder: FOLDER.into(),
                        file_name: GOOD.into(),
                    }],
                    context: context.clone(),
                })
                .unwrap();
        }
        drop(sender);
        let active = AtomicU64::new(2);
        let (generation, group) = next_group(&waiting, &active).unwrap();
        let indexes: Vec<_> = group
            .into_iter()
            .flat_map(|batch| batch.files)
            .map(|file| file.index)
            .collect();
        assert_eq!(generation, 2);
        assert_eq!(indexes, [1, 2]);
        assert!(next_group(&waiting, &active).is_none());
    }

    #[test]
    fn a_stored_thumbnail_is_decoded_at_its_size_without_turning_it_again() {
        let fixture = Fixture::new();
        let worker = fixture.worker();
        request(&worker, 1, &[GOOD]);
        let (generation, index, _, image) = answer(&worker);
        assert_eq!(
            (generation, index, image.width, image.height),
            (1, 0, 16, 8)
        );
        assert_eq!(image.data.len(), 16 * 8 * 3);
    }

    #[test]
    fn missing_and_stale_thumbnails_send_no_answer() {
        let fixture = Fixture::new();
        let worker = fixture.worker();
        request(&worker, 1, &[NO_THUMBNAIL, STALE, GOOD]);
        assert_eq!(answer(&worker).1, 2);
    }

    #[test]
    fn a_request_in_an_old_generation_sends_no_answer() {
        let fixture = Fixture::new();
        let worker = fixture.worker();
        worker.set_generation(2);
        request(&worker, 1, &[GOOD]);
        request(&worker, 2, &[GOOD]);
        assert_eq!(answer(&worker).0, 2);
    }

    #[test]
    fn a_damaged_jpeg_sends_no_answer_and_the_worker_goes_on() {
        let fixture = Fixture::new();
        let worker = fixture.worker();
        request(&worker, 1, &[DAMAGED, GOOD]);
        assert_eq!(answer(&worker).1, 1);
        request(&worker, 1, &[GOOD]);
        assert_eq!(answer(&worker).1, 0);
    }

    #[test]
    fn the_catalog_and_its_thumbnails_can_be_renamed_while_the_worker_is_idle() {
        let fixture = Fixture::new();
        let worker = fixture.worker();
        request(&worker, 1, &[GOOD]);
        assert_eq!(answer(&worker).1, 0);
        fs::rename(fixture.path(), fixture.0.join("renamed.sqlite")).unwrap();
        fs::rename(
            rawstride_catalog::thumbnails_path(&fixture.path()),
            fixture.0.join("renamed-thumbnails.sqlite"),
        )
        .unwrap();
    }
}
