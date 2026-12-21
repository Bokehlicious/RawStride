//! Folder moves in the library (ADR 0035 §2.4). The caller supplies all disk checks.

use crate::folder_drag_text::{changed_target_text, move_to_text, no_target_text};
use std::path::{Path, PathBuf};

const DRAG_POINTS: f32 = 6.0;
const OPEN_SECONDS: f64 = 1.0;
const EDGE_POINTS: f32 = 24.0;
const MAX_POINTS_PER_SECOND: f32 = 360.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragButton {
    Held,
    Released,
    /// The button is up without a release event, e.g. after losing focus.
    Lost,
}

#[derive(Clone, Copy, Debug)]
pub struct DragRow<'a, K> {
    pub key: K,
    pub name: &'a str,
    pub collapsed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DragFrame<'a, K> {
    pub position: (f32, f32),
    pub seconds: f64,
    pub button: DragButton,
    pub row: Option<DragRow<'a, K>>,
    /// Visible (top, bottom) in points, only for the area containing the pointer.
    pub area: Option<(f32, f32)>,
}

#[derive(Debug, PartialEq)]
pub enum FolderDragEvent<K> {
    Idle,
    Pressed,
    Click(K),
    Dragging {
        target: Option<K>,
        allowed: bool,
        line: Option<String>,
        open: Option<K>,
        /// Negative toward the top, positive toward the bottom.
        points_per_second: f32,
    },
    Cancelled(Option<String>),
    Drop {
        source: PathBuf,
        target: PathBuf,
    },
}

type CheckedFolder = Result<PathBuf, String>;

#[derive(Debug)]
struct Hover<K> {
    key: K,
    folder: CheckedFolder,
    collapsed_since: Option<f64>,
    requested_open: bool,
}

#[derive(Debug)]
struct Press<K> {
    key: K,
    position: (f32, f32),
    // None until the threshold is crossed. Once dragging, never revert to a click.
    source: Option<CheckedFolder>,
    hover: Option<Hover<K>>,
}

#[derive(Debug)]
pub struct FolderDrag<K> {
    press: Option<Press<K>>,
}

impl<K> Default for FolderDrag<K> {
    fn default() -> Self {
        Self { press: None }
    }
}

impl<K: Clone + Eq> FolderDrag<K> {
    /// Start on a folder row in either tree. Only Click should open the pressed row.
    pub fn press(&mut self, key: K, position: (f32, f32)) {
        self.press = Some(Press {
            key,
            position,
            source: None,
            hover: None,
        });
    }

    /// Escape discards even a pending click.
    pub fn cancel(&mut self) {
        self.press = None;
    }

    /// Resolve the source once when dragging starts. Check the destination only on
    /// entry and on release, since even resolving a catalog row can read the disk.
    pub fn frame(
        &mut self,
        frame: DragFrame<'_, K>,
        source: impl FnOnce(&K) -> CheckedFolder,
        check: impl FnOnce(&Path, &K) -> CheckedFolder,
    ) -> FolderDragEvent<K> {
        use FolderDragEvent::*;
        let Some(mut press) = self.press.take() else {
            return Idle;
        };
        if frame.button == DragButton::Lost {
            return Cancelled(None);
        }
        let (x, y) = frame.position;
        if press.source.is_none() {
            let distance = (x - press.position.0).hypot(y - press.position.1);
            if frame.button == DragButton::Released {
                return if distance <= DRAG_POINTS {
                    Click(press.key)
                } else {
                    Cancelled(None)
                };
            }
            if distance <= DRAG_POINTS {
                self.press = Some(press);
                return Pressed;
            }
        }
        let source = press.source.get_or_insert_with(|| source(&press.key));
        if frame.button == DragButton::Released {
            return release(source, press.hover, frame.row, check);
        }

        let mut open = None;
        let mut allowed = false;
        let mut line = source.as_ref().err().cloned();
        let target = frame.row.map(|row| {
            if let Ok(path) = source {
                let hover = match &mut press.hover {
                    Some(previous) if previous.key == row.key => previous,
                    slot => slot.insert(Hover {
                        folder: check(path, &row.key),
                        key: row.key.clone(),
                        collapsed_since: None,
                        requested_open: false,
                    }),
                };
                allowed = hover.folder.is_ok();
                line = Some(match &hover.folder {
                    Ok(_) => move_to_text(row.name),
                    Err(reason) => reason.clone(),
                });
                if !row.collapsed {
                    hover.collapsed_since = None;
                } else if !hover.requested_open {
                    let since = hover.collapsed_since.get_or_insert(frame.seconds);
                    if frame.seconds - *since >= OPEN_SECONDS {
                        open = Some(row.key.clone());
                        hover.requested_open = true;
                    }
                }
            }
            row.key
        });
        if target.is_none() {
            press.hover = None;
        }
        self.press = Some(press);
        Dragging {
            target,
            allowed,
            line,
            open,
            points_per_second: scroll(y, frame.area),
        }
    }
}

