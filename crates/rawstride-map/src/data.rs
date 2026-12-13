//! RSMAP version 1. All integers and floats are little-endian.
//! The header is RSMAP followed by a zero byte, u16 version, u16 level count,
//! and u32 place count. Each level has f32 minimum zoom, u8 grid zoom, and
//! u32 cell count. Its cells are sorted by (y, x), each with u32 x, u32 y,
//! u64 absolute payload offset, and u32 payload length.
//! After the level tables come the places: u32 x, u32 y (rounded on 0..=u32::MAX),
//! f32 minimum zoom, u16 rank, u32 population, u8 UTF-8 byte length, and name.
//! The remaining bytes are consecutive cell payloads without gaps or a trailer.
//! Within each payload, layers appear once in increasing u8 code order.
//! Land (1) and Lake (2) contain a u32 vertex count, the vertices, a u32
//! triangle count, and three u16 vertex indices per triangle. Coast (3),
//! Shore (4), and Border (5) contain a u32 piece count, then a u16 point
//! count and its points for each piece. Each vertex or point is u16 x,
//! u16 y, rounded on 0..=65535 relative to the cell's closed bounds.

use std::{collections::BTreeMap, fmt, ops::Range};

use crate::{
    WorldPoint, clip_line, clip_polygon,
    geometry::{Bounds, finite},
    triangulate,
};

const MAGIC: &[u8; 6] = b"RSMAP\0";
const VERSION: u16 = 1;
const HEADER_SIZE: usize = 14;
const LEVEL_SIZE: usize = 9;
const CELL_SIZE: usize = 20;
const PLACE_SIZE: usize = 19;
const MAX_GRID_ZOOM: u8 = 12;
const CELL_SCALE: f64 = u16::MAX as f64;
const PLACE_SCALE: f64 = u32::MAX as f64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Layer {
    Land = 1,
    Lake = 2,
    Coast = 3,
    Shore = 4,
    Border = 5,
}

impl Layer {
    fn from_code(code: u8) -> Result<Self, DataError> {
        match code {
            1 => Ok(Self::Land),
            2 => Ok(Self::Lake),
            3 => Ok(Self::Coast),
            4 => Ok(Self::Shore),
            5 => Ok(Self::Border),
            _ => Err(DataError::BadLayer),
        }
    }

    fn fill(self) -> bool {
        matches!(self, Self::Land | Self::Lake)
    }
}

#[derive(Debug)]
pub struct FillIn {
    pub layer: Layer,
    pub outer: Vec<WorldPoint>,
    pub holes: Vec<Vec<WorldPoint>>,
}

#[derive(Debug)]
pub struct LineIn {
    pub layer: Layer,
    pub points: Vec<WorldPoint>,
}

#[derive(Debug)]
pub struct LevelIn {
    pub min_zoom: f32,
    pub grid_zoom: u8,
    pub fills: Vec<FillIn>,
    pub lines: Vec<LineIn>,
}

#[derive(Debug)]
pub struct PlaceIn {
    pub position: WorldPoint,
    pub name: String,
    pub min_zoom: f32,
    pub rank: u16,
    pub population: u32,
}

#[derive(Debug)]
pub struct Place {
    pub position: WorldPoint,
    pub name: String,
    pub min_zoom: f32,
    pub rank: u16,
    pub population: u32,
}

#[derive(Debug)]
pub struct FillMesh {
    pub layer: Layer,
    pub vertices: Vec<WorldPoint>,
    pub triangles: Vec<[u16; 3]>,
}

#[derive(Debug)]
pub struct LinePiece {
    pub layer: Layer,
    pub points: Vec<WorldPoint>,
}

