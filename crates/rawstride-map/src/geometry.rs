use crate::WorldPoint;

pub(super) fn finite(p: WorldPoint) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

pub(super) fn cross(a: WorldPoint, b: WorldPoint, c: WorldPoint) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

pub(super) fn edges<T: Copy>(ring: &[T]) -> impl Iterator<Item = (T, T)> + '_ {
    ring.iter()
        .copied()
        .zip(ring.iter().copied().cycle().skip(1))
}

fn area(ring: &[WorldPoint]) -> f64 {
    // Translating the shoelace sum avoids cancellation for small polygons far from the origin.
    let Some(&origin) = ring.first() else {
        return 0.0;
    };
    edges(ring).map(|(a, b)| cross(origin, a, b)).sum()
}

fn distance(a: WorldPoint, b: WorldPoint) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn segment_distance(p: WorldPoint, a: WorldPoint, b: WorldPoint) -> f64 {
    let length = distance(a, b);
    if length == 0.0 {
        return distance(p, a);
    }
    let dx = (b.x - a.x) / length;
    let dy = (b.y - a.y) / length;
    let along = (p.x - a.x) * dx + (p.y - a.y) * dy;
    if along <= 0.0 {
        distance(p, a)
    } else if along >= length {
        distance(p, b)
    } else {
        cross(a, b, p).abs() / length
    }
}

/// Simplify a line with Douglas–Peucker, retaining its endpoints.
pub fn simplify_line(line: &[WorldPoint], tolerance: f64) -> Vec<WorldPoint> {
    let tolerance = tolerance.max(0.0);
    let mut result = Vec::new();
    let mut stack = vec![line];
    while let Some(part) = stack.pop() {
        let [first, middle @ .., last] = part else {
            result.extend_from_slice(part);
            continue;
        };
        let farthest = middle
            .iter()
            .map(|&p| segment_distance(p, *first, *last))
            .enumerate()
            .filter(|&(_, d)| d > tolerance)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, _)) = farthest {
            let split = index + 1;
            if let (Some(left), Some(right)) = (part.get(..=split), part.get(split..)) {
                stack.push(right);
                stack.push(left);
            }
        } else {
            result.push(*first);
        }
    }
    if line.len() >= 2 {
        result.extend(line.last().copied());
    }
    result
}

/// Simplify a ring, retaining its starting point if the ring survives.
pub fn simplify_ring(ring: &[WorldPoint], tolerance: f64) -> Vec<WorldPoint> {
    let [first, rest @ ..] = ring else {
        return Vec::new();
    };
    let Some((split, _)) = rest
        .iter()
        .map(|&p| distance(p, *first))
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return Vec::new();
    };
    let split = split + 1;
    let (Some(left), Some(right)) = (ring.get(..=split), ring.get(split..)) else {
        return Vec::new();
    };
    let mut right = right.to_vec();
    right.push(*first);
    let mut simplified = simplify_line(left, tolerance);
    simplified.pop();
    let mut right = simplify_line(&right, tolerance);
    right.pop();
    simplified.extend(right);
    if simplified.len() < 3 {
        simplified.clear();
    }
    simplified
}

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub min: WorldPoint,
    pub max: WorldPoint,
}

impl Bounds {
    pub(super) fn new(min: WorldPoint, max: WorldPoint) -> Option<Self> {
        (min.x <= max.x && min.y <= max.y).then_some(Self { min, max })
    }

    pub(super) fn enclosing(points: &[WorldPoint]) -> Option<Self> {
        let &first = points.first()?;
        let mut bounds = Self {
            min: first,
            max: first,
        };
        for &p in points {
            bounds.min.x = bounds.min.x.min(p.x);
            bounds.min.y = bounds.min.y.min(p.y);
            bounds.max.x = bounds.max.x.max(p.x);
            bounds.max.y = bounds.max.y.max(p.y);
        }
        Some(bounds)
    }

    fn intersects(self, other: Self) -> bool {
        self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.y <= other.max.y
            && other.min.y <= self.max.y
    }

    fn contains(self, p: WorldPoint) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }
}

#[derive(Clone, Copy)]
struct Side {
    axis: fn(WorldPoint) -> f64,
    other: fn(WorldPoint) -> f64,
    point: fn(f64, f64) -> WorldPoint,
    limit: f64,
    lower: bool,
}

