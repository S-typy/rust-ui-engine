//! Immutable scatter cloud. A compressed Morton tree groups observations in
//! both axes while the source stays in input order for identity and navigation.
use super::*;
use std::collections::HashMap;

const COLUMNS: usize = 160;
const ROWS: usize = 96;
// A translated viewport may have a partial cell on either edge.
pub const MAX_CHART_DENSITY_CELLS: usize = (COLUMNS + 1) * (ROWS + 1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartDensityCell {
    pub bounds: Rect,
    /// Number of original, visible observations, including coincident points.
    pub count: u32,
}

impl ChartModel {
    /// Index a single unordered XY series for Scatter. Null Y values retain
    /// their keys but do not participate in the density or point selection.
    pub fn from_scatter(series: ChartSeries, settings: ChartSettings) -> Result<Self, ChartError> {
        if settings.view != ChartView::Scatter {
            return Err(ChartError::InvalidView);
        }
        if series.points.len() > MAX_CHART_SAMPLES {
            return Err(ChartError::Capacity);
        }
        label(&series.label)?;
        label(&settings.x_title)?;
        label(&settings.y_title)?;
        let mut bounds = series::Bounds::default();
        for p in &series.points {
            if !p.x.is_finite() || p.y.is_some_and(|y| !y.is_finite()) {
                return Err(ChartError::NonFinite);
            }
            bounds.x.include(p.x);
            if let Some(y) = p.y {
                bounds.y.include(y);
            }
        }
        let mut model = Self::simple(vec![series].into(), None, bounds, settings)?;
        model.scatter = Some(Arc::new(Index::build(&model)?));
        Ok(model)
    }

    pub fn is_indexed_scatter(&self) -> bool {
        self.scatter.is_some()
    }

    /// Rebuild the spatial index atomically, retaining a still-valid selection.
    pub fn replace_scatter(
        &mut self,
        series: ChartSeries,
        settings: ChartSettings,
    ) -> Result<(), ChartError> {
        let mut next = Self::from_scatter(series, settings)?;
        next.selected = self
            .selected
            .filter(|key| self.family.is_none() && next.point(*key).is_some_and(|p| p.y.is_some()));
        self.install(next);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct Box2 {
    low: [f64; 2],
    high: [f64; 2],
}
impl Box2 {
    fn point(p: &ChartPoint) -> Self {
        let at = [p.x, p.y.unwrap()];
        Self { low: at, high: at }
    }
    fn include(&mut self, other: Self) {
        for a in 0..2 {
            self.low[a] = self.low[a].min(other.low[a]);
            self.high[a] = self.high[a].max(other.high[a]);
        }
    }
    fn contains(&self, b: Self) -> bool {
        (0..2).all(|a| self.low[a] <= b.low[a] && b.high[a] <= self.high[a])
    }
    fn overlaps(&self, b: Self) -> bool {
        (0..2).all(|a| self.low[a] <= b.high[a] && b.low[a] <= self.high[a])
    }
}

// Interleave the low 16 bits with zeroes. The code only orders points;
// clipping, collisions and nearest-neighbour queries always use original XY.
fn spread(mut v: u32) -> u32 {
    v = (v | (v << 8)) & 0x00ff00ff;
    v = (v | (v << 4)) & 0x0f0f0f0f;
    v = (v | (v << 2)) & 0x33333333;
    (v | (v << 1)) & 0x55555555
}

#[derive(Clone, Copy, Debug)]
struct Node {
    bounds: Box2,
    first: u32,
    last: u32,
    start: u32,
    len: u32,
    // Preorder. The interval (self, end) contains exactly our descendants.
    end: u32,
}

#[derive(Debug)]
pub(super) struct Index {
    ids: Option<HashMap<i64, u32>>,
    order: Vec<u32>,
    nodes: Vec<Node>,
    overview: Vec<(u32, Node)>,
    domain: [ChartRange; 2],
}

impl Index {
    pub(super) fn locate(&self, s: &ChartSeries, key: ChartPointKey) -> Option<usize> {
        if key.series != s.id {
            return None;
        }
        if let Some(ids) = &self.ids {
            return ids.get(&key.point).map(|&i| i as usize);
        }
        s.points.binary_search_by_key(&key.point, |p| p.id).ok()
    }

    fn build(model: &ChartModel) -> Result<Self, ChartError> {
        let points = &model.series[0].points;
        let mut ids = None;
        if !points.windows(2).all(|p| p[0].id < p[1].id) {
            let mut map = HashMap::with_capacity(points.len());
            for (i, p) in points.iter().enumerate() {
                if map.insert(p.id, i as u32).is_some() {
                    return Err(ChartError::DuplicateIdentity);
                }
            }
            ids = Some(map);
        }
        let scales = [model.settings.x_scale, model.settings.y_scale];
        let mut auto = model.settings.clone();
        auto.x_range = None;
        auto.y_range = None;
        let (x, y) = model
            .bounds
            .unwrap()
            .ranges(&auto)
            .unwrap_or((model.x_range, model.y_range));
        let domain = [scales[0].domain(x)?, scales[1].domain(y)?];
        let quantize = |a: usize, value: f64| {
            let f = domain[a]
                .fraction(scales[a].project(value).unwrap())
                .unwrap();
            (f * 65536.).clamp(0., 65535.) as u32
        };
        let mut keys: Vec<_> = points
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let code = spread(quantize(0, p.x)) | (spread(quantize(1, p.y?)) << 1);
                Some((code, i as u32))
            })
            .collect();
        keys.sort_unstable_by_key(|k| k.0);
        let mut nodes = Vec::new();
        if !keys.is_empty() {
            Self::subtree(points, &mut keys, 0, &mut nodes);
        }
        // Keep a compact frontier for wide views. In preorder, nodes seven
        // levels down can be many cache lines apart. At most 128 × 128
        // records fit here, regardless of the total number of observations.
        let mut overview = Vec::new();
        if keys.len() >= 262_144 {
            let mut i = 0;
            while let Some(node) = nodes.get(i) {
                let first = keys[node.start as usize].0;
                let last = keys[(node.start + node.len - 1) as usize].0;
                if first >> 18 == last >> 18 || node.end as usize == i + 1 {
                    overview.push((i as u32, *node));
                    i = node.end as usize;
                } else {
                    i += 1;
                }
            }
        }
        let order = keys.into_iter().map(|(_, i)| i).collect();
        Ok(Self {
            ids,
            order,
            nodes,
            overview,
            domain,
        })
    }

    fn subtree(
        points: &[ChartPoint],
        keys: &mut [(u32, u32)],
        start: u32,
        nodes: &mut Vec<Node>,
    ) -> Node {
        let slot = nodes.len();
        let mut node = Node {
            bounds: Box2::point(&points[keys[0].1 as usize]),
            first: keys[0].1,
            last: keys[0].1,
            start,
            len: keys.len() as u32,
            end: 0,
        };
        nodes.push(node);
        let differing = keys[0].0 ^ keys.last().unwrap().0;
        if keys.len() <= 16 || differing == 0 {
            for &(_, i) in keys.iter() {
                node.bounds.include(Box2::point(&points[i as usize]));
                node.first = node.first.min(i);
                node.last = node.last.max(i);
            }
            // An outlier may compress an entire cluster into one Morton code.
            // Split it by true coordinates until duplicates or a short leaf remain.
            if keys.len() > 16 && node.bounds.low != node.bounds.high {
                let span = |a: usize| node.bounds.high[a] - node.bounds.low[a];
                let axis = usize::from(span(1) > span(0));
                let middle = keys.len() / 2;
                let coord = |i: u32| Box2::point(&points[i as usize]).low[axis];
                keys.select_nth_unstable_by(middle, |a, b| coord(a.1).total_cmp(&coord(b.1)));
                let (left, right) = keys.split_at_mut(middle);
                Self::subtree(points, left, start, nodes);
                Self::subtree(points, right, start + middle as u32, nodes);
            }
        } else {
            // Skip common prefixes, so each internal node has at least two children.
            let shift = (31 - differing.leading_zeros()) & !1;
            let mut offset = start;
            for child in keys.chunk_by_mut(|a, b| a.0 >> shift == b.0 >> shift) {
                let part = Self::subtree(points, child, offset, nodes);
                node.bounds.include(part.bounds);
                node.first = node.first.min(part.first);
                node.last = node.last.max(part.last);
                offset += part.len;
            }
        }
        node.end = nodes.len() as u32;
        nodes[slot] = node;
        node
    }

    fn members(&self, node: &Node) -> &[u32] {
        &self.order[node.start as usize..(node.start + node.len) as usize]
    }
}

// Power-of-two bins stay aligned with the tree while panning. A node can
// contribute its whole count only if it lies entirely in one visible cell.
#[derive(Debug)]
struct Axis {
    scale: ChartScale,
    domain: ChartRange,
    start: f64,
    span: f64,
    offset: f64,
    steps: f64,
    bins: usize,
}
impl Axis {
    fn new(
        scale: ChartScale,
        range: ChartRange,
        full: ChartRange,
        pixels: f32,
        limit: usize,
    ) -> Result<Self, ChartError> {
        let domain = scale.domain(range)?;
        let fraction = |v: f64| (v - full.minimum) / (full.maximum - full.minimum);
        let target = f64::from((pixels / 5.).clamp(1., limit as f32));
        let ratio = (full.maximum - full.minimum) / (domain.maximum - domain.minimum);
        let depth = (target * ratio).log2().floor();
        // Fall back to a viewport-aligned grid for very short or far-away data.
        let (offset, steps) =
            if (0.0..=48.).contains(&depth) && fraction(domain.minimum).abs() <= 2. {
                let n = 2f64.powi(depth as i32);
                let origin = fraction(domain.minimum) * n;
                (origin - origin.floor(), n / ratio)
            } else {
                (0., target.floor())
            };
        let bins = ((steps + offset).ceil() as usize).clamp(1, limit + 1);
        Ok(Self {
            scale,
            domain,
            start: 0.,
            span: 1.,
            offset,
            steps,
            bins,
        })
    }
    fn fraction(&self, raw: f64) -> f64 {
        // Bounds and monotonicity were validated before the model was published.
        self.domain
            .fraction(self.scale.project(raw).unwrap())
            .unwrap()
            .clamp(0., 1.)
    }
    fn bin(&self, raw: f64) -> usize {
        ((self.fraction(raw) * self.steps + self.offset) as usize).min(self.bins - 1)
    }
    fn screen(&self, raw: f64) -> f32 {
        (self.start + self.span * self.fraction(raw)) as f32
    }
    fn edge(&self, i: usize) -> f32 {
        let f = ((i as f64 - self.offset) / self.steps).clamp(0., 1.);
        (self.start + self.span * f) as f32
    }
}

#[derive(Debug)]
pub(super) struct View {
    series: Arc<[ChartSeries]>,
    index: Arc<Index>,
    visible: Box2,
    x: Axis,
    y: Axis,
    count: usize,
}
impl View {
    pub(super) fn draw(
        model: &ChartModel,
        index: &Arc<Index>,
        out: &mut ChartGeometry,
    ) -> Result<Self, ChartError> {
        let plot = out.plot;
        let mut x = Axis::new(
            model.settings.x_scale,
            model.x_range,
            index.domain[0],
            plot.width * model.pixel_scale,
            COLUMNS,
        )?;
        let mut y = Axis::new(
            model.settings.y_scale,
            model.y_range,
            index.domain[1],
            plot.height * model.pixel_scale,
            ROWS,
        )?;
        x.start = f64::from(plot.x);
        x.span = f64::from(plot.width);
        y.start = f64::from(plot.y) + f64::from(plot.height);
        y.span = -f64::from(plot.height);
        let mut view = Self {
            series: model.series.clone(),
            index: index.clone(),
            visible: Box2 {
                low: [model.x_range.minimum, model.y_range.minimum],
                high: [model.x_range.maximum, model.y_range.maximum],
            },
            x,
            y,
            count: 0,
        };
        view.count = view.populate(out);
        Ok(view)
    }
    fn point(&self, i: u32) -> &ChartPoint {
        &self.series[0].points[i as usize]
    }
    fn key(&self, i: u32) -> ChartPointKey {
        ChartPointKey {
            series: self.series[0].id,
            point: self.point(i).id,
        }
    }
    fn located(&self, k: ChartPointKey) -> Option<u32> {
        let i = self.index.locate(&self.series[0], k)? as u32;
        let p = self.point(i);
        (p.y.is_some() && self.visible.contains(Box2::point(p))).then_some(i)
    }
    fn position(&self, i: u32) -> Point {
        let p = self.point(i);
        Point::new(self.x.screen(p.x), self.y.screen(p.y.unwrap()))
    }
    pub(super) fn mark(&self, key: ChartPointKey) -> Option<ChartMark> {
        Some(ChartMark {
            key,
            position: self.position(self.located(key)?),
        })
    }
    fn bin(&self, coords: [f64; 2]) -> usize {
        self.y.bin(coords[1]) * self.x.bins + self.x.bin(coords[0])
    }
    fn populate(&self, out: &mut ChartGeometry) -> usize {
        let mut counts = vec![0u32; self.x.bins * self.y.bins];
        let mut visible = Vec::new();
        let mut total = 0;
        let mut add = |bin: usize, ids: &[u32]| {
            counts[bin] += ids.len() as u32;
            total += ids.len();
            if total <= MAX_CHART_POINTS {
                visible.extend_from_slice(ids);
            }
        };
        let mut visit = |i: usize, node: &Node| {
            if self.visible.overlaps(node.bounds) {
                let bin = self.bin(node.bounds.low);
                if self.visible.contains(node.bounds) && bin == self.bin(node.bounds.high) {
                    add(bin, self.index.members(node));
                } else if i + 1 < node.end as usize {
                    return i + 1;
                } else {
                    for &id in self.index.members(node) {
                        let b = Box2::point(self.point(id));
                        if self.visible.contains(b) {
                            add(self.bin(b.low), &[id]);
                        }
                    }
                }
            }
            node.end as usize
        };
        let mut walk = |start: usize, root: &Node| {
            let mut i = visit(start, root);
            while i < root.end as usize {
                i = visit(i, &self.index.nodes[i]);
            }
        };
        let wide = |axis: &Axis, full: ChartRange| {
            axis.domain.maximum - axis.domain.minimum >= (full.maximum - full.minimum) * 0.5
        };
        if !self.index.overview.is_empty()
            && wide(&self.x, self.index.domain[0])
            && wide(&self.y, self.index.domain[1])
        {
            for (i, node) in &self.index.overview {
                walk(*i as usize, node);
            }
        } else if let Some(root) = self.index.nodes.first() {
            walk(0, root);
        }
        if total <= MAX_CHART_POINTS {
            visible.sort_unstable();
            out.points.extend(visible.into_iter().map(|id| ChartMark {
                key: self.key(id),
                position: self.position(id),
            }));
        } else {
            for (bin, count) in counts.into_iter().enumerate().filter(|&(_, n)| n > 0) {
                let col = bin % self.x.bins;
                let row = bin / self.x.bins;
                let left = self.x.edge(col);
                let top = self.y.edge(row + 1);
                out.density.push(ChartDensityCell {
                    bounds: Rect::new(
                        left,
                        top,
                        self.x.edge(col + 1) - left,
                        self.y.edge(row) - top,
                    ),
                    count,
                });
            }
        }
        total
    }

    pub(super) fn hit(&self, q: Point, radius: f32) -> Option<ChartPointKey> {
        let distance = |x: f32, y: f32| {
            (f64::from(x) - f64::from(q.x)).powi(2) + (f64::from(y) - f64::from(q.y)).powi(2)
        };
        let mut best = (f64::from(radius).powi(2), u32::MAX);
        let mut i = 0;
        while let Some(node) = self.index.nodes.get(i) {
            let b = node.bounds;
            let end = node.end as usize;
            if self.visible.overlaps(b) {
                let left = self.x.screen(b.low[0]);
                let right = self.x.screen(b.high[0]);
                let top = self.y.screen(b.high[1]);
                let bottom = self.y.screen(b.low[1]);
                let lower = distance(q.x.clamp(left, right), q.y.clamp(top, bottom));
                if (lower, node.first) < best {
                    if left == right && top == bottom && self.visible.contains(b) {
                        best = (lower, node.first);
                    } else if i + 1 < end {
                        i += 1;
                        continue;
                    } else {
                        for &id in self.index.members(node) {
                            if !self.visible.contains(Box2::point(self.point(id))) {
                                continue;
                            }
                            let p = self.position(id);
                            let candidate = (distance(p.x, p.y), id);
                            if candidate < best {
                                best = candidate;
                            }
                        }
                    }
                }
            }
            i = end;
        }
        (best.1 != u32::MAX).then(|| self.key(best.1))
    }

    pub(super) fn navigate(
        &self,
        current: Option<ChartPointKey>,
        reverse: bool,
    ) -> Option<ChartPointKey> {
        let from = current.and_then(|key| self.located(key));
        let reverse = reverse && (from.is_some() || current.is_none());
        let rank = |i: u32| if reverse { !i } else { i };
        let after = from.map(rank);
        let mut best = None;
        // Nearby input neighbours usually win without touching the tree.
        if let Some(id) = from {
            for step in 1..=64 {
                let next = if reverse {
                    id.checked_sub(step)
                } else {
                    id.checked_add(step)
                };
                let Some(next) = next.filter(|&j| (j as usize) < self.series[0].points.len())
                else {
                    return current;
                };
                let p = self.point(next);
                if p.y.is_some() && self.visible.contains(Box2::point(p)) {
                    return Some(self.key(next));
                }
            }
        }
        let mut i = 0;
        while let Some(node) = self.index.nodes.get(i) {
            let (first, last) = if reverse {
                (node.last, node.first)
            } else {
                (node.first, node.last)
            };
            let end = node.end as usize;
            let eligible = |id| after.is_none_or(|a| rank(id) > a);
            if eligible(last)
                && best.is_none_or(|b| rank(first) < rank(b))
                && self.visible.overlaps(node.bounds)
            {
                if eligible(first) && self.visible.contains(node.bounds) {
                    best = Some(first);
                } else if i + 1 < end {
                    i += 1;
                    continue;
                } else {
                    for &id in self.index.members(node) {
                        if eligible(id)
                            && best.is_none_or(|b| rank(id) < rank(b))
                            && self.visible.contains(Box2::point(self.point(id)))
                        {
                            best = Some(id);
                        }
                    }
                }
            }
            i = end;
        }
        best.or(from).map(|id| self.key(id))
    }
}

impl ChartGeometry {
    /// Number of original observations inside an indexed scatter viewport.
    pub fn scatter_count(&self) -> Option<usize> {
        self.scatter.as_ref().map(|view| view.count)
    }

    pub(in super::super) fn scatter_description(&self) -> Option<String> {
        let count = self.scatter_count()?;
        let mode = if self.density.is_empty() {
            "Отдельные точки"
        } else {
            "Карта плотности"
        };
        Some(format!("{mode}. Видимых точек: {count}"))
    }
}