fn release<K: Eq>(
    source: &CheckedFolder,
    hover: Option<Hover<K>>,
    row: Option<DragRow<'_, K>>,
    check: impl FnOnce(&Path, &K) -> CheckedFolder,
) -> FolderDragEvent<K> {
    use FolderDragEvent::*;
    let source = match source {
        Ok(path) => path,
        Err(reason) => return Cancelled(Some(reason.clone())),
    };
    let Some(row) = row else {
        return Cancelled(Some(no_target_text().into()));
    };
    let Some(previous) = hover.filter(|h| h.key == row.key) else {
        return Cancelled(Some(changed_target_text().into()));
    };
    // A catalog key may still be the same while its folder on disk changed.
    match (previous.folder, check(source, &row.key)) {
        (_, Err(reason)) | (Err(reason), _) => Cancelled(Some(reason)),
        (Ok(before), Ok(target)) if before == target => Drop {
            source: source.clone(),
            target,
        },
        _ => Cancelled(Some(changed_target_text().into())),
    }
}

fn scroll(y: f32, area: Option<(f32, f32)>) -> f32 {
    let Some((top, bottom)) = area else {
        return 0.0;
    };
    if y < top || y > bottom {
        return 0.0;
    }
    // Keep the bands separate even in a short list.
    let band = EDGE_POINTS.min((bottom - top) / 2.0);
    if band <= 0.0 {
        return 0.0;
    }
    let up = (band - (y - top)).max(0.0);
    let down = (band - (bottom - y)).max(0.0);
    MAX_POINTS_PER_SECOND * (down - up) / band
}

#[cfg(test)]
mod tests {
    use super::*;
    use DragButton::*;
    use FolderDragEvent::*;

    // Numeric keys stand in for catalog rows, independent of the disk paths.
    fn pressed() -> FolderDrag<u32> {
        let mut drag = FolderDrag::default();
        drag.press(1, (0.0, 0.0));
        drag
    }

