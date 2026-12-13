use std::{path::Path, str::FromStr};

use rawstride_map::LatLon;

#[derive(Debug, PartialEq)]
pub(crate) struct Polygon {
    pub outer: Vec<LatLon>,
    pub holes: Vec<Vec<LatLon>>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Shape {
    Point(LatLon),
    Lines(Vec<Vec<LatLon>>),
    Polygons(Vec<Polygon>),
}

#[derive(Debug)]
pub(crate) struct ShapeRecord {
    pub number: u32,
    pub shape: Option<Shape>,
}

// Natural Earth has coordinates a few floating-point steps beyond the
// antimeridian and the poles.
pub(crate) fn snap_coordinate(value: f64, limit: f64) -> f64 {
    if (value.abs() - limit).abs() <= 1e-10 {
        limit.copysign(value)
    } else {
        value
    }
}

fn array<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], String> {
    let (value, rest) = bytes.split_first_chunk().ok_or("truncated data")?;
    *bytes = rest;
    Ok(*value)
}

fn take<'a>(bytes: &mut &'a [u8], length: usize) -> Result<&'a [u8], String> {
    let (value, rest) = bytes.split_at_checked(length).ok_or("truncated data")?;
    *bytes = rest;
    Ok(value)
}

fn word_length(bytes: &mut &[u8]) -> Result<usize, String> {
    (u32::from_be_bytes(array(bytes)?) as usize)
        .checked_mul(2)
        .ok_or_else(|| "word length overflows".into())
}

fn point(bytes: &mut &[u8]) -> Result<LatLon, String> {
    let lon = f64::from_le_bytes(array(bytes)?);
    let lat = f64::from_le_bytes(array(bytes)?);
    if lon.is_finite() && lat.is_finite() {
        Ok(LatLon { lat, lon })
    } else {
        Err("non-finite coordinate".into())
    }
}

fn bounds(bytes: &mut &[u8]) -> Result<(), String> {
    point(bytes)?;
    point(bytes)?;
    Ok(())
}

pub(crate) fn read_shp(path: &Path, bytes: &[u8]) -> Result<Vec<ShapeRecord>, String> {
    read_shapes(bytes).map_err(|error| format!("{}: {error}", path.display()))
}

fn read_shapes(mut bytes: &[u8]) -> Result<Vec<ShapeRecord>, String> {
    let file_length = bytes.len();
    let mut header = take(&mut bytes, 100)?;
    if u32::from_be_bytes(array(&mut header)?) != 9994 {
        return Err("invalid shapefile code".into());
    }
    take(&mut header, 20)?;
    if word_length(&mut header)? != file_length {
        return Err("shapefile length differs from its header".into());
    }
    if u32::from_le_bytes(array(&mut header)?) != 1000 {
        return Err("unsupported shapefile version".into());
    }
    let shape_type = u32::from_le_bytes(array(&mut header)?);
    bounds(&mut header)?;

    let mut records = Vec::new();
    while !bytes.is_empty() {
        let number =
            u32::from_be_bytes(array(&mut bytes).map_err(|error| {
                format!("record header after {} records: {error}", records.len())
            })?);
        let shape = (|| {
            let length = word_length(&mut bytes)?;
            read_shape(take(&mut bytes, length)?)
        })()
        .map_err(|error: String| format!("record {number}: {error}"))?;
        records.push(ShapeRecord { number, shape });
    }
    if !matches!(shape_type, 0 | 1 | 3 | 5) {
        return Err(format!("unsupported header shape type {shape_type}"));
    }
    Ok(records)
}

fn read_shape(mut bytes: &[u8]) -> Result<Option<Shape>, String> {
    let shape = match u32::from_le_bytes(array(&mut bytes)?) {
        0 => None,
        1 => Some(Shape::Point(point(&mut bytes)?)),
        3 => Some(Shape::Lines(read_parts(&mut bytes, 2)?)),
        5 => Some(Shape::Polygons(read_polygons(read_parts(&mut bytes, 4)?)?)),
        kind => return Err(format!("unsupported shape type {kind}")),
    };
    if !bytes.is_empty() {
        return Err("unexpected bytes after shape".into());
    }
    Ok(shape)
}

