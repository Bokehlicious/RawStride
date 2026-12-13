mod shapefile;

use std::{
    env, fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::ExitCode,
};

use rawstride_map::{
    DataError, FillIn, LatLon, Layer, LevelIn, LineIn, MAX_LATITUDE, PlaceIn, TILE_SIZE,
    WorldPoint, simplify_line, simplify_ring, to_world, triangulate, write,
};
use shapefile::{Shape, ShapeRecord, Table, snap_coordinate};

const TOLERANCE: f64 = 1.0 / (TILE_SIZE * 128.0);
// Try one point of tolerance at each zoom from 7 to 12, then use the original.
const TOLERANCE_HALVINGS: i32 = 5;
const DETAIL_MIN_ZOOM: f32 = 8.0;
const DETAIL_FALLBACK_TOLERANCE: f64 = 1.0 / (TILE_SIZE * 131_072.0);
const MAX_FILE_SIZE: usize = 15_728_640;
const PLACES: &str = "ne_10m_populated_places";

struct Dataset {
    name: &'static str,
    base: PathBuf,
    shapes: Vec<ShapeRecord>,
    attributes: Vec<u8>,
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

impl Dataset {
    fn open(input: &Path, name: &'static str) -> Result<Self, String> {
        let base = input.join(name).join(name);
        let path = base.with_extension("shp");
        let shapes = shapefile::read_shp(&path, &read(&path)?)?;
        let attributes = read(&base.with_extension("dbf"))?;
        println!(
            "Read {} records from {name}.shp and {name}.dbf.",
            shapes.len()
        );
        Ok(Self {
            name,
            base,
            shapes,
            attributes,
        })
    }

    fn table(&self) -> Result<Table<'_>, String> {
        let table = Table::read(&self.attributes)
            .map_err(|error| format!("{}: {error}", self.base.with_extension("dbf").display()))?;
        if table.records().len() != self.shapes.len() {
            return Err(format!(
                "{}: .shp and .dbf record counts differ",
                self.base.display()
            ));
        }
        Ok(table)
    }

    fn active<'a>(
        &'a self,
        table: &'a Table<'_>,
    ) -> impl Iterator<Item = (u32, &'a Shape, &'a [u8])> {
        self.shapes
            .iter()
            .zip(table.records())
            .filter_map(|(record, row)| Some((record.number, record.shape.as_ref()?, (*row)?)))
    }

    fn project(&self, number: u32, point: LatLon) -> Result<WorldPoint, String> {
        let adjusted = LatLon {
            lon: snap_coordinate(point.lon, 180.0),
            lat: snap_coordinate(point.lat, 90.0),
        };
        to_world(adjusted).ok_or_else(|| {
            format!(
                "{} record {number}: cannot project longitude {}, latitude {}",
                self.base.with_extension("shp").display(),
                point.lon,
                point.lat
            )
        })
    }

    fn project_part(&self, number: u32, points: &[LatLon]) -> Result<Vec<WorldPoint>, String> {
        points
            .iter()
            .map(|&point| self.project(number, point))
            .collect()
    }

    fn unexpected_shape(&self, number: u32) -> String {
        format!(
            "{} record {number}: unexpected shape type",
            self.base.with_extension("shp").display()
        )
    }
}

#[derive(Clone, Copy)]
struct FillSource {
    name: &'static str,
    record: u32,
    polygon: usize,
}

struct Level {
    input: LevelIn,
    sources: Vec<FillSource>,
}

impl Level {
    fn new(min_zoom: f32, grid_zoom: u8) -> Self {
        Self {
            input: LevelIn {
                min_zoom,
                grid_zoom,
                fills: Vec::new(),
                lines: Vec::new(),
            },
            sources: Vec::new(),
        }
    }
}

fn excluded_coast(a: LatLon, b: LatLon) -> bool {
    let a_lon = snap_coordinate(a.lon, 180.0);
    (a_lon.abs() == 180.0 && a_lon == snap_coordinate(b.lon, 180.0))
        || (a.lat <= -MAX_LATITUDE && b.lat <= -MAX_LATITUDE)
}