impl Side {
    fn inside(self, p: WorldPoint) -> bool {
        let value = (self.axis)(p);
        if self.lower {
            value >= self.limit
        } else {
            value <= self.limit
        }
    }

    fn intersect(self, mut a: WorldPoint, mut b: WorldPoint) -> WorldPoint {
        // Use the same endpoint order for a shared edge traversed in either direction.
        if (self.axis)(a) > (self.axis)(b) {
            std::mem::swap(&mut a, &mut b);
        }
        if self.limit == (self.axis)(a) {
            return a;
        }
        if self.limit == (self.axis)(b) {
            return b;
        }
        let t = (self.limit - (self.axis)(a)) / ((self.axis)(b) - (self.axis)(a));
        (self.point)(
            self.limit,
            (self.other)(a) + t * ((self.other)(b) - (self.other)(a)),
        )
    }
}

/// Clip a convex polygon to a closed rectangle using Sutherland–Hodgman.
pub fn clip_polygon(polygon: &[WorldPoint], min: WorldPoint, max: WorldPoint) -> Vec<WorldPoint> {
    if Bounds::new(min, max).is_none() {
        return Vec::new();
    }
    let mut clipped = polygon.to_vec();
    let sides = [
        Side {
            axis: |p| p.x,
            other: |p| p.y,
            point: |x, y| WorldPoint { x, y },
            limit: min.x,
            lower: true,
        },
        Side {
            axis: |p| p.x,
            other: |p| p.y,
            point: |x, y| WorldPoint { x, y },
            limit: max.x,
            lower: false,
        },
        Side {
            axis: |p| p.y,
            other: |p| p.x,
            point: |y, x| WorldPoint { x, y },
            limit: min.y,
            lower: true,
        },
        Side {
            axis: |p| p.y,
            other: |p| p.x,
            point: |y, x| WorldPoint { x, y },
            limit: max.y,
            lower: false,
        },
    ];
    let mut next = Vec::new();
    for side in sides {
        if clipped.len() < 3 {
            return Vec::new();
        }
        for (a, b) in edges(&clipped) {
            if side.inside(a) {
                next.push(a);
            }
            if side.inside(a) != side.inside(b) {
                next.push(side.intersect(a, b));
            }
        }
        next.dedup();
        if next.first() == next.last() {
            next.pop();
        }
        std::mem::swap(&mut clipped, &mut next);
        next.clear();
    }
    if clipped.len() < 3 || !clipped.iter().copied().all(finite) || area(&clipped) == 0.0 {
        clipped.clear();
    }
    clipped
}

fn clip_segment(a: WorldPoint, b: WorldPoint, bounds: Bounds) -> Option<(WorldPoint, WorldPoint)> {
    if !finite(a) || !finite(b) {
        return None;
    }
    let (mut enter, mut exit) = (0.0_f64, 1.0_f64);
    // Liang–Barsky intersects the parameter intervals imposed by the two coordinate axes.
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    for (start, delta, low, high) in [
        (a.x, dx, bounds.min.x, bounds.max.x),
        (a.y, dy, bounds.min.y, bounds.max.y),
    ] {
        if delta == 0.0 {
            if !(low..=high).contains(&start) {
                return None;
            }
        } else {
            let t0 = (low - start) / delta;
            let t1 = (high - start) / delta;
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
        }
    }
    let at = |t: f64| WorldPoint {
        x: (a.x + t * dx).clamp(bounds.min.x, bounds.max.x),
        y: (a.y + t * dy).clamp(bounds.min.y, bounds.max.y),
    };
    (enter <= exit).then(|| {
        (
            if enter == 0.0 { a } else { at(enter) },
            if exit == 1.0 { b } else { at(exit) },
        )
    })
}