fn read_parts(bytes: &mut &[u8], minimum: usize) -> Result<Vec<Vec<LatLon>>, String> {
    bounds(bytes)?;
    let part_count = u32::from_le_bytes(array(bytes)?) as usize;
    let point_count = u32::from_le_bytes(array(bytes)?) as usize;
    let index_size = part_count.checked_mul(4).ok_or("part table is too large")?;
    let mut indices = take(bytes, index_size)?;
    if part_count == 0 || point_count.checked_mul(16) != Some(bytes.len()) {
        return Err("invalid part or point count".into());
    }

    let mut start = u32::from_le_bytes(array(&mut indices)?) as usize;
    if start != 0 {
        return Err("first part must start at point 0".into());
    }
    let mut parts = Vec::with_capacity(part_count);
    for part in 0..part_count {
        let end = if part + 1 == part_count {
            point_count
        } else {
            u32::from_le_bytes(array(&mut indices)?) as usize
        };
        let length = end
            .checked_sub(start)
            .filter(|&length| length >= minimum && end <= point_count)
            .ok_or_else(|| format!("invalid point range for part {}", part + 1))?;
        let points = (0..length)
            .map(|_| point(bytes))
            .collect::<Result<Vec<_>, _>>()?;
        parts.push(points);
        start = end;
    }
    Ok(parts)
}

#[derive(Clone, Copy)]
struct RingBounds {
    min: LatLon,
    max: LatLon,
}

impl RingBounds {
    fn enclosing(points: &[LatLon]) -> Option<Self> {
        let (&first, rest) = points.split_first()?;
        let mut bounds = Self {
            min: first,
            max: first,
        };
        for &point in rest {
            bounds.min.lon = bounds.min.lon.min(point.lon);
            bounds.min.lat = bounds.min.lat.min(point.lat);
            bounds.max.lon = bounds.max.lon.max(point.lon);
            bounds.max.lat = bounds.max.lat.max(point.lat);
        }
        Some(bounds)
    }

    fn contains(self, point: LatLon) -> bool {
        (self.min.lon..=self.max.lon).contains(&point.lon)
            && (self.min.lat..=self.max.lat).contains(&point.lat)
    }

    fn intersects(self, a: LatLon, b: LatLon) -> bool {
        a.lon.min(b.lon) <= self.max.lon
            && a.lon.max(b.lon) >= self.min.lon
            && a.lat.min(b.lat) <= self.max.lat
            && a.lat.max(b.lat) >= self.min.lat
    }
}

fn cross(origin: LatLon, a: LatLon, b: LatLon) -> f64 {
    (a.lon - origin.lon) * (b.lat - origin.lat) - (a.lat - origin.lat) * (b.lon - origin.lon)
}

fn ring_edges(ring: &[LatLon]) -> impl Iterator<Item = (LatLon, LatLon)> + '_ {
    let points = ring.iter().copied();
    points.clone().zip(points.cycle().skip(1))
}

fn on_segment(a: LatLon, b: LatLon, p: LatLon) -> bool {
    (a.lon.min(b.lon)..=a.lon.max(b.lon)).contains(&p.lon)
        && (a.lat.min(b.lat)..=a.lat.max(b.lat)).contains(&p.lat)
}

fn segments_meet(a: LatLon, b: LatLon, c: LatLon, d: LatLon) -> bool {
    let sided = |a, b, p, q| {
        let p_side = cross(a, b, p);
        let q_side = cross(a, b, q);
        (
            p_side == 0.0 && on_segment(a, b, p),
            q_side == 0.0 && on_segment(a, b, q),
            (p_side > 0.0 && q_side < 0.0) || (p_side < 0.0 && q_side > 0.0),
        )
    };
    let (c_on_ab, d_on_ab, opposite_cd) = sided(a, b, c, d);
    let (a_on_cd, b_on_cd, opposite_ab) = sided(c, d, a, b);
    c_on_ab || d_on_ab || a_on_cd || b_on_cd || (opposite_cd && opposite_ab)
}

fn contains_hole(outer: &[LatLon], hole: &[LatLon], bounds: RingBounds) -> bool {
    let Some(&reference) = hole.first() else {
        return false;
    };
    let mut inside = false;
    for (a, b) in ring_edges(outer) {
        if (a.lat > reference.lat) != (b.lat > reference.lat) {
            let lon = a.lon + (reference.lat - a.lat) / (b.lat - a.lat) * (b.lon - a.lon);
            if lon > reference.lon {
                inside = !inside;
            }
        }
        if bounds.intersects(a, b) && ring_edges(hole).any(|(c, d)| segments_meet(a, b, c, d)) {
            return false;
        }
    }
    inside
}