fn add_closed_line(lines: &mut Vec<LineIn>, layer: Layer, ring: &[WorldPoint]) {
    if let Some(first) = ring.first().copied() {
        let mut points = ring.to_vec();
        points.push(first);
        lines.push(LineIn { layer, points });
    }
}

fn add_coast(
    lines: &mut Vec<LineIn>,
    geographic: &[LatLon],
    world: &[WorldPoint],
    fill_ring: &[WorldPoint],
    tolerance: Option<f64>,
) {
    let pairs = geographic.iter().zip(geographic.iter().cycle().skip(1));
    let Some(cut) = pairs.clone().position(|(&a, &b)| excluded_coast(a, b)) else {
        add_closed_line(lines, Layer::Coast, fill_ring);
        return;
    };

    // Start just past a cut so an unbroken run never wraps around the loop.
    let edges = pairs.zip(world.iter().zip(world.iter().cycle().skip(1)));
    let mut points = Vec::new();
    for ((&a, &b), (&start, &end)) in edges.cycle().skip(cut + 1).take(world.len()) {
        if excluded_coast(a, b) {
            if !points.is_empty() {
                let points = std::mem::take(&mut points);
                lines.push(LineIn {
                    layer: Layer::Coast,
                    points: if let Some(tolerance) = tolerance {
                        simplify_line(&points, tolerance)
                    } else {
                        points
                    },
                });
            }
        } else {
            if points.is_empty() {
                points.push(start);
            }
            points.push(end);
        }
    }
}

fn simplify_polygon_at(
    original: &[Vec<WorldPoint>],
    tolerance: f64,
    keep_fill: bool,
) -> Option<(Vec<Vec<WorldPoint>>, f64)> {
    let rings: Vec<_> = original
        .iter()
        .map(|ring| simplify_ring(ring, tolerance))
        .collect();
    let [outer, holes @ ..] = rings.as_slice() else {
        return None;
    };
    let triangles = triangulate(outer, holes)?;
    (!keep_fill || !triangles.is_empty()).then_some((rings, tolerance))
}

fn simplified_polygon(original: &[Vec<WorldPoint>]) -> Option<(Vec<Vec<WorldPoint>>, f64)> {
    // Let the writer triangulate the original and report any failure with its fill index.
    (0..=TOLERANCE_HALVINGS).find_map(|halvings| {
        simplify_polygon_at(original, TOLERANCE / 2.0_f64.powi(halvings), false)
    })
}

fn detail_fallback(original: &[Vec<WorldPoint>]) -> Option<(Vec<Vec<WorldPoint>>, f64)> {
    let [outer, holes @ ..] = original else {
        return None;
    };
    if triangulate(outer, holes).is_some() {
        return None;
    }
    simplify_polygon_at(original, DETAIL_FALLBACK_TOLERANCE, true)
}

fn add_polygons(
    dataset: &Dataset,
    fill_layer: Layer,
    levels: &mut [(&mut Level, bool)],
) -> Result<(), String> {
    let table = dataset.table()?;
    for (record, shape, _) in dataset.active(&table) {
        let Shape::Polygons(polygons) = shape else {
            return Err(dataset.unexpected_shape(record));
        };
        for (index, polygon) in polygons.iter().enumerate() {
            let rings = std::iter::once(&polygon.outer).chain(&polygon.holes);
            let source = FillSource {
                name: dataset.name,
                record,
                polygon: index + 1,
            };
            let projected = rings
                .clone()
                .map(|ring| dataset.project_part(record, ring))
                .collect::<Result<Vec<_>, _>>()?;
            for (level, simplified) in &mut *levels {
                let simplified_fill = if *simplified {
                    simplified_polygon(&projected)
                } else if level.input.min_zoom == DETAIL_MIN_ZOOM {
                    detail_fallback(&projected)
                } else {
                    None
                };
                let (fill_rings, tolerance) = simplified_fill.map_or_else(
                    || (projected.clone(), None),
                    |(rings, tolerance)| (rings, Some(tolerance)),
                );
                if tolerance.is_some_and(|value| value != TOLERANCE)
                    || (*simplified && tolerance.is_none())
                {
                    let choice = tolerance.map_or_else(
                        || "original geometry".into(),
                        |tolerance| format!("tolerance 1/{}", tolerance.recip()),
                    );
                    println!(
                        "Minimum zoom {}, {}.shp record {}, polygon {}: using {choice}.",
                        level.input.min_zoom, source.name, source.record, source.polygon
                    );
                }
                for ((geographic, world), ring) in rings.clone().zip(&projected).zip(&fill_rings) {
                    if fill_layer == Layer::Land {
                        add_coast(&mut level.input.lines, geographic, world, ring, tolerance);
                    } else {
                        add_closed_line(&mut level.input.lines, Layer::Shore, ring);
                    }
                }
                let mut fill_rings = fill_rings.into_iter();
                let outer = fill_rings.next().ok_or("missing outer ring")?;
                level.input.fills.push(FillIn {
                    layer: fill_layer,
                    outer,
                    holes: fill_rings.collect(),
                });
                level.sources.push(source);
            }
        }
    }
    Ok(())
}

