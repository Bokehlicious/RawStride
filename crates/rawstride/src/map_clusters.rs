//! Background building of the Map view's cluster index (ADR 0028 L2-Q7).

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use rawstride_map::ClusterIndex;

use crate::map_draw::PinStyles;
use crate::map_state::{MapImages, MapPin};
use crate::tabs::TabChange;

#[derive(Debug)]
pub struct BuiltClusters {
    pub pins: Arc<Vec<MapPin>>,
    pub change: TabChange,
    pub(crate) styles: PinStyles,
    pub index: ClusterIndex,
}

struct Request {
    change: TabChange,
    generation: u64,
    pins: Arc<Vec<MapPin>>,
}

type Answer = (u64, BuiltClusters);

#[derive(Debug)]
pub struct MapClusters {
    requests: Option<Sender<Request>>,
    answers: Receiver<Answer>,
    generation: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
    last_requested: Option<TabChange>,
    built: Option<BuiltClusters>,
    building: bool,
}

impl MapClusters {
    pub fn start(wake: Box<dyn Fn() + Send>) -> io::Result<Self> {
        let (requests, waiting) = mpsc::channel::<Request>();
        let (reply, answers) = mpsc::channel();
        let generation = Arc::new(AtomicU64::new(0));
        let active = generation.clone();
        let thread = thread::Builder::new()
            .name("map-clusters".into())
            .spawn(move || {
                while let Ok(first) = waiting.recv() {
                    let request = waiting.try_iter().last().unwrap_or(first);
                    let stop = || active.load(Relaxed) != request.generation;
                    if stop() {
                        continue;
                    }
                    let positions: Vec<_> = request.pins.iter().map(|pin| pin.point).collect();
                    let Some(index) = ClusterIndex::build(&positions, &stop) else {
                        continue;
                    };
                    let pins = request.pins;
                    if !stop() {
                        if reply
                            .send((
                                request.generation,
                                BuiltClusters {
                                    pins,
                                    index,
                                    change: request.change,
                                    styles: Default::default(),
                                },
                            ))
                            .is_err()
                        {
                            return;
                        }
                        wake();
                    }
                }
            })?;
        Ok(Self {
            requests: Some(requests),
            answers,
            generation,
            thread: Some(thread),
            last_requested: None,
            built: None,
            building: false,
        })
    }

    /// Builds for `pins` unless they are the last ones asked for. A build under way is stopped.
    pub fn request(&mut self, images: &MapImages) -> bool {
        if self.last_requested == Some(images.change) {
            return false;
        }
        let Some(requests) = &self.requests else {
            return false;
        };
        let generation = self.generation.fetch_add(1, Relaxed).wrapping_add(1);
        self.building = requests
            .send(Request {
                generation,
                pins: images.pins.clone(),
                change: images.change,
            })
            .is_ok();
        self.last_requested = self.building.then_some(images.change);
        self.building
    }

    /// Takes a finished answer, if any, and gives the newest clusters built.
    pub fn built(&mut self) -> Option<&BuiltClusters> {
        let generation = self.generation.load(Relaxed);
        for (answered, clusters) in self.answers.try_iter() {
            if answered == generation {
                self.built = Some(clusters);
                self.building = false;
            }
        }
        self.built.as_ref()
    }

    /// Whether the last request has no answer yet.
    pub fn building(&self) -> bool {
        self.building
    }

    /// Stops a build under way and forgets the clusters (the map is left, or another tab).
    pub fn clear(&mut self) {
        self.generation.fetch_add(1, Relaxed);
        self.last_requested = None;
        self.built = None;
        self.building = false;
        for _ in self.answers.try_iter() {}
    }
}

impl Drop for MapClusters {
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
    use std::cell::Cell;
    use std::time::Duration;

    use rawstride_map::WorldPoint;

    use super::*;

    const DEADLINE: Duration = Duration::from_secs(10);

    fn pin(file: usize, x: f64) -> MapPin {
        MapPin {
            file,
            point: WorldPoint { x, y: 0.5 },
        }
    }

