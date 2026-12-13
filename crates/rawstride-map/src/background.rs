//! Map background scenes for source A (ADR 0028 §2.5).

use crate::data::{MapData, Place};
use crate::{DataError, Layer, MapView};

const LABEL_OFFSET: f32 = 6.0; // Distance from the place point to the text's left edge.
const LABEL_GAP: f32 = 2.0; // Padding on each side of each text box for collision checks.

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub fills: Vec<SceneMesh>,
    pub lines: Vec<SceneLine>,
    pub labels: Vec<SceneLabel>,
    pub skipped_cells: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneMesh {
    pub layer: Layer,
    pub vertices: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneLine {
    pub layer: Layer,
    pub points: Vec<[f32; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneLabel {
    pub name: String,
    pub point: [f32; 2],
    pub text_min: [f32; 2],
    pub text_size: [f32; 2],
}

pub fn built_in() -> Result<MapData<'static>, DataError> {
    MapData::read(include_bytes!("../data/natural-earth.rsmap"))
}

fn point_in_view(point: [f32; 2], width: f32, height: f32) -> bool {
    point[0].is_finite()
        && point[1].is_finite()
        && (0.0..=width).contains(&point[0])
        && (0.0..=height).contains(&point[1])
}

fn boxes_intersect(a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])) -> bool {
    let (a_min, a_max) = a;
    let (b_min, b_max) = b;
    a_min[0] <= b_max[0] && b_min[0] <= a_max[0] && a_min[1] <= b_max[1] && b_min[1] <= a_max[1]
}