fn add_borders(dataset: &Dataset, levels: &mut [(&mut Level, bool)]) -> Result<(), String> {
    let table = dataset.table()?;
    for (record, shape, _) in dataset.active(&table) {
        let Shape::Lines(parts) = shape else {
            return Err(dataset.unexpected_shape(record));
        };
        for part in parts {
            let points = dataset.project_part(record, part)?;
            for (level, simplified) in &mut *levels {
                level.input.lines.push(LineIn {
                    layer: Layer::Border,
                    points: if *simplified {
                        simplify_line(&points, TOLERANCE)
                    } else {
                        points.clone()
                    },
                });
            }
        }
    }
    Ok(())
}

fn read_places(dataset: &Dataset) -> Result<Vec<PlaceIn>, String> {
    let table = dataset.table()?;
    let cpg_path = dataset.base.with_extension("cpg");
    let cpg = fs::read_to_string(&cpg_path)
        .map_err(|error| format!("{}: {error}", cpg_path.display()))?;
    let dbf_path = dataset.base.with_extension("dbf");
    let field = |name| {
        table
            .field(name)
            .map_err(|error| format!("{}: {error}", dbf_path.display()))
    };
    let name = field("NAME")?;
    let zoom = field("MIN_ZOOM")?;
    let rank = field("SCALERANK")?;
    let population = field("POP_MAX")?;

    let mut places = Vec::new();
    for (record, shape, row) in dataset.active(&table) {
        let Shape::Point(point) = shape else {
            return Err(dataset.unexpected_shape(record));
        };
        let position = dataset.project(record, *point)?;
        let place = (|| {
            let name = name.text(row, &cpg)?;
            if name.len() > usize::from(u8::MAX) {
                return Err("NAME is longer than 255 bytes".into());
            }
            let min_zoom = zoom
                .number::<f32>(row)?
                .filter(|value| value.is_finite())
                .ok_or("missing or non-finite MIN_ZOOM")?;
            let rank = rank.number::<u16>(row)?.ok_or("missing SCALERANK")?;
            let population = population.number::<i64>(row)?.unwrap_or_default().max(0);
            Ok(PlaceIn {
                position,
                name: name.into(),
                min_zoom,
                rank,
                population: u32::try_from(population).map_err(|_| "POP_MAX exceeds u32")?,
            })
        })()
        .map_err(|error: String| format!("{} record {record}: {error}", dbf_path.display()))?;
        places.push(place);
    }
    Ok(places)
}