    fn images(pins: Vec<MapPin>) -> MapImages {
        let mut images = crate::map_images(&crate::Tab::default());
        images.pins = Arc::new(pins);
        images
    }

    fn worker() -> (MapClusters, Receiver<()>) {
        let (wake, woken) = mpsc::channel();
        let worker = MapClusters::start(Box::new(move || {
            let _ = wake.send(());
        }))
        .unwrap();
        (worker, woken)
    }

    #[test]
    fn an_answer_keeps_the_pins_and_their_member_numbers() {
        let (mut worker, woken) = worker();
        let pins = images(vec![pin(0, 0.2), pin(1, 0.8), pin(2, 0.2)]);
        worker.request(&pins);
        assert!(worker.building());
        woken.recv_timeout(DEADLINE).unwrap();
        let built = worker.built().unwrap();
        assert_eq!(built.pins, pins.pins);
        assert_eq!(built.index.len(), pins.pins.len());
        let items = built.index.query(
            12.0,
            WorldPoint { x: 0.0, y: 0.0 },
            WorldPoint { x: 1.0, y: 1.0 },
        );
        assert_eq!(items.len(), 2);
        assert_eq!(built.index.members(items[0].key), [0, 2]);
        assert_eq!(built.index.members(items[1].key), [1]);
        assert!(!worker.building());
    }

    #[test]
    fn identical_requests_build_once_before_and_after_the_answer() {
        let (mut worker, woken) = worker();
        let pins = images(vec![pin(0, 0.5)]);
        worker.request(&pins);
        let generation = worker.generation.load(Relaxed);
        worker.request(&pins);
        assert_eq!(worker.generation.load(Relaxed), generation);
        woken.recv_timeout(DEADLINE).unwrap();
        assert_eq!(worker.built().unwrap().pins, pins.pins);
        worker.request(&pins);
        assert_eq!(worker.generation.load(Relaxed), generation);
        assert!(!worker.building());
    }

    #[test]
    fn only_the_newest_waiting_request_replaces_the_built_clusters() {
        let (wake, woken) = mpsc::channel();
        let (resume, paused) = mpsc::channel();
        let first = Cell::new(true);
        let mut worker = MapClusters::start(Box::new(move || {
            let _ = wake.send(());
            if first.replace(false) {
                let _ = paused.recv_timeout(DEADLINE);
            }
        }))
        .unwrap();
        let old = images(vec![pin(0, 0.1)]);
        let newest = images(vec![pin(0, 0.9)]);
        worker.request(&old);
        woken.recv_timeout(DEADLINE).unwrap();
        assert_eq!(worker.built().unwrap().pins, old.pins);

        worker.request(&images(vec![pin(0, 0.5)]));
        worker.request(&newest);
        assert_eq!(worker.built().unwrap().pins, old.pins);
        assert!(worker.building());
        resume.send(()).unwrap();
        woken.recv_timeout(DEADLINE).unwrap();
        assert_eq!(worker.built().unwrap().pins, newest.pins);
        assert!(!worker.building());
    }

    #[test]
    fn clear_discards_an_uncollected_answer_and_allows_the_same_request_again() {
        let (mut worker, woken) = worker();
        let pins = images(vec![pin(0, 0.5)]);
        worker.request(&pins);
        woken.recv_timeout(DEADLINE).unwrap();
        worker.clear();
        assert!(!worker.building());
        assert!(worker.built().is_none());

        worker.request(&pins);
        assert!(worker.building());
        woken.recv_timeout(DEADLINE).unwrap();
        assert_eq!(worker.built().unwrap().pins, pins.pins);
    }

    #[test]
    fn dropping_the_worker_with_a_build_outstanding_returns() {
        let (mut worker, _) = worker();
        let pins = images(
            (0..100_000)
                .map(|index| pin(0, f64::from(index) / 100_000.0))
                .collect(),
        );
        worker.request(&pins);
        assert!(worker.building());
        let (finished, dropped) = mpsc::channel();
        let dropper = thread::spawn(move || {
            drop(worker);
            finished.send(()).unwrap();
        });
        dropped.recv_timeout(DEADLINE).unwrap();
        dropper.join().unwrap();
    }
}
