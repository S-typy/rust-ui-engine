//! Ordered samples in a bounded, versioned ring. A snapshot owns only an
//! immutable root. Patching a batch copies modified leaves and their ancestors.
use super::*;

const LEAF: usize = 256;

#[derive(Clone, Copy, Debug, Default)]
struct Stats {
    bounds: Bounds,
    low: usize,
    high: usize,
}
impl Stats {
    fn extrema(self) -> Extrema {
        match self.bounds.y.range {
            Some(y) => Extrema {
                low: self.low as u32,
                high: self.high as u32,
                min: y.minimum,
                max: y.maximum,
            },
            None => Extrema::default(),
        }
    }
    fn scan(start: usize, points: &[ChartPoint]) -> Self {
        let mut s = Self::default();
        for (i, p) in points.iter().enumerate() {
            s.bounds.x.include(p.x);
            if let Some(y) = p.y {
                let old = s.bounds.y.range;
                if old.is_none_or(|r| y < r.minimum) {
                    s.low = start + i;
                }
                if old.is_none_or(|r| y > r.maximum) {
                    s.high = start + i;
                }
                s.bounds.y.include(y);
            }
        }
        s
    }
    // Merge in traversal order. On ties retain the first sample, even at wrap.
    fn then(mut self, right: Self) -> Self {
        if let Some(y) = right.bounds.y.range {
            let old = self.bounds.y.range;
            if old.is_none_or(|r| y.minimum < r.minimum) {
                self.low = right.low;
            }
            if old.is_none_or(|r| y.maximum > r.maximum) {
                self.high = right.high;
            }
        }
        for (target, extra) in [
            (&mut self.bounds.x, right.bounds.x),
            (&mut self.bounds.y, right.bounds.y),
        ] {
            if let Some(r) = extra.range {
                target.include(r.minimum);
                target.include(r.maximum);
                target.fractional |= extra.fractional;
            }
        }
        self
    }
}

// A 32-way tree takes at most four descents for 10 million samples.
// The summaries of sibling blocks are contiguous. Only the two edges of
// an extrema query need to descend another level.
const FANOUT: usize = 32;
const GROUP: usize = 32;

