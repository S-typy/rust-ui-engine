//! Shared immutable histories with copy-on-write updates at the open end.
use super::*;
use std::ops::Index;

const PAGE: usize = 256;
#[derive(Clone, Debug)]
struct Segment<T>(Vec<Arc<Vec<T>>>);

/// The input array stays contiguous. Only its last item and new tail need
/// writable storage. Two levels keep clones bounded even after millions of appends.
#[derive(Clone, Debug)]
pub(super) struct Column<T> {
    base: Arc<Vec<T>>,
    tail: Vec<Arc<Segment<T>>>,
    len: usize,
}
impl<T> From<Vec<T>> for Column<T> {
    fn from(values: Vec<T>) -> Self {
        Self {
            len: values.len(),
            base: Arc::new(values),
            tail: vec![],
        }
    }
}
impl<T> Index<usize> for Column<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        let start = self.base.len().saturating_sub(1);
        if i < start || self.tail.is_empty() {
            return &self.base[i];
        }
        let offset = i - start;
        &self.tail[offset / PAGE / PAGE].0[offset / PAGE % PAGE][offset % PAGE]
    }
}
impl<T: Copy> Column<T> {
    pub(super) fn len(&self) -> usize {
        self.len
    }
    pub(super) fn slice<'a>(&'a self, cache: &'a OnceLock<Vec<T>>) -> &'a [T] {
        if self.tail.is_empty() {
            return &self.base;
        }
        cache.get_or_init(|| (0..self.len).map(|i| self[i]).collect())
    }
    pub(super) fn partition(
        &self,
        range: Range<usize>,
        mut before: impl FnMut(&T) -> bool,
    ) -> usize {
        let (mut lo, mut hi) = (range.start, range.end);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if before(&self[mid]) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }
    // The index is either the open item or the next item.
    pub(super) fn write(&mut self, i: usize, item: T) {
        debug_assert!(i == self.len || i + 1 == self.len);
        if self.tail.is_empty()
            && i == self.len
            && let Some(&last) = self.base.last()
        {
            self.write(i - 1, last);
        }
        let offset = i - self.base.len().saturating_sub(1);
        let segment = offset / PAGE / PAGE;
        if segment == self.tail.len() {
            self.tail.push(Arc::new(Segment(vec![])));
        }
        let pages = &mut Arc::make_mut(&mut self.tail[segment]).0;
        let page = offset / PAGE % PAGE;
        if page == pages.len() {
            pages.push(Arc::default());
        }
        let values = Arc::make_mut(&mut pages[page]);
        if i == self.len {
            values.push(item);
            self.len += 1;
        } else if values.is_empty() {
            values.push(item);
        } else {
            values[offset % PAGE] = item;
        }
    }
}