/// Clip a line to the closed rectangle and return its connected pieces in input order.
pub fn clip_line(line: &[WorldPoint], min: WorldPoint, max: WorldPoint) -> Vec<Vec<WorldPoint>> {
    let Some(bounds) = Bounds::new(min, max) else {
        return Vec::new();
    };
    let mut pieces = Vec::new();
    let mut piece = Vec::new();
    let mut has_length = false;
    for (&a, &b) in line.iter().zip(line.iter().skip(1)) {
        if let Some((start, end)) = clip_segment(a, b, bounds) {
            if piece.is_empty() {
                piece.push(start);
            }
            has_length |= start != end;
            if start != end || a == b {
                piece.push(end);
            }
        }
        // Only segments sharing an original vertex inside the rectangle can form one piece.
        if !bounds.contains(b) || !finite(a) {
            if has_length {
                pieces.push(std::mem::take(&mut piece));
            }
            piece.clear();
            has_length = false;
        }
    }
    if has_length {
        pieces.push(piece);
    }
    pieces
}

#[derive(Clone, Copy)]
struct Vertex {
    point: WorldPoint,
    original: u32,
}

struct Link {
    vertex: Vertex,
    prev: usize,
    next: usize,
    active: bool,
}

struct Ring {
    links: Vec<Link>,
    head: usize,
    len: usize,
}

impl Ring {
    fn new(vertices: Vec<Vertex>) -> Self {
        let len = vertices.len();
        let links = vertices
            .into_iter()
            .enumerate()
            .map(|(i, vertex)| Link {
                vertex,
                prev: if i == 0 { len - 1 } else { i - 1 },
                next: if i + 1 == len { 0 } else { i + 1 },
                active: true,
            })
            .collect();
        Self {
            links,
            head: 0,
            len,
        }
    }

    fn remove(&mut self, i: usize) -> Option<(usize, usize)> {
        let link = self.links.get_mut(i)?;
        link.active = false;
        let (prev, next) = (link.prev, link.next);
        self.links.get_mut(prev)?.next = next;
        self.links.get_mut(next)?.prev = prev;
        if self.head == i {
            self.head = next;
        }
        self.len -= 1;
        Some((prev, next))
    }

    fn corners(&self, i: usize) -> Option<[Vertex; 3]> {
        let link = self.links.get(i)?;
        Some([
            self.links.get(link.prev)?.vertex,
            link.vertex,
            self.links.get(link.next)?.vertex,
        ])
    }

    fn reflex(&self, i: usize) -> bool {
        self.links.get(i).is_some_and(|link| link.active)
            && self
                .corners(i)
                .is_some_and(|[a, b, c]| cross(a.point, b.point, c.point) <= 0.0)
    }

    fn clean(&mut self) -> Option<()> {
        let mut i = self.head;
        let mut unchanged = 0;
        while self.len >= 3 && unchanged < self.len {
            let [a, b, c] = self.corners(i)?.map(|v| v.point);
            if a == b || b == c || on_segment(a, c, b) {
                (i, _) = self.remove(i)?;
                unchanged = 0;
            } else {
                i = self.links.get(i)?.next;
                unchanged += 1;
            }
        }
        Some(())
    }
}

fn on_segment(a: WorldPoint, b: WorldPoint, p: WorldPoint) -> bool {
    cross(a, b, p) == 0.0
        && (a.x.min(b.x)..=a.x.max(b.x)).contains(&p.x)
        && (a.y.min(b.y)..=a.y.max(b.y)).contains(&p.y)
}

fn segments_meet(a: WorldPoint, b: WorldPoint, c: WorldPoint, d: WorldPoint) -> bool {
    let straddles = |a, b, c, d| {
        let c_side = cross(a, b, c);
        let d_side = cross(a, b, d);
        (c_side > 0.0 && d_side < 0.0) || (c_side < 0.0 && d_side > 0.0)
    };
    (straddles(a, b, c, d) && straddles(c, d, a, b))
        || on_segment(a, b, c)
        || on_segment(a, b, d)
        || on_segment(c, d, a)
        || on_segment(c, d, b)
}

fn ray_hit(a: WorldPoint, b: WorldPoint, y: f64) -> f64 {
    if y == a.y {
        return a.x;
    }
    if y == b.y {
        return b.x;
    }
    a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x)
}

