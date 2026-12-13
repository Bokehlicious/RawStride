use std::collections::HashMap;
use std::mem::size_of;

use crate::{TILE_SIZE, WorldPoint};

/// Seed search radius in screen points.
pub const CLUSTER_RADIUS: f64 = 40.0;
/// The largest zoom that groups distinct positions.
pub const CLUSTER_MAX_ZOOM: u8 = 16;
const BASE_ZOOM: u8 = CLUSTER_MAX_ZOOM + 1;
const BUILD_CHUNK: usize = 65_536;

/// Identifies an item within the index that returned it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClusterKey {
    level: u8,
    index: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterItem {
    pub position: WorldPoint,
    pub count: u32,
    pub key: ClusterKey,
}

/// The base groups equal positions. Each lower level groups items from the level above.
#[derive(Debug)]
pub struct ClusterIndex {
    len: usize,
    // Stored from the base down, in build order.
    levels: Vec<Level>,
}

#[derive(Clone, Copy, Debug)]
struct Item {
    position: WorldPoint,
    count: u32,
    first_child: u32,
}

type GridEntry = (u64, u32);

#[derive(Debug)]
struct Level {
    items: Vec<Item>,
    // Each item's children occupy the slice ending where the next item's begins.
    children: Vec<u32>,
    grid: Vec<GridEntry>,
}

impl Level {
    fn children(&self, index: usize) -> Option<&[u32]> {
        let start = self.items.get(index)?.first_child as usize;
        let end = self
            .items
            .get(index + 1)
            .map_or(self.children.len(), |next| next.first_child as usize);
        self.children.get(start..end)
    }

    fn new(items: Vec<Item>, children: Vec<u32>, zoom: u8, work: &mut BuildWork) -> Option<Self> {
        let cells = 1u32 << zoom;
        let mut grid = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            work.step()?;
            grid.push((query_cell(item.position, cells), index as u32));
        }
        sort_chunked(&mut grid, work)?;
        Some(Self {
            items,
            children,
            grid,
        })
    }
}

impl ClusterIndex {
    /// Builds every level, skipping invalid positions and returning `None` if cancelled.
    pub fn build(positions: &[WorldPoint], stop: &dyn Fn() -> bool) -> Option<Self> {
        let mut work = BuildWork { stop, remaining: 0 };
        work.check()?;
        u32::try_from(positions.len()).ok()?;
        let base = base_level(positions, &mut work)?;
        let len = base.children.len();
        let mut levels = Vec::with_capacity(usize::from(BASE_ZOOM) + 1);
        levels.push(base);
        for zoom in (0..=CLUSTER_MAX_ZOOM).rev() {
            work.check()?;
            levels.push(cluster_level(&levels.last()?.items, zoom, &mut work)?);
        }
        work.check()?;
        Some(Self { len, levels })
    }

    /// The number of valid input positions, including duplicates.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Reads an inclusive rectangle at the chosen zoom, in cell and item order.
    pub fn query(&self, zoom: f64, min: WorldPoint, max: WorldPoint) -> Vec<ClusterItem> {
        if !zoom.is_finite() || !(min.x <= max.x && min.y <= max.y) {
            return Vec::new();
        }
        let zoom = zoom.floor().clamp(0.0, f64::from(BASE_ZOOM)) as u8;
        let Some(level) = self.level(zoom) else {
            return Vec::new();
        };
        let cells = 1u32 << zoom;
        let first = query_cell(min, cells);
        let last = query_cell(max, cells);
        let min_x = first as u32;
        let max_x = last as u32;
        let start = level.grid.partition_point(|entry| entry.0 < first);
        let end = level.grid.partition_point(|entry| entry.0 <= last);
        let mut entries = level.grid.get(start..end).unwrap_or_default();
        let mut result = Vec::new();
        let mut read = |entries: &[GridEntry]| {
            for &(_, index) in entries {
                if let Some(item) = level.items.get(index as usize)
                    && (min.x..=max.x).contains(&item.position.x)
                    && (min.y..=max.y).contains(&item.position.y)
                {
                    result.push(ClusterItem {
                        position: item.position,
                        count: item.count,
                        key: ClusterKey { level: zoom, index },
                    });
                }
            }
        };
        if min_x == 0 && max_x == cells - 1 {
            read(entries);
        } else {
            // Skip empty rows and occupied cells outside the requested columns.
            while let Some(&(key, _)) = entries.first() {
                let row = (key >> 32) as u32;
                let start = entries.partition_point(|entry| entry.0 < cell_key(min_x, row));
                let end = entries.partition_point(|entry| entry.0 <= cell_key(max_x, row));
                read(entries.get(start..end).unwrap_or_default());
                if end == 0 {
                    let next_row = cell_key(0, row + 1);
                    let next = entries.partition_point(|entry| entry.0 < next_row);
                    entries = entries.get(next..).unwrap_or_default();
                } else {
                    entries = entries.get(end..).unwrap_or_default();
                }
            }
        }
        result
    }