pub fn scene(data: &MapData<'_>, view: &MapView, measure: &dyn Fn(&str) -> [f32; 2]) -> Scene {
    let Some(level) = data.level_for_zoom(view.zoom) else {
        return Scene {
            fills: Vec::new(),
            lines: Vec::new(),
            labels: Vec::new(),
            skipped_cells: 0,
        };
    };
    let (min, max) = view.visible_world_rect();
    let cells = data.cells_intersecting(level, min, max);
    let mut land = SceneMesh {
        layer: Layer::Land,
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let mut lake = SceneMesh {
        layer: Layer::Lake,
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let mut skipped_cells = 0;
    let mut shore = Vec::new();
    let mut coast = Vec::new();
    let mut border = Vec::new();

    for cell_ref in &cells {
        let Ok(cell) = data.cell(*cell_ref) else {
            skipped_cells += 1;
            continue;
        };

        let mut pending: Vec<(Layer, Vec<[f32; 2]>, Vec<u32>)> = Vec::new();
        let mut pending_land = 0_usize;
        let mut pending_lake = 0_usize;
        let mut overflow = false;

        for fill in &cell.fills {
            if !matches!(fill.layer, Layer::Land | Layer::Lake) {
                overflow = true;
                break;
            }
            let (existing, pending_count) = if fill.layer == Layer::Land {
                (land.vertices.len(), pending_land)
            } else {
                (lake.vertices.len(), pending_lake)
            };
            let Some(base_index) = existing
                .checked_add(pending_count)
                .and_then(|base| u32::try_from(base).ok())
            else {
                overflow = true;
                break;
            };
            let end = existing
                .checked_add(pending_count)
                .and_then(|base| base.checked_add(fill.vertices.len()));
            if end.and_then(|end| u32::try_from(end).ok()).is_none() {
                overflow = true;
                break;
            }

            let mut vertices = Vec::with_capacity(fill.vertices.len());
            for world in &fill.vertices {
                let screen = view.to_screen(*world);
                vertices.push([screen[0] as f32, screen[1] as f32]);
            }
            let mut indices = Vec::with_capacity(fill.triangles.len() * 3);
            for triangle in &fill.triangles {
                for index in triangle {
                    let Some(relative) = u32::try_from(*index as usize).ok() else {
                        overflow = true;
                        break;
                    };
                    let Some(offset) = base_index.checked_add(relative) else {
                        overflow = true;
                        break;
                    };
                    indices.push(offset);
                }
                if overflow {
                    break;
                }
            }
            if overflow {
                break;
            }
            if fill.layer == Layer::Land {
                let Some(count) = pending_count.checked_add(fill.vertices.len()) else {
                    overflow = true;
                    break;
                };
                pending_land = count;
            } else {
                let Some(count) = pending_count.checked_add(fill.vertices.len()) else {
                    overflow = true;
                    break;
                };
                pending_lake = count;
            }
            pending.push((fill.layer, vertices, indices));
        }

        if overflow {
            skipped_cells += 1;
            continue;
        }

        for (layer, vertices, indices) in pending {
            let mesh = if layer == Layer::Land {
                &mut land
            } else {
                &mut lake
            };
            mesh.vertices.extend(vertices);
            mesh.indices.extend(indices);
        }
        for piece in cell.lines {
            let lines = match piece.layer {
                Layer::Shore => &mut shore,
                Layer::Coast => &mut coast,
                Layer::Border => &mut border,
                Layer::Land | Layer::Lake => continue,
            };
            let converted: Vec<[f32; 2]> = piece
                .points
                .iter()
                .map(|world| {
                    let screen = view.to_screen(*world);
                    [screen[0] as f32, screen[1] as f32]
                })
                .collect();
            let Some(&first) = converted.first() else {
                continue;
            };
            let mut kept = vec![first];
            let mut kept_last = converted.len() == 1;
            for (index, point) in converted.iter().enumerate().skip(1) {
                let last = kept.last().copied().unwrap_or(first);
                let dx = point[0] - last[0];
                let dy = point[1] - last[1];
                if dx * dx + dy * dy >= 0.5 * 0.5 {
                    kept.push(*point);
                    kept_last = index + 1 == converted.len();
                } else {
                    kept_last = false;
                }
            }
            if !kept_last && let Some(&last) = converted.last() {
                if kept.len() == 1 {
                    kept.push(last);
                } else if let Some(replaced) = kept.last_mut() {
                    *replaced = last;
                }
            }
            if kept.len() >= 2 {
                lines.push(SceneLine {
                    layer: piece.layer,
                    points: kept,
                });
            }
        }
    }

    let fills = [land, lake]
        .into_iter()
        .filter(|mesh| !mesh.indices.is_empty())
        .collect();
    shore.append(&mut coast);
    shore.append(&mut border);

    let width = view.width as f32;
    let height = view.height as f32;
    let mut candidates: Vec<&Place> = data
        .places()
        .iter()
        .filter(|place| f64::from(place.min_zoom) <= view.zoom)
        .filter(|place| {
            let screen = view.to_screen(place.position);
            (0.0..=view.width).contains(&screen[0]) && (0.0..=view.height).contains(&screen[1])
        })
        .collect();
    candidates.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then_with(|| b.population.cmp(&a.population))
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut labels = Vec::new();
    let mut kept_boxes: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for place in candidates {
        let screen = view.to_screen(place.position);
        let point = [screen[0] as f32, screen[1] as f32];
        if !point_in_view(point, width, height) {
            continue;
        }
        let text_size = measure(&place.name);
        if !text_size.iter().all(|value| value.is_finite()) {
            continue;
        }
        let text_min = [point[0] + LABEL_OFFSET, point[1] - text_size[1] / 2.0];
        let text_max = [text_min[0] + text_size[0], text_min[1] + text_size[1]];
        if !text_min.iter().all(|value| value.is_finite())
            || !text_max.iter().all(|value| value.is_finite())
            || text_min[0] < 0.0
            || text_min[1] < 0.0
            || text_max[0] > width
            || text_max[1] > height
        {
            continue;
        }
        let expanded_min = [text_min[0] - LABEL_GAP, text_min[1] - LABEL_GAP];
        let expanded_max = [text_max[0] + LABEL_GAP, text_max[1] + LABEL_GAP];
        if kept_boxes
            .iter()
            .any(|&box_| boxes_intersect((expanded_min, expanded_max), box_))
        {
            continue;
        }
        kept_boxes.push((expanded_min, expanded_max));
        labels.push(SceneLabel {
            name: place.name.clone(),
            point,
            text_min,
            text_size,
        });
    }

    Scene {
        fills,
        lines: shore,
        labels,
        skipped_cells,
    }
}