#[derive(Clone, Copy, Debug)]
struct Extrema {
    min: f64,
    max: f64,
    low: u32,
    high: u32,
}
impl Default for Extrema {
    fn default() -> Self {
        Self {
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
            low: 0,
            high: 0,
        }
    }
}
impl Extrema {
    fn merge(&mut self, other: Self) {
        if other.min < self.min {
            self.min = other.min;
            self.low = other.low;
        }
        if other.max > self.max {
            self.max = other.max;
            self.high = other.high;
        }
    }
    fn scan(&mut self, base: usize, points: &[ChartPoint]) {
        for (i, p) in points.iter().enumerate() {
            if let Some(y) = p.y {
                let key = (base + i) as u32;
                self.merge(Self {
                    min: y,
                    max: y,
                    low: key,
                    high: key,
                });
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Node {
    stats: Stats,
    children: Vec<Arc<Node>>,
    points: Vec<ChartPoint>,
    peaks: Vec<Extrema>,
}

impl Node {
    fn write(&mut self, base: usize, width: usize, start: usize, mut batch: &[ChartPoint]) {
        if width == LEAF {
            let offset = start - base;
            let overwrite = (self.points.len() - offset).min(batch.len());
            self.points[offset..offset + overwrite].copy_from_slice(&batch[..overwrite]);
            self.points.extend_from_slice(&batch[overwrite..]);
            self.stats = Stats::default();
            self.peaks.clear();
            for (i, group) in self.points.chunks(GROUP).enumerate() {
                let part = Stats::scan(base + i * GROUP, group);
                self.stats = self.stats.then(part);
                self.peaks.push(part.extrema());
            }
            return;
        }
        let step = width / FANOUT;
        let mut cursor = start;
        while !batch.is_empty() {
            let i = (cursor - base) / step;
            let child_base = base + i * step;
            let count = (child_base + step - cursor).min(batch.len());
            if i == self.children.len() {
                self.children.push(Arc::default());
                self.peaks.push(Extrema::default());
            }
            let child = Arc::make_mut(&mut self.children[i]);
            child.write(child_base, step, cursor, &batch[..count]);
            self.peaks[i] = child.stats.extrema();
            cursor += count;
            batch = &batch[count..];
        }
        self.stats = self
            .children
            .iter()
            .fold(Stats::default(), |s, n| s.then(n.stats));
    }
    fn at(&self, mut width: usize, mut i: usize) -> ChartPoint {
        let mut node = self;
        while width > LEAF {
            width /= FANOUT;
            node = &node.children[i / width];
            i %= width;
        }
        node.points[i]
    }
    fn query(&self, base: usize, width: usize, range: Range<usize>, out: &mut Extrema) {
        let step = if width == LEAF { GROUP } else { width / FANOUT };
        let mut start = range.start;
        while start < range.end {
            let i = (start - base) / step;
            let child_base = base + i * step;
            let end = (child_base + step).min(range.end);
            if start == child_base && end == child_base + step {
                out.merge(self.peaks[i]);
            } else if width == LEAF {
                out.scan(start, &self.points[start - base..end - base]);
            } else {
                self.children[i].query(child_base, step, start..end, out);
            }
            start = end;
        }
    }
}

#[derive(Debug)]
pub(super) struct Ring {
    identity: Arc<()>,
    revision: u64,
    capacity: usize,
    head: usize,
    pub(super) len: usize,
    root: Arc<Node>,
    pub(super) expanded: OnceLock<[ChartSeries; 1]>,
}
impl Ring {
    fn width(&self) -> usize {
        let mut width = LEAF;
        while width < self.capacity {
            width *= FANOUT;
        }
        width
    }
    pub(super) fn at(&self, i: usize) -> ChartPoint {
        self.root.at(self.width(), (self.head + i) % self.capacity)
    }
    pub(super) fn locate(&self, id: i64) -> Option<usize> {
        let (mut lo, mut hi) = (0, self.len);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.at(mid).id.cmp(&id) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return Some(mid),
            }
        }
        None
    }
    pub(super) fn peaks(&self, range: Range<usize>) -> Peaks {
        let start = (self.head + range.start) % self.capacity;
        let end = start + range.len();
        let mut stats = Extrema::default();
        self.root
            .query(0, self.width(), start..end.min(self.capacity), &mut stats);
        if end > self.capacity {
            self.root
                .query(0, self.width(), 0..end - self.capacity, &mut stats);
        }
        let logical =
            |slot: u32| ((slot as usize + self.capacity - self.head) % self.capacity) as u32;
        Peaks {
            low: logical(stats.low),
            high: logical(stats.high),
        }
    }
    fn push(
        &self,
        previous: &Index,
        batch: &[ChartPoint],
    ) -> Result<(Self, Index, usize), ChartError> {
        if batch.len() > self.capacity {
            return Err(ChartError::Capacity);
        }
        let evicted = (self.len + batch.len()).saturating_sub(self.capacity);
        let kept = self.len - evicted;
        let mut index = Index::default();
        for run in &previous.runs {
            if run.end > evicted {
                index
                    .runs
                    .push(run.start.saturating_sub(evicted)..run.end - evicted);
            }
        }
        let mut last = self.len.checked_sub(1).map(|i| self.at(i));
        for (i, p) in batch.iter().enumerate() {
            if !p.x.is_finite() || p.y.is_some_and(|y| !y.is_finite()) {
                return Err(ChartError::NonFinite);
            }
            if let Some(old) = last {
                if p.id == old.id {
                    return Err(ChartError::DuplicateIdentity);
                }
                if p.id < old.id || p.x < old.x {
                    return Err(ChartError::InvalidTopology);
                }
            }
            last = Some(*p);
            if p.y.is_some() {
                let at = kept + i;
                if let Some(run) = index.runs.last_mut().filter(|r| r.end == at) {
                    run.end += 1;
                } else {
                    if index.runs.len() >= MAX_CHART_RUNS {
                        return Err(ChartError::Capacity);
                    }
                    index.runs.push(at..at + 1);
                }
            }
        }
        let revision = self.revision.checked_add(1).ok_or(ChartError::Capacity)?;
        let start = (self.head + self.len) % self.capacity;
        let split = batch.len().min(self.capacity - start);
        let mut root = self.root.clone();
        let node = Arc::make_mut(&mut root);
        node.write(0, self.width(), start, &batch[..split]);
        if split < batch.len() {
            node.write(0, self.width(), 0, &batch[split..]);
        }
        Ok((
            Self {
                identity: self.identity.clone(),
                revision,
                capacity: self.capacity,
                head: (self.head + evicted) % self.capacity,
                len: kept + batch.len(),
                root,
                expanded: OnceLock::new(),
            },
            index,
            evicted,
        ))
    }
}

#[derive(Debug)]
struct State {
    data: ChartDataSeries,
    pending: bool,
}

/// Thread-safe publisher for one ordered XY series. Clones refer to the same
/// publisher. A single consumer takes a snapshot and fans it out to views.
#[derive(Clone, Debug)]
pub struct ChartStream(Arc<Mutex<State>>);

/// Publication result for a single atomic batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartAppend {
    pub revision: u64,
    pub retained: usize,
    pub evicted: usize,
    /// Schedule one host wake only when this flag is set.
    pub request_frame: bool,
}
impl ChartStream {
    pub fn new(id: u64, title: impl Into<String>, capacity: usize) -> Result<Self, ChartError> {
        if !(1..=MAX_CHART_SAMPLES).contains(&capacity) {
            return Err(ChartError::Capacity);
        }
        let mut data = ChartDataSeries::new(vec![ChartSeries {
            id,
            label: title.into(),
            points: vec![],
        }])?;
        data.ring = Some(Arc::new(Ring {
            identity: Arc::new(()),
            revision: 0,
            capacity,
            head: 0,
            len: 0,
            root: Arc::default(),
            expanded: OnceLock::new(),
        }));
        Ok(Self(Arc::new(Mutex::new(State {
            data,
            pending: false,
        }))))
    }
    /// IDs strictly increase, X never decreases. An invalid or oversized batch
    /// leaves both the previous snapshot and pending notification intact.
    pub fn append(&self, batch: &[ChartPoint]) -> Result<ChartAppend, ChartError> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let data = &state.data;
        let ring = data.ring.as_ref().unwrap();
        if batch.is_empty() {
            return Ok(ChartAppend {
                revision: ring.revision,
                retained: ring.len,
                evicted: 0,
                request_frame: false,
            });
        }
        let (next, index, evicted) = ring.push(&data.indexes[0], batch)?;
        let result = ChartAppend {
            revision: next.revision,
            retained: next.len,
            evicted,
            request_frame: !state.pending,
        };
        state.data = ChartDataSeries {
            series: data.series.clone(),
            bounds: next.root.stats.bounds,
            count: next.len,
            uniform: None,
            ring: Some(Arc::new(next)),
            indexes: Arc::from([index]),
        };
        state.pending = true;
        Ok(result)
    }
    /// Current history without consuming the wake notification.
    pub fn snapshot(&self) -> ChartDataSeries {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .data
            .clone()
    }
    /// Acknowledge one pending frame atomically with reading the latest history.
    pub fn take_pending(&self) -> Option<ChartDataSeries> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut state.pending).then(|| state.data.clone())
    }
}
impl ChartDataSeries {
    pub fn stream_revision(&self) -> Option<u64> {
        self.ring.as_ref().map(|r| r.revision)
    }
    pub fn stream_capacity(&self) -> Option<usize> {
        self.ring.as_ref().map(|r| r.capacity)
    }
    pub(in super::super) fn view_ranges(
        &self,
        settings: &ChartSettings,
        window: Option<usize>,
    ) -> Result<(ChartRange, ChartRange), ChartError> {
        let Some(ring) = &self.ring else {
            return self.bounds.ranges(settings);
        };
        let Some(window) = window.filter(|_| settings.x_range.is_none() && ring.len > 0) else {
            return self.bounds.ranges(settings);
        };
        let ends = [
            ring.at(ring.len.saturating_sub(window)).x,
            ring.at(ring.len - 1).x,
        ];
        let tail = settings.x_scale.automatic(ends.into_iter(), false)?;
        Ok((
            self.bounds.x.resolve(settings.x_scale, Some(tail))?,
            self.bounds.y.resolve(settings.y_scale, settings.y_range)?,
        ))
    }
}