fn read_polygons(parts: Vec<Vec<LatLon>>) -> Result<Vec<Polygon>, String> {
    let mut polygons = Vec::new();
    let mut holes = Vec::new();
    for (index, mut ring) in parts.into_iter().enumerate() {
        let &first = ring.first().ok_or("polygon ring is empty")?;
        if Some(&first) != ring.last() {
            return Err("polygon ring is not closed".into());
        }
        ring.pop();
        let area: f64 = ring_edges(&ring).map(|(a, b)| cross(first, a, b)).sum();
        if !area.is_finite() || area == 0.0 {
            return Err("polygon ring has no orientation".into());
        }
        let bounds = RingBounds::enclosing(&ring).ok_or("polygon ring is empty")?;
        if area < 0.0 {
            polygons.push((
                Polygon {
                    outer: ring,
                    holes: Vec::new(),
                },
                bounds,
                -area,
            ));
        } else {
            holes.push((index + 1, ring, bounds));
        }
    }
    for (part, hole, hole_bounds) in holes {
        let (polygon, _, _) = polygons
            .iter_mut()
            .filter(|(polygon, bounds, _)| {
                bounds.contains(hole_bounds.min)
                    && bounds.contains(hole_bounds.max)
                    && contains_hole(&polygon.outer, &hole, hole_bounds)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .ok_or_else(|| format!("hole in part {part} has no enclosing outer ring"))?;
        polygon.holes.push(hole);
    }
    Ok(polygons
        .into_iter()
        .map(|(polygon, _, _)| polygon)
        .collect())
}

#[derive(Debug)]
pub(crate) struct Field {
    name: String,
    kind: u8,
    offset: usize,
    length: usize,
}

impl Field {
    fn value<'a>(&self, record: &'a [u8]) -> Result<&'a str, String> {
        let bytes = record
            .get(self.offset..self.offset + self.length)
            .ok_or_else(|| format!("truncated field {}", self.name))?;
        std::str::from_utf8(bytes)
            .map(str::trim)
            .map_err(|error| format!("invalid UTF-8 in {}: {error}", self.name))
    }

    pub fn text<'a>(&self, record: &'a [u8], cpg: &str) -> Result<&'a str, String> {
        if self.kind != b'C' {
            return Err(format!("{} is not a text field", self.name));
        }
        if !cpg.trim().eq_ignore_ascii_case("UTF-8") {
            return Err(format!("{} requires a UTF-8 .cpg", self.name));
        }
        self.value(record)
    }

    pub fn number<T: FromStr>(&self, record: &[u8]) -> Result<Option<T>, String> {
        if !matches!(self.kind, b'N' | b'F') {
            return Err(format!("{} is not a number field", self.name));
        }
        let value = self.value(record)?;
        match value {
            "" | "*" => Ok(None),
            _ => value
                .parse()
                .map(Some)
                .map_err(|_| format!("invalid number in {}: {value}", self.name)),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Table<'a> {
    fields: Vec<Field>,
    records: Vec<Option<&'a [u8]>>,
}

impl<'a> Table<'a> {
    pub fn read(mut bytes: &'a [u8]) -> Result<Self, String> {
        let mut header = take(&mut bytes, 32)?;
        if array::<1>(&mut header)? != [3] {
            return Err("unsupported dBASE version".into());
        }
        take(&mut header, 3)?;
        let count = u32::from_le_bytes(array(&mut header)?) as usize;
        let header_length = usize::from(u16::from_le_bytes(array(&mut header)?));
        let record_length = usize::from(u16::from_le_bytes(array(&mut header)?));
        let mut descriptors = take(
            &mut bytes,
            header_length
                .checked_sub(32)
                .ok_or("invalid header length")?,
        )?;

        let mut fields = Vec::new();
        let mut offset = 1;
        while descriptors != [0x0d] {
            let mut field = take(&mut descriptors, 32)?;
            let name = array::<11>(&mut field)?;
            let mut name = name.split(|&byte| byte == 0);
            let name = std::str::from_utf8(name.next().ok_or("missing field name")?)
                .map_err(|_| "invalid field name")?;
            let [kind] = array(&mut field)?;
            take(&mut field, 4)?;
            let [length] = array(&mut field)?;
            let length = usize::from(length);
            if name.is_empty() || length == 0 || offset + length > record_length {
                return Err("invalid field name or length".into());
            }
            fields.push(Field {
                name: name.into(),
                kind,
                offset,
                length,
            });
            offset += length;
        }
        if offset != record_length {
            return Err("fields do not match the record length".into());
        }

        let length = count
            .checked_mul(record_length)
            .ok_or("record data is too large")?;
        let rows = take(&mut bytes, length)?;
        // ne_110m_land omits the end marker after its last complete record.
        if !matches!(bytes, [] | [0x1a]) {
            return Err("invalid dBASE end marker".into());
        }
        let records = rows
            .chunks_exact(record_length)
            .enumerate()
            .map(|(index, record)| match record.first() {
                Some(b' ') => Ok(Some(record)),
                Some(b'*') => Ok(None),
                _ => Err(format!("record {}: invalid deletion flag", index + 1)),
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { fields, records })
    }

    pub fn field(&self, name: &str) -> Result<&Field, String> {
        self.fields
            .iter()
            .find(|field| field.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("missing field {name}"))
    }

    pub fn records(&self) -> &[Option<&'a [u8]>] {
        &self.records
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DETAIL_FALLBACK_TOLERANCE, TOLERANCE, detail_fallback, simplified_polygon};
    use rawstride_map::{WorldPoint, simplify_ring, triangulate};

    fn polygon_with_bulge(depth: f64, scale: f64) -> [Vec<WorldPoint>; 2] {
        let ring = |points: &[[f64; 2]]| {
            points
                .iter()
                .map(|&[x, y]| WorldPoint {
                    x: 0.5 + x * scale,
                    y: 0.5 + y * scale,
                })
                .collect()
        };
        [
            ring(&[
                [0.0, 0.0],
                [12.0, 0.0],
                [12.0, 12.0],
                [0.0, 12.0],
                [0.0, 10.0],
                [-depth, 8.0],
                [-depth, 4.0],
                [0.0, 2.0],
            ]),
            ring(&[
                [-depth / 2.0, 5.0],
                [3.5, 5.0],
                [3.5, 7.0],
                [-depth / 2.0, 7.0],
            ]),
        ]
    }

    #[test]
    fn simplified_polygon_retries_when_the_outer_ring_excludes_a_hole() {
        let original = polygon_with_bulge(0.75, TOLERANCE);
        let [outer, hole] = original
            .each_ref()
            .map(|ring| simplify_ring(ring, TOLERANCE));
        assert!(triangulate(&outer, &[hole]).is_none());
        let (rings, tolerance) = simplified_polygon(&original).unwrap();
        assert!(tolerance < TOLERANCE);
        assert!(triangulate(&rings[0], &rings[1..]).is_some());
    }

    #[test]
    fn simplified_polygon_falls_back_to_original_when_all_tolerances_fail() {
        let original = polygon_with_bulge(0.01, TOLERANCE);
        assert!(simplified_polygon(&original).is_none());
        assert!(triangulate(&original[0], &original[1..]).is_some());
    }

    #[test]
    fn detail_fallback_only_simplifies_when_the_original_fails() {
        let valid = polygon_with_bulge(0.75, DETAIL_FALLBACK_TOLERANCE);
        assert!(detail_fallback(&valid).is_none());
        let invalid = polygon_with_bulge(-0.75, DETAIL_FALLBACK_TOLERANCE);
        assert!(triangulate(&invalid[0], &invalid[1..]).is_none());
        let (rings, tolerance) = detail_fallback(&invalid).unwrap();
        assert_eq!(tolerance, DETAIL_FALLBACK_TOLERANCE);
        assert!(triangulate(&rings[0], &rings[1..]).is_some());
    }

    #[test]
    fn rounding_is_limited_to_the_antimeridian_and_poles() {
        assert_eq!(snap_coordinate(180.000_000_000_000_14, 180.0), 180.0);
        assert_eq!(snap_coordinate(-179.999_999_999_999_9, 180.0), -180.0);
        assert_eq!(snap_coordinate(180.000_000_001, 180.0), 180.000_000_001);
        assert_eq!(snap_coordinate(-179.999_999_999, 180.0), -179.999_999_999);
        assert_eq!(snap_coordinate(-90.000_000_000_000_03, 90.0), -90.0);
        assert_eq!(snap_coordinate(90.000_000_001, 90.0), 90.000_000_001);
    }

    fn coordinates(points: &[[f64; 2]]) -> Vec<u8> {
        points
            .iter()
            .flatten()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    fn parts(kind: u32, parts: &[&[[f64; 2]]]) -> Vec<u8> {
        let mut bytes = kind.to_le_bytes().to_vec();
        bytes.extend([0; 32]);
        bytes.extend((parts.len() as u32).to_le_bytes());
        bytes.extend((parts.iter().map(|part| part.len()).sum::<usize>() as u32).to_le_bytes());
        let mut start = 0_u32;
        for part in parts {
            bytes.extend(start.to_le_bytes());
            start += part.len() as u32;
        }
        for part in parts {
            bytes.extend(coordinates(part));
        }
        bytes
    }

    fn shp(shapes: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = vec![0; 100];
        bytes[..4].copy_from_slice(&9994_u32.to_be_bytes());
        bytes[28..32].copy_from_slice(&1000_u32.to_le_bytes());
        bytes[32..36].copy_from_slice(&5_u32.to_le_bytes());
        for (index, shape) in shapes.iter().enumerate() {
            bytes.extend(((index + 1) as u32).to_be_bytes());
            bytes.extend(((shape.len() / 2) as u32).to_be_bytes());
            bytes.extend(shape);
        }
        let words = (bytes.len() / 2) as u32;
        bytes[24..28].copy_from_slice(&words.to_be_bytes());
        bytes
    }

    fn points(input: &[[f64; 2]]) -> Vec<LatLon> {
        input
            .iter()
            .map(|&[lon, lat]| LatLon { lon, lat })
            .collect()
    }

    #[test]
    fn shp_keeps_parts_and_holes_and_skips_null_shapes() {
        let point = [1.0, 2.0];
        let first = [[1.0, 1.0], [1.0, 2.0]];
        let second = [[2.0, 1.0], [2.0, 2.0], [2.0, 3.0]];
        let outer = [[0.0, 0.0], [0.0, 6.0], [6.0, 6.0], [6.0, 0.0], [0.0, 0.0]];
        let hole = [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0], [1.0, 1.0]];
        let mut point_record = 1_u32.to_le_bytes().to_vec();
        point_record.extend(coordinates(&[point]));
        let shapes = [
            point_record,
            parts(3, &[&first, &second]),
            0_u32.to_le_bytes().to_vec(),
            parts(5, &[&outer, &hole]),
        ];
        let bytes = shp(&shapes);
        let path = Path::new("mixed.shp");
        let records = read_shp(path, &bytes).unwrap();
        assert_eq!(records.len(), 4);
        assert_eq!(
            records[0].shape,
            Some(Shape::Point(LatLon { lon: 1.0, lat: 2.0 }))
        );
        assert_eq!(
            records[1].shape,
            Some(Shape::Lines(vec![points(&first), points(&second)]))
        );
        assert_eq!(records[2].shape, None);
        assert_eq!(records[3].number, 4);
        assert_eq!(
            records[3].shape,
            Some(Shape::Polygons(vec![Polygon {
                outer: points(&outer[..4]),
                holes: vec![points(&hole[..4])],
            }]))
        );
        let mut boundaries = vec![100];
        let mut offset = 100;
        for shape in &shapes {
            offset += 8 + shape.len();
            boundaries.push(offset);
        }
        let mut adjusted = bytes.clone();
        for end in 0..bytes.len() {
            assert!(read_shp(path, &bytes[..end]).is_err(), "cut at {end}");

            let words = (end / 2) as u32;
            adjusted[24..28].copy_from_slice(&words.to_be_bytes());
            let result = read_shp(path, &adjusted[..end]);
            if let Some(count) = boundaries.iter().position(|&boundary| boundary == end) {
                let prefix = result.unwrap_or_else(|error| panic!("cut at {end}: {error}"));
                assert_eq!(prefix.len(), count, "cut at {end}");
                for (actual, expected) in prefix.iter().zip(&records[..count]) {
                    assert_eq!(actual.number, expected.number, "cut at {end}");
                    assert_eq!(actual.shape, expected.shape, "cut at {end}");
                }
            } else if end >= 100 && end % 2 != 0 {
                assert_eq!(
                    result.unwrap_err(),
                    "mixed.shp: shapefile length differs from its header",
                    "cut at {end}"
                );
            } else {
                assert!(result.is_err(), "cut at {end} with corrected header");
            }
        }
    }

    #[test]
    fn shp_rejects_unsupported_shapes_and_bad_part_indices() {
        let path = Path::new("invalid.shp");
        let polygon_z = shp(&[15_u32.to_le_bytes().to_vec()]);
        let error = read_shp(path, &polygon_z).unwrap_err();
        assert_eq!(error, "invalid.shp: record 1: unsupported shape type 15");

        let first = [[1.0, 1.0], [2.0, 2.0]];
        let second = [[3.0, 3.0], [4.0, 4.0]];
        let mut line = parts(3, &[&first, &second]);
        line[48..52].copy_from_slice(&5_u32.to_le_bytes());
        assert!(
            read_shp(path, &shp(&[line]))
                .unwrap_err()
                .contains("part 1")
        );

        let hole = [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 1.0]];
        let error = read_shp(path, &shp(&[parts(5, &[&hole])])).unwrap_err();
        assert!(error.contains("hole in part 1 has no enclosing outer ring"));
    }

    #[test]
    fn shp_attaches_holes_to_the_smallest_enclosing_outer_ring() {
        let large = [
            [0.0, 0.0],
            [0.0, 10.0],
            [10.0, 10.0],
            [10.0, 0.0],
            [0.0, 0.0],
        ];
        let inner = [[2.0, 2.0], [2.0, 7.0], [7.0, 7.0], [7.0, 2.0], [2.0, 2.0]];
        let other = [
            [12.0, 0.0],
            [12.0, 5.0],
            [17.0, 5.0],
            [17.0, 0.0],
            [12.0, 0.0],
        ];
        let hole = [[3.0, 3.0], [4.0, 3.0], [4.0, 4.0], [3.0, 4.0], [3.0, 3.0]];
        let bytes = shp(&[parts(5, &[&large, &inner, &other, &hole])]);
        let records = read_shp(Path::new("order.shp"), &bytes).unwrap();
        let Some(Shape::Polygons(polygons)) = &records[0].shape else {
            panic!("expected polygons");
        };
        assert_eq!(polygons.len(), 3);
        assert!(polygons[0].holes.is_empty());
        assert_eq!(polygons[1].holes, vec![points(&hole[..4])]);
        assert!(polygons[2].holes.is_empty());
    }

    #[test]
    fn dbf_reads_utf8_and_numbers_and_skips_deleted_rows() {
        let mut bytes = vec![0; 97];
        bytes[0] = 3;
        bytes[4..8].copy_from_slice(&3_u32.to_le_bytes());
        bytes[8..10].copy_from_slice(&97_u16.to_le_bytes());
        bytes[10..12].copy_from_slice(&14_u16.to_le_bytes());
        bytes[32..36].copy_from_slice(b"Name");
        bytes[43] = b'C';
        bytes[48] = 10;
        bytes[64..68].copy_from_slice(b"Rank");
        bytes[75] = b'N';
        bytes[80] = 3;
        bytes[96] = 0x0d;
        bytes.extend(" Göteborg  42".as_bytes());
        bytes.extend(b"*XXXXXXXXXXXXX");
        bytes.extend(b" Malmo       *");
        bytes.push(0x1a);

        let table = Table::read(&bytes).unwrap();
        let [Some(first), None, Some(last)] = table.records() else {
            panic!("expected two active records and one deleted record");
        };
        let name = table.field("NAME").unwrap();
        let number = table.field("rank").unwrap();
        assert_eq!(name.text(first, " utf-8 ").unwrap(), "Göteborg");
        assert_eq!(number.number::<u16>(first).unwrap(), Some(42));
        assert_eq!(number.number::<u16>(last).unwrap(), None);
        assert!(name.text(first, "").is_err());
        assert!(name.text(first, "Windows-1252").is_err());
        assert!(Table::read(&bytes[..bytes.len() - 1]).is_ok());
        assert!(Table::read(&bytes[..bytes.len() - 2]).is_err());
    }
}