    /// Returns the original input indices in ascending order.
    pub fn members(&self, key: ClusterKey) -> Vec<u32> {
        let mut result = Vec::new();
        self.collect_members(key.level, key.index, &mut result);
        result.sort_unstable();
        result
    }

    /// Totals the allocated capacities of the retained vectors.
    pub fn memory_bytes(&self) -> usize {
        self.levels.capacity() * size_of::<Level>()
            + self
                .levels
                .iter()
                .map(|level| {
                    level.items.capacity() * size_of::<Item>()
                        + level.children.capacity() * size_of::<u32>()
                        + level.grid.capacity() * size_of::<GridEntry>()
                })
                .sum::<usize>()
    }

    fn level(&self, zoom: u8) -> Option<&Level> {
        self.levels.get(usize::from(BASE_ZOOM.checked_sub(zoom)?))
    }

    fn collect_members(&self, zoom: u8, index: u32, result: &mut Vec<u32>) {
        let Some(children) = self
            .level(zoom)
            .and_then(|level| level.children(index as usize))
        else {
            return;
        };
        if zoom == BASE_ZOOM {
            result.extend_from_slice(children);
        } else {
            for &child in children {
                self.collect_members(zoom + 1, child, result);
            }
        }
    }
}

fn base_level(positions: &[WorldPoint], work: &mut BuildWork) -> Option<Level> {
    let mut by_position = HashMap::new();
    let mut items: Vec<Item> = Vec::new();
    let mut assignments = Vec::new();
    for (number, &position) in positions.iter().enumerate() {
        work.step()?;
        if !(0.0..=1.0).contains(&position.x) || !(0.0..=1.0).contains(&position.y) {
            continue;
        }
        let index = *by_position
            .entry((coordinate_bits(position.x), coordinate_bits(position.y)))
            .or_insert_with(|| {
                let index = items.len() as u32;
                items.push(Item {
                    position,
                    count: 0,
                    first_child: 0,
                });
                index
            });
        items.get_mut(index as usize)?.count += 1;
        assignments.push((index, number as u32));
    }
    drop(by_position);

    // Turn the assignments into consecutive child slices in first-occurrence order.
    let mut end = 0;
    for item in &mut items {
        work.step()?;
        end += item.count;
        item.first_child = end;
    }
    let mut children = vec![0; assignments.len()];
    for (index, number) in assignments.into_iter().rev() {
        work.step()?;
        let item = items.get_mut(index as usize)?;
        item.first_child -= 1;
        *children.get_mut(item.first_child as usize)? = number;
    }
    Level::new(items, children, BASE_ZOOM, work)
}

fn coordinate_bits(coordinate: f64) -> u64 {
    if coordinate == 0.0 {
        0
    } else {
        coordinate.to_bits()
    }
}