impl ChartModel {
    /// Apply a new snapshot from the same stream. The latest range remains
    /// fixed during manual navigation and follows the tail on automatic X.
    pub fn update_stream(&mut self, data: ChartDataSeries) -> Result<bool, ChartError> {
        let current = self
            .source
            .as_ref()
            .and_then(|d| d.ring.as_ref())
            .ok_or(ChartError::InvalidView)?;
        let next = data.ring.as_ref().ok_or(ChartError::InvalidView)?;
        if !Arc::ptr_eq(&current.identity, &next.identity) {
            return Err(ChartError::StreamMismatch);
        }
        if next.revision < current.revision {
            return Err(ChartError::StaleSnapshot);
        }
        if next.revision == current.revision {
            return Ok(false);
        }
        let (x, y) = data.view_ranges(&self.settings, self.latest)?;
        self.selected = self
            .selected
            .filter(|key| data.sample(*key).is_some_and(|p| p.y.is_some()));
        self.bounds = Some(data.bounds);
        self.source = Some(Arc::new(data));
        self.x_range = x;
        self.y_range = y;
        self.cache = Arc::default();
        Ok(true)
    }
    /// Resume automatic X over the last count samples. Explicit Y is preserved.
    pub fn follow_latest(&mut self, count: usize) -> Result<bool, ChartError> {
        let data = self.source.as_ref().ok_or(ChartError::InvalidView)?;
        let capacity = data.stream_capacity().ok_or(ChartError::InvalidView)?;
        if count == 0 || count > capacity {
            return Err(ChartError::Capacity);
        }
        if self.latest == Some(count) && self.settings.x_range.is_none() {
            return Ok(false);
        }
        let mut settings = self.settings.clone();
        settings.x_range = None;
        let (x, y) = data.view_ranges(&settings, Some(count))?;
        self.settings = settings;
        self.x_range = x;
        self.y_range = y;
        self.latest = Some(count);
        self.cache = Arc::default();
        Ok(true)
    }
    pub fn is_following_latest(&self) -> bool {
        self.source.as_ref().is_some_and(|d| d.ring.is_some()) && self.settings.x_range.is_none()
    }
}