fn encode(levels: [Level; 3], places: &[PlaceIn]) -> Result<Vec<u8>, String> {
    let [overview, middle, detail] = levels;
    let sources = [overview.sources, middle.sources, detail.sources];
    let mut levels = [overview.input, middle.input, detail.input];
    loop {
        match write(&levels, places) {
            Ok(bytes) => {
                print_sizes(&bytes, &levels)?;
                return Ok(bytes);
            }
            Err(error @ DataError::TooManyPoints { level, x, y }) => {
                let input = levels.get_mut(level).ok_or_else(|| error.to_string())?;
                if input.grid_zoom == 9 {
                    return Err(format!(
                        "minimum zoom {}, grid zoom 9, cell ({x}, {y}): {error}",
                        input.min_zoom
                    ));
                }
                input.grid_zoom += 1;
                println!(
                    "Minimum zoom {} exceeded the point limit in cell ({x}, {y}). Retrying with grid zoom {}.",
                    input.min_zoom, input.grid_zoom
                );
            }
            Err(error @ DataError::Triangulation { level, fill }) => {
                let input = levels.get(level).ok_or_else(|| error.to_string())?;
                let source = sources
                    .get(level)
                    .and_then(|sources| sources.get(fill))
                    .ok_or_else(|| error.to_string())?;
                return Err(format!(
                    "minimum zoom {}, {}.shp record {}, polygon {}: {error}",
                    input.min_zoom, source.name, source.record, source.polygon
                ));
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}

fn read_array<const N: usize>(reader: &mut impl Read) -> std::io::Result<[u8; N]> {
    let mut bytes = [0; N];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

// RSMAP v1 stores each cell's payload length in the level directory. Count the
// directory bytes with their level, and the 14-byte file header separately.
fn print_sizes(bytes: &[u8], levels: &[LevelIn]) -> Result<(), String> {
    let mut directory = Cursor::new(bytes);
    let sizes = (|| {
        let header = read_array::<14>(&mut directory)?.len();
        let mut level_bytes = 0;
        for level in levels {
            let start = directory.position() as usize;
            read_array::<5>(&mut directory)?;
            let cells = u32::from_le_bytes(read_array(&mut directory)?);
            let mut payload = 0;
            for _ in 0..cells {
                read_array::<16>(&mut directory)?;
                payload += u32::from_le_bytes(read_array(&mut directory)?) as usize;
            }
            let size = directory.position() as usize - start + payload;
            level_bytes += size;
            println!(
                "Minimum zoom {}, grid zoom {}: {size} bytes.",
                level.min_zoom, level.grid_zoom
            );
        }
        Ok::<_, std::io::Error>((header, level_bytes))
    })()
    .map_err(|error| format!("reading the encoded level directory: {error}"))?;
    let (header, level_bytes) = sizes;
    let places = bytes
        .len()
        .checked_sub(header + level_bytes)
        .ok_or("encoded levels exceed the file size")?;
    println!("Places: {places} bytes.");
    println!("Header: {header} bytes.");
    println!("Total: {} bytes.", bytes.len());
    Ok(())
}

fn convert(input: &Path, output: &Path) -> Result<(), String> {
    let mut overview = Level::new(0.0, 2);
    let mut middle = Level::new(4.0, 5);
    let mut detail = Level::new(DETAIL_MIN_ZOOM, 7);
    let mut overview_levels = [(&mut overview, false)];
    let mut detailed_levels = [(&mut middle, true), (&mut detail, false)];

    add_polygons(
        &Dataset::open(input, "ne_110m_land")?,
        Layer::Land,
        &mut overview_levels,
    )?;
    add_polygons(
        &Dataset::open(input, "ne_110m_lakes")?,
        Layer::Lake,
        &mut overview_levels,
    )?;
    add_borders(
        &Dataset::open(input, "ne_110m_admin_0_boundary_lines_land")?,
        &mut overview_levels,
    )?;
    add_polygons(
        &Dataset::open(input, "ne_10m_land")?,
        Layer::Land,
        &mut detailed_levels,
    )?;
    add_polygons(
        &Dataset::open(input, "ne_10m_lakes")?,
        Layer::Lake,
        &mut detailed_levels,
    )?;
    add_borders(
        &Dataset::open(input, "ne_10m_admin_0_boundary_lines_land")?,
        &mut detailed_levels,
    )?;
    let places = read_places(&Dataset::open(input, PLACES)?)?;

    let bytes = encode([overview, middle, detail], &places)?;
    if bytes.len() > MAX_FILE_SIZE {
        return Err(format!("map exceeds the limit of {MAX_FILE_SIZE} bytes"));
    }
    if let Some(parent) = output.parent().filter(|path| !path.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    fs::write(output, &bytes).map_err(|error| format!("{}: {error}", output.display()))?;
    println!("Wrote {} bytes to {}.", bytes.len(), output.display());
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output] = args.as_slice() else {
        return Err("usage: natural-earth-convert <input folder> <output file>".into());
    };
    convert(Path::new(input), Path::new(output))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("natural-earth-convert: {error}");
            ExitCode::FAILURE
        }
    }
}