fn cluster_level(above: &[Item], zoom: u8, work: &mut BuildWork) -> Option<Level> {
    let radius = CLUSTER_RADIUS / (TILE_SIZE * f64::from(1u32 << zoom));
    let mut grid = Vec::with_capacity(above.len());
    for (index, item) in above.iter().enumerate() {
        work.step()?;
        let (x, y) = radius_cell(item.position, radius);
        grid.push((cell_key(x, y), index as u32));
    }
    sort_chunked(&mut grid, work)?;

    let mut items = Vec::new();
    let mut children = Vec::with_capacity(above.len());
    let mut taken = vec![false; above.len()];
    let mut neighbours = Vec::new();
    for (index, seed) in above.iter().enumerate() {
        work.step()?;
        let marked = taken.get_mut(index)?;
        if *marked {
            continue;
        }
        *marked = true;
        let (x, y) = radius_cell(seed.position, radius);
        for row in y.saturating_sub(1)..=y + 1 {
            let first = cell_key(x.saturating_sub(1), row);
            let last = cell_key(x + 1, row);
            let start = grid.partition_point(|entry| entry.0 < first);
            for &(key, child) in grid.get(start..)? {
                if key > last {
                    break;
                }
                work.step()?;
                let marked = taken.get_mut(child as usize)?;
                if !*marked {
                    let other = above.get(child as usize)?;
                    let dx = other.position.x - seed.position.x;
                    let dy = other.position.y - seed.position.y;
                    if dx * dx + dy * dy <= radius * radius {
                        *marked = true;
                        neighbours.push(child);
                    }
                }
            }
        }

        let first_child = children.len() as u32;
        children.push(index as u32);
        let mut item = Item {
            first_child,
            ..*seed
        };
        if !neighbours.is_empty() {
            sort_chunked(&mut neighbours, work)?;
            let mut x = seed.position.x * f64::from(seed.count);
            let mut y = seed.position.y * f64::from(seed.count);
            for child in neighbours.drain(..) {
                work.step()?;
                let other = above.get(child as usize)?;
                x += other.position.x * f64::from(other.count);
                y += other.position.y * f64::from(other.count);
                item.count += other.count;
                children.push(child);
            }
            item.position = WorldPoint {
                x: x / f64::from(item.count),
                y: y / f64::from(item.count),
            };
        }
        items.push(item);
    }
    Level::new(items, children, zoom, work)
}

fn radius_cell(point: WorldPoint, radius: f64) -> (u32, u32) {
    ((point.x / radius) as u32, (point.y / radius) as u32)
}

fn query_cell(point: WorldPoint, cells: u32) -> u64 {
    let axis = |coordinate: f64| ((coordinate * f64::from(cells)) as u32).min(cells - 1);
    cell_key(axis(point.x), axis(point.y))
}

fn cell_key(x: u32, y: u32) -> u64 {
    (u64::from(y) << 32) | u64::from(x)
}

struct BuildWork<'a> {
    stop: &'a dyn Fn() -> bool,
    remaining: usize,
}

impl BuildWork<'_> {
    fn check(&mut self) -> Option<()> {
        if (self.stop)() {
            return None;
        }
        self.remaining = BUILD_CHUNK;
        Some(())
    }

    fn step(&mut self) -> Option<()> {
        if self.remaining == 0 {
            self.check()?;
        }
        self.remaining -= 1;
        Some(())
    }
}

fn sort_chunked<T: Copy + Ord>(values: &mut Vec<T>, work: &mut BuildWork) -> Option<()> {
    if values.len() < 2 {
        return Some(());
    }
    for chunk in values.chunks_mut(BUILD_CHUNK) {
        if chunk.len() > work.remaining {
            work.check()?;
        }
        chunk.sort_unstable();
        work.remaining -= chunk.len();
    }
    if values.len() <= BUILD_CHUNK {
        return Some(());
    }

    // Merge sorted runs in bounded pieces so sorting also observes cancellation.
    let mut merged = Vec::with_capacity(values.len());
    let mut width = BUILD_CHUNK;
    while width < values.len() {
        for pair in values.chunks(width.saturating_mul(2)) {
            let (left, right) = pair.split_at_checked(width.min(pair.len()))?;
            let mut left = left.iter().peekable();
            let mut right = right.iter().peekable();
            while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
                work.step()?;
                merged.push(*if a <= b { left.next()? } else { right.next()? });
            }
            for &value in left.chain(right) {
                work.step()?;
                merged.push(value);
            }
        }
        std::mem::swap(values, &mut merged);
        merged.clear();
        width = width.saturating_mul(2);
    }
    Some(())
}