#[derive(Debug)]
pub struct Cell {
    pub fills: Vec<FillMesh>,
    pub lines: Vec<LinePiece>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellRef {
    pub level: usize,
    pub index: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DataError {
    Triangulation { level: usize, fill: usize },
    TooManyPoints { level: usize, x: u32, y: u32 },
    NameTooLong,
    BadLevel,
    BadPoint,
    BadPlace,
    WrongLayer,
    TooLarge,
    BadMagic,
    BadVersion,
    Truncated,
    BadCellTable,
    BadPayloadRange,
    BadLayer,
    BadPointCount,
    BadTriangleIndex,
    BadCellRef,
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Triangulation { level, fill } => {
                write!(f, "Could not triangulate fill {fill} in level {level}")
            }
            Self::TooManyPoints { level, x, y } => {
                write!(f, "Too many points in cell ({x}, {y}) of level {level}")
            }
            Self::NameTooLong => f.write_str("The place name exceeds 255 UTF-8 bytes"),
            Self::BadLevel => f.write_str("The map level zoom or grid zoom is invalid"),
            Self::BadPoint => f.write_str("A geometry point is not finite"),
            Self::BadPlace => f.write_str("The place coordinates, zoom or UTF-8 name are invalid"),
            Self::WrongLayer => f.write_str("The layer does not match the geometry type"),
            Self::TooLarge => f.write_str("The map data exceeds a format size limit"),
            Self::BadMagic => f.write_str("The RSMAP signature is missing"),
            Self::BadVersion => f.write_str("The RSMAP version is unsupported"),
            Self::Truncated => f.write_str("The map data ends before the declared records"),
            Self::BadCellTable => {
                f.write_str("The cell coordinates or cell table order are invalid")
            }
            Self::BadPayloadRange => {
                f.write_str("The cell payloads do not cover the payload area exactly")
            }
            Self::BadLayer => f.write_str("A payload layer code or layer order is invalid"),
            Self::BadPointCount => f.write_str("The payload point count is invalid"),
            Self::BadTriangleIndex => f.write_str("A triangle index is outside the vertex array"),
            Self::BadCellRef => f.write_str("The cell reference is outside the cell tables"),
        }
    }
}

impl std::error::Error for DataError {}

#[derive(Clone, Copy)]
struct GridCell {
    x: u32,
    y: u32,
    scale: f64,
}

impl GridCell {
    fn decode(self, [x, y]: [u16; 2]) -> WorldPoint {
        WorldPoint {
            x: (f64::from(self.x) + f64::from(x) / CELL_SCALE) / self.scale,
            y: (f64::from(self.y) + f64::from(y) / CELL_SCALE) / self.scale,
        }
    }

    fn encode(self, p: WorldPoint) -> [u16; 2] {
        let quantise = |value: f64, cell: u32| {
            ((value * self.scale - f64::from(cell)) * CELL_SCALE)
                .round()
                .clamp(0.0, CELL_SCALE) as u16
        };
        [quantise(p.x, self.x), quantise(p.y, self.y)]
    }

    fn bounds(self) -> (WorldPoint, WorldPoint) {
        (self.decode([0, 0]), self.decode([u16::MAX, u16::MAX]))
    }
}

#[derive(Clone, Copy)]
struct CellRange {
    x0: u32,
    x1: u32,
    y0: u32,
    y1: u32,
    scale: f64,
}

impl CellRange {
    fn at(bounds: Bounds, zoom: u8) -> Option<Self> {
        let scale = f64::from(1_u32 << zoom);
        let extent = |min: f64, max: f64| {
            if max < 0.0 || min > 1.0 {
                return None;
            }
            // An exact lower boundary also meets the cell on its left or above.
            let start = ((min * scale).ceil() - 1.0).clamp(0.0, scale - 1.0);
            let end = (max * scale).floor().clamp(0.0, scale - 1.0);
            Some((start as u32, end as u32))
        };
        let (x0, x1) = extent(bounds.min.x, bounds.max.x)?;
        let (y0, y1) = extent(bounds.min.y, bounds.max.y)?;
        Some(Self {
            x0,
            x1,
            y0,
            y1,
            scale,
        })
    }

    fn cells(self) -> impl Iterator<Item = GridCell> {
        (self.y0..=self.y1).flat_map(move |y| {
            (self.x0..=self.x1).map(move |x| GridCell {
                x,
                y,
                scale: self.scale,
            })
        })
    }
}

type QuantisedPoint = [u16; 2];
type Triangle = [QuantisedPoint; 3];

#[derive(Default)]
struct CellGeometry {
    fills: BTreeMap<u8, Vec<Triangle>>,
    lines: BTreeMap<u8, Vec<Vec<QuantisedPoint>>>,
}

fn has_area([[ax, ay], [bx, by], [cx, cy]]: Triangle) -> bool {
    let (ax, ay) = (i64::from(ax), i64::from(ay));
    (i64::from(bx) - ax) * (i64::from(cy) - ay) != (i64::from(by) - ay) * (i64::from(cx) - ax)
}

