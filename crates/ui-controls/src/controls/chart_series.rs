//! Ordered line sources. All indexes address the original samples.
use super::*;
use std::{collections::HashMap, ops::Range, sync::OnceLock};

pub const MAX_CHART_SAMPLES: usize = 10_000_000;
pub const MAX_CHART_RUNS: usize = 512;
pub const MAX_CHART_COLUMNS: usize = 2048;
const BLOCK: usize = 64;
#[path = "chart_stream.rs"]
mod stream;
pub use stream::{ChartAppend, ChartStream};

/// Marker visibility for Line and Sparkline. Selection is drawn last in all modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartMarkerMode {
    #[default]
    Auto,
    /// Mark every retained sample, including after pixel reduction.
    All,
    Selected,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Extent {
    range: Option<ChartRange>,
    fractional: bool,
}
impl Extent {
    pub(super) fn include(&mut self, value: f64) {
        let r = self.range.get_or_insert(ChartRange {
            minimum: value,
            maximum: value,
        });
        r.minimum = r.minimum.min(value);
        r.maximum = r.maximum.max(value);
        self.fractional |= value.fract() != 0.;
    }
    fn resolve(
        self,
        scale: ChartScale,
        explicit: Option<ChartRange>,
    ) -> Result<ChartRange, ChartError> {
        if self.fractional && scale == ChartScale::UtcMilliseconds {
            return Err(ChartError::InvalidRange);
        }
        let ends = self.range.into_iter().flat_map(|r| [r.minimum, r.maximum]);
        let range = match explicit {
            Some(r) => r,
            None => scale.automatic(ends.clone(), false)?,
        };
        let domain = scale.domain(range)?;
        // Every supported projection is monotone. Validate off-screen data too.
        for value in ends {
            domain.fraction(scale.project(value)?)?;
        }
        Ok(range)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Bounds {
    pub x: Extent,
    pub y: Extent,
}
impl Bounds {
    pub(super) fn ranges(
        self,
        settings: &ChartSettings,
    ) -> Result<(ChartRange, ChartRange), ChartError> {
        Ok((
            self.x.resolve(settings.x_scale, settings.x_range)?,
            self.y.resolve(settings.y_scale, settings.y_range)?,
        ))
    }
}

#[derive(Debug)]
struct Uniform {
    first_id: i64,
    start: f64,
    step: f64,
    values: Box<[f64]>,
    expanded: OnceLock<[ChartSeries; 1]>,
}
impl Uniform {
    fn at(&self, i: usize) -> ChartPoint {
        ChartPoint {
            id: self.first_id + i as i64,
            x: self.start + self.step * i as f64,
            y: Some(self.values[i]),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Peaks {
    low: u32,
    high: u32,
}
impl Peaks {
    const EMPTY: Self = Self {
        low: u32::MAX,
        high: u32::MAX,
    };
    fn add(&mut self, other: Self, y: impl Fn(usize) -> f64) {
        if other.low == u32::MAX {
            return;
        }
        if self.low == u32::MAX {
            *self = other;
            return;
        }
        // Keep the earliest observation for equal extrema.
        if y(other.low as usize) < y(self.low as usize) {
            self.low = other.low;
        }
        if y(other.high as usize) > y(self.high as usize) {
            self.high = other.high;
        }
    }
}

#[derive(Debug, Default)]
struct Index {
    runs: Vec<Range<usize>>,
    // Increasing keys need no auxiliary map, including uniform series.
    ids: Option<HashMap<i64, u32>>,
    levels: Vec<Vec<Peaks>>,
}

/// Immutable ordered XY series or one compact uniform signal. Clones share
/// the samples, finite runs, key lookup and min/max index.
#[derive(Clone, Debug)]
pub struct ChartDataSeries {
    pub(super) series: Arc<[ChartSeries]>,
    uniform: Option<Arc<Uniform>>,
    indexes: Arc<[Index]>,
    ring: Option<Arc<stream::Ring>>,
    pub(super) bounds: Bounds,
    count: usize,
}

#[derive(Clone, Copy)]
struct Samples<'a> {
    points: &'a [ChartPoint],
    uniform: Option<&'a Uniform>,
    ring: Option<&'a stream::Ring>,
}
impl Samples<'_> {
    fn len(self) -> usize {
        if let Some(r) = self.ring {
            return r.len;
        }
        self.uniform.map_or(self.points.len(), |u| u.values.len())
    }
    fn at(self, i: usize) -> ChartPoint {
        if let Some(r) = self.ring {
            return r.at(i);
        }
        self.uniform.map_or_else(|| self.points[i], |u| u.at(i))
    }
    fn y(self, i: usize) -> f64 {
        if let Some(r) = self.ring {
            return r.at(i).y.unwrap();
        }
        self.uniform
            .map_or_else(|| self.points[i].y.unwrap(), |u| u.values[i])
    }
    fn partition(self, range: Range<usize>, mut before: impl FnMut(f64) -> bool) -> usize {
        let (mut lo, mut hi) = (range.start, range.end);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if before(self.at(mid).x) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }
    fn visible(self, range: ChartRange) -> Range<usize> {
        let first = self.partition(0..self.len(), |x| x < range.minimum);
        first..self.partition(first..self.len(), |x| x <= range.maximum)
    }
    fn scan(self, range: Range<usize>) -> Peaks {
        let mut peaks = Peaks::EMPTY;
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for i in range {
            let v = self.y(i);
            if v < low {
                low = v;
                peaks.low = i as u32;
            }
            if v > high {
                high = v;
                peaks.high = i as u32;
            }
        }
        peaks
    }
    fn peaks(self, index: &Index, range: Range<usize>) -> Peaks {
        if let Some(r) = self.ring {
            return r.peaks(range);
        }
        if range.len() <= BLOCK {
            return self.scan(range);
        }
        // Cover the middle with aligned blocks from left to right. Only the
        // two partial blocks need raw samples. The range is within a single run.
        let mut start = range.start.div_ceil(BLOCK) * BLOCK;
        let mut peaks = self.scan(range.start..start);
        while start + BLOCK <= range.end {
            let level = ((start / BLOCK)
                .trailing_zeros()
                .min(((range.end - start) / BLOCK).ilog2())) as usize;
            peaks.add(index.levels[level][(start / BLOCK) >> level], |i| self.y(i));
            start += BLOCK << level;
        }
        peaks.add(self.scan(start..range.end), |i| self.y(i));
        peaks
    }
}

impl ChartDataSeries {
    /// Nondecreasing X, arbitrary unique point IDs within a series. None breaks a line.
    pub fn new(series: Vec<ChartSeries>) -> Result<Self, ChartError> {
        Self::build(series, None)
    }
    /// Compact finite Y values, implicit X = start + step * i and key = first_id + i.
    pub fn uniform(
        id: u64,
        label: impl Into<String>,
        first_id: i64,
        start: f64,
        step: f64,
        values: Vec<f64>,
    ) -> Result<Self, ChartError> {
        if values.len() > MAX_CHART_SAMPLES {
            return Err(ChartError::Capacity);
        }
        if !start.is_finite() || !step.is_finite() {
            return Err(ChartError::NonFinite);
        }
        if step <= 0.
            || first_id
                .checked_add(values.len().saturating_sub(1) as i64)
                .is_none()
        {
            return Err(ChartError::InvalidRange);
        }
        Self::build(
            vec![ChartSeries {
                id,
                label: label.into(),
                points: vec![],
            }],
            Some(Arc::new(Uniform {
                first_id,
                start,
                step,
                values: values.into_boxed_slice(),
                expanded: OnceLock::new(),
            })),
        )
    }
    fn build(series: Vec<ChartSeries>, uniform: Option<Arc<Uniform>>) -> Result<Self, ChartError> {
        if series.len() > MAX_CHART_SERIES {
            return Err(ChartError::Capacity);
        }
        let mut source = Self {
            series: series.into(),
            uniform,
            indexes: Arc::default(),
            ring: None,
            bounds: Bounds::default(),
            count: 0,
        };
        let mut indexes = Vec::new();
        let mut bounds = Bounds::default();
        let mut count = 0;
        let mut runs = 0;
        for (row, s) in source.series.iter().enumerate() {
            label(&s.label)?;
            if source.series[..row].iter().any(|other| other.id == s.id) {
                return Err(ChartError::DuplicateIdentity);
            }
            let samples = source.samples(row);
            count += samples.len();
            if count > MAX_CHART_SAMPLES {
                return Err(ChartError::Capacity);
            }
            let mut index = Index::default();
            if !s.points.windows(2).all(|p| p[0].id < p[1].id) {
                let mut ids = HashMap::with_capacity(samples.len());
                for (i, p) in s.points.iter().enumerate() {
                    if ids.insert(p.id, i as u32).is_some() {
                        return Err(ChartError::DuplicateIdentity);
                    }
                }
                index.ids = Some(ids);
            }
            let mut previous = f64::NEG_INFINITY;
            let mut start = None;
            let mut blocks = Vec::with_capacity(samples.len() / BLOCK);
            let mut block = Peaks::EMPTY;
            for i in 0..samples.len() {
                let p = samples.at(i);
                if !p.x.is_finite() || p.y.is_some_and(|v| !v.is_finite()) {
                    return Err(ChartError::NonFinite);
                }
                if p.x < previous {
                    return Err(ChartError::InvalidTopology);
                }
                previous = p.x;
                bounds.x.include(p.x);
                if let Some(y) = p.y {
                    bounds.y.include(y);
                    if start.is_none() {
                        runs += 1;
                        if runs > MAX_CHART_RUNS {
                            return Err(ChartError::Capacity);
                        }
                        start = Some(i);
                    }
                    block.add(
                        Peaks {
                            low: i as u32,
                            high: i as u32,
                        },
                        |j| samples.y(j),
                    );
                } else if let Some(a) = start.take() {
                    index.runs.push(a..i);
                }
                if (i + 1) % BLOCK == 0 {
                    blocks.push(block);
                    block = Peaks::EMPTY;
                }
            }
            if let Some(a) = start {
                index.runs.push(a..samples.len());
            }
            while !blocks.is_empty() {
                let parents = blocks
                    .chunks_exact(2)
                    .map(|p| {
                        let mut merged = p[0];
                        merged.add(p[1], |j| samples.y(j));
                        merged
                    })
                    .collect();
                index.levels.push(blocks);
                blocks = parents;
            }
            indexes.push(index);
        }
        source.indexes = indexes.into();
        source.bounds = bounds;
        source.count = count;
        Ok(source)
    }
    fn samples(&self, row: usize) -> Samples<'_> {
        Samples {
            points: &self.series[row].points,
            uniform: self.uniform.as_deref(),
            ring: self.ring.as_deref(),
        }
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    fn locate(&self, key: ChartPointKey) -> Option<(usize, usize)> {
        let row = self.series.iter().position(|s| s.id == key.series)?;
        if let Some(r) = &self.ring {
            return r.locate(key.point).map(|i| (row, i));
        }
        let i = if let Some(u) = &self.uniform {
            usize::try_from(key.point.checked_sub(u.first_id)?)
                .ok()
                .filter(|i| *i < u.values.len())?
        } else if let Some(ids) = &self.indexes[row].ids {
            *ids.get(&key.point)? as usize
        } else {
            self.series[row]
                .points
                .binary_search_by_key(&key.point, |p| p.id)
                .ok()?
        };
        Some((row, i))
    }
    pub fn sample(&self, key: ChartPointKey) -> Option<ChartPoint> {
        let (row, i) = self.locate(key)?;
        Some(self.samples(row).at(i))
    }
    pub(super) fn expanded(&self) -> &[ChartSeries] {
        let expanded = if let Some(r) = &self.ring {
            &r.expanded
        } else if let Some(u) = &self.uniform {
            &u.expanded
        } else {
            return &self.series;
        };
        expanded.get_or_init(|| {
            let samples = self.samples(0);
            [ChartSeries {
                points: (0..self.count).map(|i| samples.at(i)).collect(),
                ..self.series[0].clone()
            }]
        })
    }
    pub(super) fn point(&self, key: ChartPointKey) -> Option<&ChartPoint> {
        let (row, i) = self.locate(key)?;
        self.expanded()[row].points.get(i)
    }
}

/// A geometry snapshot owns the exact picker, independent of later model changes.
#[derive(Clone, Debug)]
pub(super) struct LineView {
    data: ChartDataSeries,
    x: ChartRange,
    y: ChartRange,
    x_scale: ChartScale,
    y_scale: ChartScale,
    x_domain: ChartRange,
    y_domain: ChartRange,
    plot: Rect,
}

impl LineView {
    fn x_fraction(&self, x: f64) -> f64 {
        // Extent validation covers every sample before a view is published.
        self.x_domain
            .fraction(self.x_scale.project(x).unwrap())
            .unwrap()
    }
    fn fractions(&self, point: ChartPoint) -> (f64, f64) {
        (
            self.x_fraction(point.x),
            self.y_domain
                .fraction(self.y_scale.project(point.y.unwrap()).unwrap())
                .unwrap(),
        )
    }
    fn position(&self, (x, y): (f64, f64)) -> Point {
        Point::new(
            (f64::from(self.plot.x) + x.clamp(0., 1.) * f64::from(self.plot.width)) as f32,
            (f64::from(self.plot.y) + (1. - y.clamp(0., 1.)) * f64::from(self.plot.height)) as f32,
        )
    }
    fn contains(&self, p: ChartPoint) -> bool {
        (self.x.minimum..=self.x.maximum).contains(&p.x)
            && p.y
                .is_some_and(|v| (self.y.minimum..=self.y.maximum).contains(&v))
    }
    pub(super) fn mark(&self, key: ChartPointKey) -> Option<ChartMark> {
        let p = self.data.sample(key)?;
        self.contains(p).then(|| ChartMark {
            key,
            position: self.position(self.fractions(p)),
        })
    }
    // Inspect at most the two neighboring timestamps per ordered series, even
    // when the renderer has reduced a million original observations to a line.
    pub(super) fn rollover(&self, x: f64) -> Vec<ChartMark> {
        let mut candidates = Vec::new();
        for (row, s) in self.data.series.iter().enumerate() {
            let samples = self.data.samples(row);
            let visible = samples.visible(self.x);
            let right = samples.partition(visible.clone(), |v| v < x);
            let left = if right > visible.start {
                let prev = samples.at(right - 1).x;
                samples.partition(visible.start..right, |v| v < prev)
            } else {
                right
            };
            for i in [left, right] {
                if i >= visible.end {
                    continue;
                }
                let p = samples.at(i);
                if self.contains(p) {
                    candidates.push(ChartMark {
                        key: ChartPointKey {
                            series: s.id,
                            point: p.id,
                        },
                        position: self.position(self.fractions(p)),
                    });
                }
                if left == right {
                    break;
                }
            }
        }
        candidates
    }

    pub(super) fn hit(&self, q: Point, radius: f32) -> Option<ChartPointKey> {
        let mut nearest = None;
        let mut distance = f64::from(radius).powi(2);
        for (row, s) in self.data.series.iter().enumerate() {
            let samples = self.data.samples(row);
            let visible = samples.visible(self.x);
            // Compare the actual rounded screen coordinates, including a zero-radius hit.
            let delta = |x| f64::from(self.position((self.x_fraction(x), 0.)).x) - f64::from(q.x);
            let first = samples.partition(visible.clone(), |x| delta(x) < -f64::from(radius));
            let end = samples.partition(first..visible.end, |x| delta(x) <= f64::from(radius));
            for i in first..end {
                let p = samples.at(i);
                if !self.contains(p) {
                    continue;
                }
                let pos = self.position(self.fractions(p));
                let d = (f64::from(pos.x) - f64::from(q.x)).powi(2)
                    + (f64::from(pos.y) - f64::from(q.y)).powi(2);
                if d <= distance && (nearest.is_none() || d < distance) {
                    distance = d;
                    nearest = Some(ChartPointKey {
                        series: s.id,
                        point: p.id,
                    });
                    if d == 0. {
                        return nearest;
                    }
                }
            }
        }
        nearest
    }

    pub(super) fn navigate(
        &self,
        current: Option<ChartPointKey>,
        reverse: bool,
    ) -> Option<ChartPointKey> {
        let from = current
            .and_then(|k| self.data.locate(k))
            .filter(|&(row, i)| self.contains(self.data.samples(row).at(i)));
        let reverse = reverse && (from.is_some() || current.is_none());
        let n = self.data.series.len();
        for r in 0..n {
            let row = if reverse { n - 1 - r } else { r };
            let samples = self.data.samples(row);
            let mut range = samples.visible(self.x);
            if let Some((s, i)) = from {
                if (reverse && row > s) || (!reverse && row < s) {
                    continue;
                }
                if row == s {
                    if reverse {
                        range.end = i;
                    } else {
                        range.start = i + 1;
                    }
                }
            }
            let mut valid = |&i: &usize| self.contains(samples.at(i));
            let found = if reverse {
                range.rfind(&mut valid)
            } else {
                range.find(&mut valid)
            };
            if let Some(i) = found {
                return Some(ChartPointKey {
                    series: self.data.series[row].id,
                    point: samples.at(i).id,
                });
            }
        }
        from.and(current)
    }

    fn emit(
        &self,
        row: usize,
        run: Range<usize>,
        columns: usize,
        exact: bool,
        output: &mut ChartGeometry,
    ) {
        let samples = self.data.samples(row);
        let index = &self.data.indexes[row];
        let series = self.data.series[row].id;
        let mut previous = None;
        let mut push = |i: usize| {
            let p = samples.at(i);
            let xy = self.fractions(p);
            if self.contains(p) {
                let key = ChartPointKey {
                    series,
                    point: p.id,
                };
                output.points.push(ChartMark {
                    key,
                    position: self.position(xy),
                });
                if run.len() == 1 {
                    output.isolated.insert(key);
                }
            }
            if let Some(prev) = previous
                && let Some((a, b)) = clip_segment(prev, xy)
            {
                output.segments.push(ChartLine {
                    series,
                    start: self.position(a),
                    end: self.position(b),
                });
            }
            previous = Some(xy);
        };
        let mut i = run.start;
        if samples.at(i).x < self.x.minimum {
            push(i);
            i += 1;
        }
        let last = run.end - 1;
        let end = run.end - usize::from(samples.at(last).x > self.x.maximum);
        if exact {
            for j in i..end {
                push(j);
            }
        } else if i < end {
            // The column function must be identical at both ends of a bucket.
            // Project before assigning columns, including logarithmic axes.
            let column = |x| ((self.x_fraction(x) * columns as f64) as usize).min(columns - 1);
            // Estimate a column boundary from the endpoints of this run.
            // Verify both sides with the exact same projection as the slow
            // path. Nonuniform X, ties and rounding cannot change the result.
            let first = i;
            let x0 = self.x_fraction(samples.at(i).x) * columns as f64;
            let span = self.x_fraction(samples.at(end - 1).x) * columns as f64 - x0;
            let rate = if span > 0. {
                (end - 1 - first) as f64 / span
            } else {
                0.
            };
            while i < end {
                let col = column(samples.at(i).x);
                let same = |x| column(x) == col;
                let offset = ((col as f64 + 1. - x0) * rate).ceil() as usize;
                let hint = first.saturating_add(offset).clamp(i + 1, end);
                let next = if col + 1 == columns || span == 0. {
                    end
                } else if hint > i + 1 && !same(samples.at(hint - 1).x) {
                    samples.partition(i + 1..hint - 1, same)
                } else if hint < end && same(samples.at(hint).x) {
                    samples.partition(hint + 1..end, same)
                } else {
                    hint
                };
                if next - i <= 4 {
                    for j in i..next {
                        push(j);
                    }
                } else {
                    let peaks = samples.peaks(index, i..next);
                    let a = peaks.low.min(peaks.high) as usize;
                    let b = peaks.low.max(peaks.high) as usize;
                    push(i);
                    if a != i && a < next - 1 {
                        push(a);
                    }
                    if b != a && b < next - 1 {
                        push(b);
                    }
                    push(next - 1);
                }
                i = next;
            }
        }
        if end < run.end {
            push(last);
        }
    }
    pub(super) fn draw(
        model: &ChartModel,
        data: &ChartDataSeries,
        output: &mut ChartGeometry,
    ) -> Result<Self, ChartError> {
        let view = Self {
            data: data.clone(),
            x: model.x_range,
            y: model.y_range,
            x_scale: model.settings.x_scale,
            y_scale: model.settings.y_scale,
            x_domain: model.settings.x_scale.domain(model.x_range)?,
            y_domain: model.settings.y_scale.domain(model.y_range)?,
            plot: output.plot,
        };
        let columns = ((output.plot.width * model.pixel_scale).ceil() as usize)
            .clamp(1, MAX_CHART_COLUMNS / data.series.len().max(1));
        for (row, index) in data.indexes.iter().enumerate() {
            let samples = data.samples(row);
            let visible = samples.visible(view.x);
            let padded = visible.start.saturating_sub(1)..(visible.end + 1).min(samples.len());
            for run in &index.runs {
                let part = run.start.max(padded.start)..run.end.min(padded.end);
                if !part.is_empty() {
                    view.emit(row, part, columns, visible.len() <= columns * 4, output);
                }
            }
        }
        Ok(view)
    }
}