impl Data {
    fn fork(&self) -> Self {
        Self {
            header: self.header.clone(),
            bars: self.bars.clone(),
            levels: self.levels.clone(),
            bounds: self.bounds,
            expanded: OnceLock::new(),
            flat: OnceLock::new(),
        }
    }
    fn upsert(&mut self, c: ChartCandle) -> Result<(), ChartError> {
        c.validate()?;
        let n = self.bars.len();
        let same = n > 0 && self.bars[n - 1].time == c.time;
        if n > 0 && self.bars[n - 1].time > c.time {
            return Err(ChartError::StaleSnapshot);
        }
        if !same && n == MAX_CHART_SAMPLES {
            return Err(ChartError::Capacity);
        }
        self.bars.write(n - usize::from(same), c);
        let mut i = (self.bars.len() - 1) / BLOCK;
        let mut summary = (i * BLOCK..self.bars.len())
            .map(|j| ChartCandleBucket::from(self.bars[j]))
            .reduce(ChartCandleBucket::merge)
            .unwrap();
        let mut depth = 0;
        loop {
            if depth == self.levels.len() {
                self.levels.push(Vec::new().into());
            }
            let level = &mut self.levels[depth];
            level.write(i, summary);
            if i == 0 {
                break;
            }
            i /= FANOUT;
            summary = (i * FANOUT..level.len())
                .map(|j| level[j])
                .reduce(ChartCandleBucket::merge)
                .unwrap();
            depth += 1;
        }
        // A correction can retract the previous global maximum or minimum.
        self.bounds = series::Bounds::default();
        self.bounds.x.include(summary.first_time as f64);
        self.bounds.x.include(summary.last_time as f64);
        self.bounds.y.include(summary.low);
        self.bounds.y.include(summary.high);
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(super) struct Stamp {
    identity: Arc<()>,
    revision: u64,
}
#[derive(Debug)]
struct State {
    data: ChartCandleSeries,
    pending: bool,
}

/// A single-consumer publisher of complete candles. Producers may share clones.
#[derive(Clone, Debug)]
pub struct ChartCandleStream(Arc<Mutex<State>>);
impl ChartCandleStream {
    pub fn new(mut initial: ChartCandleSeries) -> Self {
        initial.1 = Some(Stamp {
            identity: Arc::new(()),
            revision: 0,
        });
        Self(Arc::new(Mutex::new(State {
            data: initial,
            pending: false,
        })))
    }
    /// A matching timestamp replaces the whole open candle, including volume.
    /// A later timestamp finalizes it and appends a candle. The entire batch
    /// is atomic. Histories stop at MAX_CHART_SAMPLES without eviction.
    pub fn publish(&self, batch: &[ChartCandle]) -> Result<ChartAppend, ChartError> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut stamp = state.data.1.clone().unwrap();
        let request_frame = !state.pending && !batch.is_empty();
        if !batch.is_empty() {
            let mut next = state.data.0.fork();
            for c in batch {
                next.upsert(*c)?;
            }
            stamp.revision = stamp.revision.checked_add(1).ok_or(ChartError::Capacity)?;
            state.data = ChartCandleSeries(Arc::new(next), Some(stamp.clone()));
            state.pending = true;
        }
        Ok(ChartAppend {
            revision: stamp.revision,
            request_frame,
            evicted: 0,
            retained: state.data.len(),
        })
    }
    /// Read without acknowledging a pending publication.
    pub fn snapshot(&self) -> ChartCandleSeries {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .data
            .clone()
    }
    /// Acknowledge and return the most recent pending snapshot.
    pub fn take_pending(&self) -> Option<ChartCandleSeries> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut state.pending).then(|| state.data.clone())
    }
}
impl ChartCandleSeries {
    pub fn stream_revision(&self) -> Option<u64> {
        self.1.as_ref().map(|s| s.revision)
    }
}
impl ChartModel {
    /// Apply a newer snapshot of the same publisher, preserving selection and view.
    pub fn update_candle_stream(&mut self, next: ChartCandleSeries) -> Result<bool, ChartError> {
        let current = self
            .candle_series()
            .and_then(|d| d.1.as_ref())
            .ok_or(ChartError::InvalidView)?;
        let stamp = next.1.as_ref().ok_or(ChartError::InvalidView)?;
        if !Arc::ptr_eq(&stamp.identity, &current.identity) {
            return Err(ChartError::StreamMismatch);
        }
        if stamp.revision < current.revision {
            return Err(ChartError::StaleSnapshot);
        }
        if stamp.revision == current.revision {
            return Ok(false);
        }
        let mut studies = self.studies.clone();
        if let Some(index) = &mut studies {
            Arc::make_mut(index).extend(&next)?;
        }
        let (x, y) = next.study_ranges(&self.settings, studies.as_deref())?;
        self.studies = studies;
        self.x_range = x;
        self.y_range = y;
        self.bounds = Some(next.0.bounds);
        self.candles = Some(next);
        self.cache = Arc::default();
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Controls, Theme};
    use rust_desktop_ui_core::{LayoutStyle, Length, Size};

    #[test]
    fn preflight_and_paint_leave_both_compatibility_arrays_lazy() {
        let c = ChartCandle {
            time: 0,
            open: 12.,
            close: 13.,
            low: 11.,
            high: 14.,
            volume: 300,
        };
        let feed = ChartCandleStream::new(ChartCandleSeries::new(1, "Quotes", vec![c]).unwrap());
        let model = ChartModel::from_candles(
            feed.snapshot(),
            ChartSettings {
                x_scale: ChartScale::UtcMilliseconds,
                view: ChartView::Candlestick,
                ..Default::default()
            },
        )
        .unwrap();
        let mut ui = Controls::new(Theme::FluentLight).unwrap();
        let id = ui
            .chart(
                ui.root(),
                model,
                LayoutStyle {
                    width: Length::Percent(1.),
                    height: Length::Percent(1.),
                    ..Default::default()
                },
            )
            .unwrap();
        let size = Size::new(900., 620.);
        ui.update(size).unwrap();
        feed.publish(&[ChartCandle { time: 60000, ..c }]).unwrap();
        let next = feed.take_pending().unwrap();
        ui.update_chart_candles(id, next.clone()).unwrap();
        ui.update(size).unwrap();
        assert!(ui.chart_semantic_value(id).unwrap().ends_with("Записей 2"));
        assert!(next.0.flat.get().is_none());
        assert!(next.0.expanded.get().is_none());
    }
}