fn add_fills(
    level: &LevelIn,
    number: usize,
    cells: &mut BTreeMap<(u32, u32), CellGeometry>,
) -> Result<(), DataError> {
    for (fill_index, fill) in level.fills.iter().enumerate() {
        if !fill.layer.fill() {
            return Err(DataError::WrongLayer);
        }
        let points: Vec<_> = fill
            .outer
            .iter()
            .chain(fill.holes.iter().flatten())
            .copied()
            .collect();
        if !points.iter().copied().all(finite) {
            return Err(DataError::BadPoint);
        }
        let error = || DataError::Triangulation {
            level: number,
            fill: fill_index,
        };
        for [a, b, c] in triangulate(&fill.outer, &fill.holes).ok_or_else(error)? {
            let at = |i| points.get(i as usize).copied().ok_or_else(error);
            let triangle = [at(a)?, at(b)?, at(c)?];
            let Some(range) =
                Bounds::enclosing(&triangle).and_then(|b| CellRange::at(b, level.grid_zoom))
            else {
                continue;
            };
            for cell in range.cells() {
                let (min, max) = cell.bounds();
                if let [first, rest @ ..] = clip_polygon(&triangle, min, max).as_slice() {
                    let first = cell.encode(*first);
                    for pair in rest.windows(2) {
                        if let &[a, b] = pair {
                            let quantised = [first, cell.encode(a), cell.encode(b)];
                            if has_area(quantised) {
                                cells
                                    .entry((cell.y, cell.x))
                                    .or_default()
                                    .fills
                                    .entry(fill.layer as u8)
                                    .or_default()
                                    .push(quantised);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn add_lines(
    level: &LevelIn,
    cells: &mut BTreeMap<(u32, u32), CellGeometry>,
) -> Result<(), DataError> {
    for line in &level.lines {
        if line.layer.fill() {
            return Err(DataError::WrongLayer);
        }
        if !line.points.iter().copied().all(finite) {
            return Err(DataError::BadPoint);
        }
        let Some(range) =
            Bounds::enclosing(&line.points).and_then(|b| CellRange::at(b, level.grid_zoom))
        else {
            continue;
        };
        for cell in range.cells() {
            let (min, max) = cell.bounds();
            let pieces = clip_line(&line.points, min, max);
            if !pieces.is_empty() {
                cells
                    .entry((cell.y, cell.x))
                    .or_default()
                    .lines
                    .entry(line.layer as u8)
                    .or_default()
                    .extend(
                        pieces
                            .into_iter()
                            .map(|piece| piece.into_iter().map(|p| cell.encode(p)).collect()),
                    );
            }
        }
    }
    Ok(())
}

fn put_count(bytes: &mut Vec<u8>, count: usize) -> Result<(), DataError> {
    bytes.extend(
        u32::try_from(count)
            .map_err(|_| DataError::TooLarge)?
            .to_le_bytes(),
    );
    Ok(())
}

fn put_point(bytes: &mut Vec<u8>, [x, y]: QuantisedPoint) {
    bytes.extend(x.to_le_bytes());
    bytes.extend(y.to_le_bytes());
}

impl CellGeometry {
    fn encode(self, level: usize, x: u32, y: u32) -> Result<Vec<u8>, DataError> {
        let limit = usize::from(u16::MAX);
        let too_many = || DataError::TooManyPoints { level, x, y };
        // Finish counting and deduplicating both kinds of geometry before
        // emitting this cell's payload.
        let mut meshes = Vec::new();
        for (code, triangles) in self.fills {
            let mut vertices: Vec<_> = triangles.iter().flatten().copied().collect();
            vertices.sort_unstable();
            vertices.dedup();
            if vertices.len() > limit {
                return Err(too_many());
            }
            meshes.push((code, vertices, triangles));
        }
        if self
            .lines
            .values()
            .flatten()
            .any(|piece| piece.len() > limit)
        {
            return Err(too_many());
        }
        let mut bytes = Vec::new();
        for (code, vertices, triangles) in meshes {
            bytes.push(code);
            put_count(&mut bytes, vertices.len())?;
            for &point in &vertices {
                put_point(&mut bytes, point);
            }
            put_count(&mut bytes, triangles.len())?;
            for point in triangles.into_iter().flatten() {
                let i = vertices
                    .binary_search(&point)
                    .map_err(|_| DataError::BadTriangleIndex)?;
                let i = u16::try_from(i).map_err(|_| too_many())?;
                bytes.extend(i.to_le_bytes());
            }
        }
        for (code, pieces) in self.lines {
            bytes.push(code);
            put_count(&mut bytes, pieces.len())?;
            for piece in pieces {
                let count = u16::try_from(piece.len()).map_err(|_| too_many())?;
                bytes.extend(count.to_le_bytes());
                for point in piece {
                    put_point(&mut bytes, point);
                }
            }
        }
        Ok(bytes)
    }
}

fn valid_level(min_zoom: f32, grid_zoom: u8, previous: Option<f32>) -> bool {
    grid_zoom <= MAX_GRID_ZOOM
        && min_zoom.is_finite()
        && previous.is_none_or(|last| last < min_zoom)
}

fn encode_places(places: &[PlaceIn]) -> Result<Vec<u8>, DataError> {
    let mut bytes = Vec::new();
    for place in places {
        if !finite(place.position) || !place.min_zoom.is_finite() {
            return Err(DataError::BadPlace);
        }
        let name_len = u8::try_from(place.name.len()).map_err(|_| DataError::NameTooLong)?;
        for coordinate in [place.position.x, place.position.y] {
            let q = (coordinate * PLACE_SCALE).round().clamp(0.0, PLACE_SCALE) as u32;
            bytes.extend(q.to_le_bytes());
        }
        bytes.extend(place.min_zoom.to_le_bytes());
        bytes.extend(place.rank.to_le_bytes());
        bytes.extend(place.population.to_le_bytes());
        bytes.push(name_len);
        bytes.extend(place.name.as_bytes());
    }
    Ok(bytes)
}

#[derive(Debug)]
struct CellEntry {
    x: u32,
    y: u32,
    payload: Range<usize>,
}

#[derive(Debug)]
struct Level {
    min_zoom: f32,
    grid_zoom: u8,
    cells: Vec<CellEntry>,
}

/// The map's tables and places, with cell payloads borrowed from the input.
#[derive(Debug)]
pub struct MapData<'a> {
    bytes: &'a [u8],
    levels: Vec<Level>,
    places: Vec<Place>,
}

struct Input<'a> {
    remaining: &'a [u8],
}

impl<'a> Input<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], DataError> {
        let (bytes, rest) = self
            .remaining
            .split_at_checked(len)
            .ok_or(DataError::Truncated)?;
        self.remaining = rest;
        Ok(bytes)
    }

    fn number<T, const N: usize>(&mut self, decode: fn([u8; N]) -> T) -> Result<T, DataError> {
        let bytes = self.take(N)?.try_into().map_err(|_| DataError::Truncated)?;
        Ok(decode(bytes))
    }

    fn check_records(&self, count: usize, record_size: usize) -> Result<(), DataError> {
        if count
            .checked_mul(record_size)
            .is_none_or(|len| len > self.remaining.len())
        {
            return Err(DataError::Truncated);
        }
        Ok(())
    }

    fn count(&mut self, record_size: usize) -> Result<usize, DataError> {
        let count =
            usize::try_from(self.number(u32::from_le_bytes)?).map_err(|_| DataError::TooLarge)?;
        self.check_records(count, record_size)?;
        Ok(count)
    }

    fn point(&mut self, cell: GridCell) -> Result<WorldPoint, DataError> {
        Ok(cell.decode([
            self.number(u16::from_le_bytes)?,
            self.number(u16::from_le_bytes)?,
        ]))
    }
}

fn read_level(
    input: &mut Input<'_>,
    file_len: usize,
    previous: Option<f32>,
) -> Result<Level, DataError> {
    let min_zoom = input.number(f32::from_le_bytes)?;
    let grid_zoom = input.number(u8::from_le_bytes)?;
    if !valid_level(min_zoom, grid_zoom, previous) {
        return Err(DataError::BadLevel);
    }
    let count = input.count(CELL_SIZE)?;
    let mut cells = Vec::with_capacity(count);
    let extent = 1_u32 << grid_zoom;
    let mut previous_cell = None;
    for _ in 0..count {
        let x = input.number(u32::from_le_bytes)?;
        let y = input.number(u32::from_le_bytes)?;
        if x >= extent || y >= extent || previous_cell.is_some_and(|last| last >= (y, x)) {
            return Err(DataError::BadCellTable);
        }
        previous_cell = Some((y, x));
        let offset = usize::try_from(input.number(u64::from_le_bytes)?)
            .map_err(|_| DataError::BadPayloadRange)?;
        let len = usize::try_from(input.number(u32::from_le_bytes)?)
            .map_err(|_| DataError::BadPayloadRange)?;
        let end = offset
            .checked_add(len)
            .filter(|&end| len != 0 && end <= file_len)
            .ok_or(DataError::BadPayloadRange)?;
        cells.push(CellEntry {
            x,
            y,
            payload: offset..end,
        });
    }
    Ok(Level {
        min_zoom,
        grid_zoom,
        cells,
    })
}

fn read_place(input: &mut Input<'_>) -> Result<Place, DataError> {
    let x = f64::from(input.number(u32::from_le_bytes)?) / PLACE_SCALE;
    let y = f64::from(input.number(u32::from_le_bytes)?) / PLACE_SCALE;
    let min_zoom = input.number(f32::from_le_bytes)?;
    if !min_zoom.is_finite() {
        return Err(DataError::BadPlace);
    }
    let rank = input.number(u16::from_le_bytes)?;
    let population = input.number(u32::from_le_bytes)?;
    let len = usize::from(input.number(u8::from_le_bytes)?);
    let name = std::str::from_utf8(input.take(len)?)
        .map_err(|_| DataError::BadPlace)?
        .to_owned();
    Ok(Place {
        position: WorldPoint { x, y },
        name,
        min_zoom,
        rank,
        population,
    })
}

impl<'a> MapData<'a> {
    /// Read the tables and places. Cell contents are checked when decoded.
    pub fn read(bytes: &'a [u8]) -> Result<Self, DataError> {
        let mut input = Input { remaining: bytes };
        if input.take(MAGIC.len())? != MAGIC {
            return Err(DataError::BadMagic);
        }
        if input.number(u16::from_le_bytes)? != VERSION {
            return Err(DataError::BadVersion);
        }
        let level_count = usize::from(input.number(u16::from_le_bytes)?);
        let place_count = input.count(PLACE_SIZE)?;
        input.check_records(level_count, LEVEL_SIZE)?;
        let mut levels = Vec::with_capacity(level_count);
        let mut previous = None;
        for _ in 0..level_count {
            let level = read_level(&mut input, bytes.len(), previous)?;
            previous = Some(level.min_zoom);
            levels.push(level);
        }
        input.check_records(place_count, PLACE_SIZE)?;
        let mut places = Vec::with_capacity(place_count);
        for _ in 0..place_count {
            places.push(read_place(&mut input)?);
        }

        let mut ranges: Vec<_> = levels
            .iter()
            .flat_map(|level| &level.cells)
            .map(|cell| &cell.payload)
            .collect();
        ranges.sort_unstable_by_key(|range| range.start);
        let mut offset = bytes.len() - input.remaining.len();
        for range in ranges {
            if range.start != offset {
                return Err(DataError::BadPayloadRange);
            }
            offset = range.end;
        }
        if offset != bytes.len() {
            return Err(DataError::BadPayloadRange);
        }
        Ok(Self {
            bytes,
            levels,
            places,
        })
    }

    pub fn level_count(&self) -> usize {
        self.levels.len()
    }

    pub fn level_min_zoom(&self, level: usize) -> Option<f32> {
        self.levels.get(level).map(|level| level.min_zoom)
    }

    pub fn level_for_zoom(&self, zoom: f64) -> Option<usize> {
        self.levels
            .partition_point(|level| f64::from(level.min_zoom) <= zoom)
            .checked_sub(1)
    }

    pub fn cells_intersecting(
        &self,
        level: usize,
        min: WorldPoint,
        max: WorldPoint,
    ) -> Vec<CellRef> {
        let Some(table) = self.levels.get(level) else {
            return Vec::new();
        };
        let Some(range) = Bounds::new(min, max).and_then(|b| CellRange::at(b, table.grid_zoom))
        else {
            return Vec::new();
        };
        let start = table.cells.partition_point(|cell| cell.y < range.y0);
        table
            .cells
            .iter()
            .enumerate()
            .skip(start)
            .take_while(|(_, cell)| cell.y <= range.y1)
            .filter(|(_, cell)| (range.x0..=range.x1).contains(&cell.x))
            .map(|(index, _)| CellRef { level, index })
            .collect()
    }

    pub fn cell(&self, cell: CellRef) -> Result<Cell, DataError> {
        let level = self.levels.get(cell.level).ok_or(DataError::BadCellRef)?;
        let entry = level.cells.get(cell.index).ok_or(DataError::BadCellRef)?;
        let remaining = self
            .bytes
            .get(entry.payload.clone())
            .ok_or(DataError::BadPayloadRange)?;
        let grid = GridCell {
            x: entry.x,
            y: entry.y,
            scale: f64::from(1_u32 << level.grid_zoom),
        };
        let mut input = Input { remaining };
        let mut decoded = Cell {
            fills: Vec::new(),
            lines: Vec::new(),
        };
        let mut previous = 0;
        while !input.remaining.is_empty() {
            let code = input.number(u8::from_le_bytes)?;
            let layer = Layer::from_code(code)?;
            if code <= previous {
                return Err(DataError::BadLayer);
            }
            previous = code;
            if layer.fill() {
                let count = input.count(4)?;
                if count > usize::from(u16::MAX) {
                    return Err(DataError::BadPointCount);
                }
                let mut vertices = Vec::with_capacity(count);
                for _ in 0..count {
                    vertices.push(input.point(grid)?);
                }
                let triangle_count = input.count(6)?;
                let mut triangles = Vec::with_capacity(triangle_count);
                for _ in 0..triangle_count {
                    let mut triangle = [0; 3];
                    for index in &mut triangle {
                        *index = input.number(u16::from_le_bytes)?;
                        if usize::from(*index) >= count {
                            return Err(DataError::BadTriangleIndex);
                        }
                    }
                    triangles.push(triangle);
                }
                decoded.fills.push(FillMesh {
                    layer,
                    vertices,
                    triangles,
                });
            } else {
                // A piece has a two-byte count and at least two four-byte points.
                let piece_count = input.count(10)?;
                decoded.lines.reserve(piece_count);
                for _ in 0..piece_count {
                    let count = usize::from(input.number(u16::from_le_bytes)?);
                    if count < 2 {
                        return Err(DataError::BadPointCount);
                    }
                    input.check_records(count, 4)?;
                    let mut points = Vec::with_capacity(count);
                    for _ in 0..count {
                        points.push(input.point(grid)?);
                    }
                    decoded.lines.push(LinePiece { layer, points });
                }
            }
        }
        Ok(decoded)
    }

    pub fn places(&self) -> &[Place] {
        &self.places
    }
}

/// Encode map levels and places as RSMAP version 1.
pub fn write(levels: &[LevelIn], places: &[PlaceIn]) -> Result<Vec<u8>, DataError> {
    let mut bytes = Vec::new();
    bytes.extend(MAGIC);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(
        u16::try_from(levels.len())
            .map_err(|_| DataError::TooLarge)?
            .to_le_bytes(),
    );
    put_count(&mut bytes, places.len())?;
    let places = encode_places(places)?;
    let mut previous = None;
    let mut tables = Vec::new();
    let mut payload_start = HEADER_SIZE as u64 + places.len() as u64;
    for (number, level) in levels.iter().enumerate() {
        if !valid_level(level.min_zoom, level.grid_zoom, previous) {
            return Err(DataError::BadLevel);
        }
        previous = Some(level.min_zoom);
        let mut cells = BTreeMap::new();
        add_fills(level, number, &mut cells)?;
        add_lines(level, &mut cells)?;
        let table_size = LEVEL_SIZE as u64 + CELL_SIZE as u64 * cells.len() as u64;
        payload_start = payload_start
            .checked_add(table_size)
            .ok_or(DataError::TooLarge)?;
        let mut table = Vec::new();
        for ((y, x), geometry) in cells {
            table.push((x, y, geometry.encode(number, x, y)?));
        }
        tables.push(table);
    }
    let mut payload = Vec::new();
    for (level, table) in levels.iter().zip(tables) {
        bytes.extend(level.min_zoom.to_le_bytes());
        bytes.push(level.grid_zoom);
        put_count(&mut bytes, table.len())?;
        for (x, y, data) in table {
            let offset = payload_start
                .checked_add(payload.len() as u64)
                .ok_or(DataError::TooLarge)?;
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
            bytes.extend(offset.to_le_bytes());
            put_count(&mut bytes, data.len())?;
            payload.extend(data);
        }
    }
    bytes.extend(places);
    bytes.extend(payload);
    Ok(bytes)
}