    fn frame(key: Option<u32>, seconds: f64, button: DragButton) -> DragFrame<'static, u32> {
        DragFrame {
            position: (10.0, 50.0),
            seconds,
            button,
            row: key.map(|key| DragRow {
                key,
                name: "Summer",
                collapsed: true,
            }),
            area: Some((0.0, 100.0)),
        }
    }

    fn source(key: &u32) -> CheckedFolder {
        assert_eq!(*key, 1);
        Ok("Photos".into())
    }

    fn allowed(path: &Path, key: &u32) -> CheckedFolder {
        assert_eq!(path, Path::new("Photos"));
        assert_eq!(*key, 2);
        Ok("Archive/Summer".into())
    }

    #[test]
    fn only_a_short_press_and_release_is_a_click() {
        let mut drag = pressed();
        let mut input = frame(Some(1), 0.0, Held);
        input.position = (3.0, 4.0);
        assert_eq!(drag.frame(input, |_| panic!(), allowed), Pressed);
        input.button = Released;
        assert_eq!(drag.frame(input, |_| panic!(), allowed), Click(1));
        assert_eq!(drag.frame(input, source, allowed), Idle);

        let mut drag = pressed();
        input.position = (5.0, 5.0);
        input.button = Held;
        input.row = None;
        assert!(matches!(
            drag.frame(input, source, allowed),
            Dragging { .. }
        ));
        input.position = (0.0, 0.0);
        input.button = Released;
        assert!(matches!(drag.frame(input, source, allowed), Cancelled(_)));
    }

    #[test]
    fn each_visit_checks_once_and_shows_the_row_name_or_reason() {
        let mut drag = pressed();
        let mut keys = Vec::new();
        let reason = "Moving to another drive will be available in a later version.";
        let mut check = |path: &Path, key: &u32| {
            keys.push(*key);
            if *key == 3 {
                Err(reason.into())
            } else {
                allowed(path, key)
            }
        };
        let mut starts = 0;
        for key in [Some(2), Some(2), Some(3), Some(3), None, Some(3), Some(2)] {
            let event = drag.frame(
                frame(key, 0.0, Held),
                |k| {
                    starts += 1;
                    source(k)
                },
                &mut check,
            );
            assert_eq!(
                event,
                Dragging {
                    target: key,
                    allowed: key == Some(2),
                    line: key.map(|k| if k == 2 { "Move to Summer" } else { reason }.into()),
                    open: None,
                    points_per_second: 0.0,
                }
            );
        }
        assert_eq!(keys, [2, 3, 3, 2]);
        assert_eq!(starts, 1);
    }

    #[test]
    fn leaving_restarts_the_one_second_wait_and_open_is_requested_once() {
        let mut drag = pressed();
        let mut open_at = |key, time| {
            let Dragging { open, .. } = drag.frame(frame(key, time, Held), source, allowed) else {
                panic!()
            };
            open
        };
        assert_eq!(open_at(Some(2), 0.0), None);
        assert_eq!(open_at(None, 0.9), None);
        assert_eq!(open_at(Some(2), 1.0), None);
        assert_eq!(open_at(Some(2), 1.99), None);
        assert_eq!(open_at(Some(2), 2.0), Some(2));
        assert_eq!(open_at(Some(2), 3.1), None);
    }

    #[test]
    fn scrolling_accelerates_only_inside_the_current_areas_edges() {
        let mut drag = pressed();
        let mut speed = |y, area| {
            let mut input = frame(None, 0.0, Held);
            input.position.1 = y;
            input.area = area;
            let Dragging {
                points_per_second, ..
            } = drag.frame(input, source, allowed)
            else {
                panic!()
            };
            points_per_second
        };
        let tree = Some((10.0, 110.0));
        assert!(speed(10.0, tree) < speed(20.0, tree));
        assert!(speed(20.0, tree) < 0.0);
        assert!(speed(110.0, tree) > speed(100.0, tree));
        assert!(speed(100.0, tree) > 0.0);
        for y in [9.0, 60.0, 111.0] {
            assert_eq!(speed(y, tree), 0.0);
        }
        assert_eq!(speed(110.0, None), 0.0);
        assert!(speed(110.0, Some((110.0, 150.0))) < 0.0);
    }

    fn hovering() -> FolderDrag<u32> {
        let mut drag = pressed();
        drag.frame(frame(Some(2), 0.0, Held), source, allowed);
        drag
    }

    #[test]
    fn a_moved_row_or_missing_target_cancels_the_drop() {
        for (key, reason) in [(Some(3), changed_target_text()), (None, no_target_text())] {
            assert_eq!(
                hovering().frame(frame(key, 0.1, Released), source, |_, _| panic!()),
                Cancelled(Some(reason.into()))
            );
        }
    }

    #[test]
    fn lost_button_and_escape_discard_the_gesture() {
        let mut drag = hovering();
        assert_eq!(
            drag.frame(frame(Some(2), 0.1, Lost), source, allowed),
            Cancelled(None)
        );
        let release = frame(Some(2), 0.2, Released);
        assert_eq!(drag.frame(release, source, allowed), Idle);
        let mut drag = hovering();
        drag.cancel();
        assert_eq!(drag.frame(release, source, allowed), Idle);
    }

    #[test]
    fn release_rechecks_the_catalog_key_and_drops_the_resolved_paths_once() {
        let mut drag = hovering();
        let mut checks = 0;
        let release = frame(Some(2), 0.1, Released);
        assert_eq!(
            drag.frame(release, source, |path, key| {
                checks += 1;
                allowed(path, key)
            }),
            Drop {
                source: "Photos".into(),
                target: "Archive/Summer".into()
            }
        );
        assert_eq!(checks, 1);
        assert_eq!(drag.frame(release, source, allowed), Idle);
    }

    #[test]
    fn a_refusal_or_a_different_folder_for_the_same_key_stops_the_drop() {
        let release = frame(Some(2), 0.1, Released);
        assert_eq!(
            hovering().frame(release, source, |_, _| Err("Gone".into())),
            Cancelled(Some("Gone".into()))
        );
        assert_eq!(
            hovering().frame(release, source, |_, _| Ok("Other".into())),
            Cancelled(Some(changed_target_text().into()))
        );
    }

    #[test]
    fn an_unmarked_target_cannot_receive_a_drop_even_if_now_allowed() {
        for answer in [Err("Taken".into()), Ok(PathBuf::from("Archive/Summer"))] {
            let mut drag = pressed();
            drag.frame(
                frame(Some(2), 0.0, Held),
                source,
                |_, _| Err("Taken".into()),
            );
            assert_eq!(
                drag.frame(frame(Some(2), 0.1, Released), source, |_, _| answer),
                Cancelled(Some("Taken".into()))
            );
        }
    }

    #[test]
    fn a_refused_source_keeps_its_sentence_and_never_drops() {
        let mut drag = pressed();
        let reason = "This folder is on a memory card.";
        assert_eq!(
            drag.frame(
                frame(Some(2), 0.0, Held),
                |_| Err(reason.into()),
                |_, _| panic!()
            ),
            Dragging {
                target: Some(2),
                allowed: false,
                line: Some(reason.into()),
                open: None,
                points_per_second: 0.0
            }
        );
        assert_eq!(
            drag.frame(frame(Some(2), 0.1, Released), source, allowed),
            Cancelled(Some(reason.into()))
        );
    }
}