fn strictly_inside(hole: &[Vertex], outer: &[Vertex]) -> Option<bool> {
    let reference = hole.first()?.point;
    let hole_points: Vec<_> = hole.iter().map(|v| v.point).collect();
    let bounds = Bounds::enclosing(&hole_points)?;
    let mut inside = false;
    for (a, b) in edges(outer).map(|(a, b)| (a.point, b.point)) {
        if (a.y > reference.y) != (b.y > reference.y) && ray_hit(a, b, reference.y) > reference.x {
            inside = !inside;
        }
        if Bounds::enclosing(&[a, b])?.intersects(bounds)
            && edges(&hole_points).any(|(c, d)| segments_meet(a, b, c, d))
        {
            return Some(false);
        }
    }
    Some(inside)
}

fn in_triangle([a, b, c]: [WorldPoint; 3], p: WorldPoint) -> bool {
    cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
}

fn admits_bridge(a: WorldPoint, b: WorldPoint, c: WorldPoint, hole: WorldPoint) -> bool {
    let left_in = cross(a, b, hole) >= 0.0;
    let left_out = cross(b, c, hole) >= 0.0;
    if cross(a, b, c) >= 0.0 {
        left_in && left_out
    } else {
        left_in || left_out
    }
}

// Eberly, Triangulation by Ear Clipping, sections 4–5.
// https://www.geometrictools.com/Documentation/TriangulationByEarClipping.pdf
fn bridge_vertex(outer: &[Vertex], hole: WorldPoint) -> Option<usize> {
    let (edge, hit_x) = edges(outer)
        .enumerate()
        .filter_map(|(i, (a, b))| {
            let (a, b) = (a.point, b.point);
            // The directed edge must face the ray. Bridges have two opposite directions.
            if a.y >= b.y || !(a.y..=b.y).contains(&hole.y) {
                return None;
            }
            let hit = ray_hit(a, b, hole.y);
            (hit > hole.x).then_some((i, hit))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let next = (edge + 1) % outer.len();
    let (a, b) = (outer.get(edge)?.point, outer.get(next)?.point);
    let hit = WorldPoint {
        x: hit_x,
        y: hole.y,
    };
    if hole.y == a.y || hole.y == b.y {
        return Some(if hole.y == a.y { edge } else { next });
    }
    let endpoint = if a.x >= b.x { edge } else { next };
    let p = outer.get(endpoint)?.point;
    let triangle = if p.y > hit.y {
        [hole, hit, p]
    } else {
        [hole, p, hit]
    };
    let angle = |p: WorldPoint| (p.y - hole.y).abs().atan2(p.x - hole.x);
    let mut best = endpoint;
    let mut best_angle = angle(p);
    for (i, vertex) in outer.iter().enumerate() {
        let r = vertex.point;
        let before = outer
            .get(if i == 0 { outer.len() - 1 } else { i - 1 })?
            .point;
        let after = outer.get((i + 1) % outer.len())?.point;
        if r.x > hole.x
            && cross(before, r, after) <= 0.0
            && in_triangle(triangle, r)
            && admits_bridge(before, r, after, hole)
        {
            let candidate = angle(r);
            if candidate < best_angle || (candidate == best_angle && r.x > outer.get(best)?.point.x)
            {
                best = i;
                best_angle = candidate;
            }
        }
    }

    // Earlier bridges can leave several copies of the chosen vertex. Use the
    // occurrence whose interior wedge admits the new bridge.
    let chosen = outer.get(best)?.point;
    let admits = |i: usize| {
        let before = outer.get(if i == 0 { outer.len() - 1 } else { i - 1 });
        let after = outer.get((i + 1) % outer.len());
        before
            .zip(after)
            .is_some_and(|(a, c)| admits_bridge(a.point, chosen, c.point, hole))
    };
    if admits(best) {
        Some(best)
    } else {
        outer
            .iter()
            .enumerate()
            .find_map(|(i, v)| (v.point == chosen && admits(i)).then_some(i))
    }
}

fn oriented_ring(points: &[WorldPoint], offset: usize, positive: bool) -> Option<Vec<Vertex>> {
    let vertices = points
        .iter()
        .enumerate()
        .map(|(i, &point)| {
            Some(Vertex {
                point,
                original: u32::try_from(offset.checked_add(i)?).ok()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let mut ring = Ring::new(vertices);
    ring.clean()?;
    if ring.len < 3 {
        return Some(Vec::new());
    }
    let mut vertices: Vec<_> = ring
        .links
        .into_iter()
        .filter(|link| link.active)
        .map(|link| link.vertex)
        .collect();
    let origin = vertices.first()?.point;
    let winding: f64 = edges(&vertices)
        .map(|(a, b)| cross(origin, a.point, b.point))
        .sum();
    if winding == 0.0 || !winding.is_finite() {
        return None;
    }
    if (winding > 0.0) != positive {
        vertices.reverse();
    }
    Some(vertices)
}

fn rightmost(vertices: &[Vertex]) -> Option<usize> {
    vertices
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| {
            a.point
                .x
                .total_cmp(&b.point.x)
                .then_with(|| a.point.y.total_cmp(&b.point.y))
        })
        .map(|(i, _)| i)
}

// A balanced spatial index with fixed bounding boxes. Only active reflex vertices
// contribute to each subtree's count, so deleted and convex vertices are pruned.
struct SpatialNode {
    bounds: Bounds,
    parent: Option<usize>,
    children: Option<[usize; 2]>,
    vertex: usize,
    reflex_count: usize,
}

struct ReflexIndex {
    nodes: Vec<SpatialNode>,
    leaves: Vec<usize>,
    root: usize,
}

impl ReflexIndex {
    fn new(ring: &Ring) -> Option<Self> {
        let mut index = Self {
            nodes: Vec::new(),
            leaves: vec![0; ring.links.len()],
            root: 0,
        };
        let mut points: Vec<_> = ring
            .links
            .iter()
            .enumerate()
            .filter(|(_, link)| link.active)
            .map(|(i, link)| (i, link.vertex.point))
            .collect();
        index.root = index.partition(ring, &mut points, None)?;
        Some(index)
    }

    fn partition(
        &mut self,
        ring: &Ring,
        points: &mut [(usize, WorldPoint)],
        parent: Option<usize>,
    ) -> Option<usize> {
        let &(vertex, first) = points.first()?;
        let mut bounds = Bounds {
            min: first,
            max: first,
        };
        for &(_, point) in points.iter() {
            bounds.min.x = bounds.min.x.min(point.x);
            bounds.min.y = bounds.min.y.min(point.y);
            bounds.max.x = bounds.max.x.max(point.x);
            bounds.max.y = bounds.max.y.max(point.y);
        }
        let node = self.nodes.len();
        self.nodes.push(SpatialNode {
            bounds,
            parent,
            children: None,
            vertex,
            reflex_count: 0,
        });
        if points.len() == 1 {
            *self.leaves.get_mut(vertex)? = node;
            self.nodes.get_mut(node)?.reflex_count = usize::from(ring.reflex(vertex));
        } else {
            let mid = points.len() / 2;
            let split_on_x = bounds.max.x - bounds.min.x >= bounds.max.y - bounds.min.y;
            points.select_nth_unstable_by(mid, |a, b| {
                if split_on_x {
                    a.1.x.total_cmp(&b.1.x)
                } else {
                    a.1.y.total_cmp(&b.1.y)
                }
            });
            let (left, right) = points.split_at_mut(mid);
            let left = self.partition(ring, left, Some(node))?;
            let right = self.partition(ring, right, Some(node))?;
            let count = self.nodes.get(left)?.reflex_count + self.nodes.get(right)?.reflex_count;
            let node = self.nodes.get_mut(node)?;
            node.children = Some([left, right]);
            node.reflex_count = count;
        }
        Some(node)
    }

    fn update(&mut self, ring: &Ring, vertex: usize) -> Option<()> {
        let leaf = self.nodes.get_mut(*self.leaves.get(vertex)?)?;
        let active = usize::from(ring.reflex(vertex));
        let old = leaf.reflex_count;
        if old != active {
            leaf.reflex_count = active;
            let mut parent = leaf.parent;
            while let Some(i) = parent {
                let node = self.nodes.get_mut(i)?;
                node.reflex_count = node.reflex_count + active - old;
                parent = node.parent;
            }
        }
        Some(())
    }

    fn blocks(&self, node: usize, ring: &Ring, triangle: [WorldPoint; 3], bounds: Bounds) -> bool {
        let Some(node) = self.nodes.get(node) else {
            return false;
        };
        if node.reflex_count == 0 || !bounds.intersects(node.bounds) {
            return false;
        }
        if let Some([left, right]) = node.children {
            // Reject a subtree if its whole box is outside any of the ear's edges.
            for (a, b) in edges(&triangle) {
                let extreme = WorldPoint {
                    x: if b.y <= a.y {
                        node.bounds.max.x
                    } else {
                        node.bounds.min.x
                    },
                    y: if b.x >= a.x {
                        node.bounds.max.y
                    } else {
                        node.bounds.min.y
                    },
                };
                if cross(a, b, extreme) < 0.0 {
                    return false;
                }
            }
            self.blocks(left, ring, triangle, bounds) || self.blocks(right, ring, triangle, bounds)
        } else {
            ring.links.get(node.vertex).is_some_and(|link| {
                let p = link.vertex.point;
                // The other occurrence of a bridge endpoint is the same corner.
                !triangle.contains(&p) && in_triangle(triangle, p)
            })
        }
    }
}

fn clip_ears(vertices: Vec<Vertex>) -> Option<Vec<[u32; 3]>> {
    let mut ring = Ring::new(vertices);
    let mut reflex = ReflexIndex::new(&ring)?;
    let mut triangles = Vec::new();
    let mut cleaned = false;
    let mut i = ring.head;
    while ring.len >= 3 {
        let mut clipped = false;
        // Walk the ring once. After a cut, defer its successor to keep cuts
        // spread around the boundary instead of growing a long fan.
        let mut remaining = ring.len;
        while remaining > 0 && ring.len >= 3 {
            let corners = ring.corners(i)?;
            let points @ [a, b, c] = corners.map(|v| v.point);
            let turn = cross(a, b, c);
            if turn.is_finite()
                && turn > 0.0
                && !reflex.blocks(reflex.root, &ring, points, Bounds::enclosing(&points)?)
            {
                triangles.push(corners.map(|v| v.original));
                let (prev, next) = ring.remove(i)?;
                if ring.len < 3 {
                    break;
                }
                for changed in [i, prev, next] {
                    reflex.update(&ring, changed)?;
                }
                i = ring.links.get(next)?.next;
                remaining = remaining.saturating_sub(2);
                clipped = true;
            } else {
                i = ring.links.get(i)?.next;
                remaining -= 1;
            }
        }
        if ring.len < 3 {
            break;
        }
        if clipped {
            cleaned = false;
        } else if cleaned {
            return None;
        } else {
            ring.clean()?;
            if ring.len < 3 {
                break;
            }
            reflex = ReflexIndex::new(&ring)?;
            i = ring.head;
            cleaned = true;
        }
    }
    Some(triangles)
}

/// Triangulate a polygon with holes. Indices address the original outer ring
/// followed by the original holes in input order.
pub fn triangulate(outer: &[WorldPoint], holes: &[Vec<WorldPoint>]) -> Option<Vec<[u32; 3]>> {
    if !outer
        .iter()
        .chain(holes.iter().flatten())
        .copied()
        .all(finite)
    {
        return None;
    }
    let mut outline = oriented_ring(outer, 0, true)?;
    if outline.is_empty() {
        return Some(Vec::new());
    }
    let mut offset = outer.len();
    let mut cutouts = Vec::new();
    for hole in holes {
        let mut ring = oriented_ring(hole, offset, false)?;
        offset = offset.checked_add(hole.len())?;
        if let Some(start) = rightmost(&ring) {
            if !strictly_inside(&ring, &outline)? {
                return None;
            }
            ring.rotate_left(start);
            cutouts.push((ring.first()?.point, ring));
        }
    }
    cutouts.sort_by(|a, b| {
        b.0.x
            .total_cmp(&a.0.x)
            .then_with(|| b.0.y.total_cmp(&a.0.y))
    });
    for (point, ring) in cutouts {
        let bridge = bridge_vertex(&outline, point)?;
        let outer_endpoint = *outline.get(bridge)?;
        let hole_endpoint = *ring.first()?;
        outline.splice(
            bridge + 1..bridge + 1,
            ring.into_iter().chain([hole_endpoint, outer_endpoint]),
        );
    }
    clip_ears(outline)
}
