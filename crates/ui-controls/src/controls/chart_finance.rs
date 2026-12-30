//! Immutable UTC bars and exact range aggregation for two financial views.
use super::*;
use std::{ops::Range, sync::OnceLock};

/// One observation. Time in UTC milliseconds is its stable point ID.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartCandle {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}
#[path = "chart_candle_stream.rs"]
mod stream;
pub use stream::ChartCandleStream;
use stream::Column;
#[path = "chart_indicators.rs"]
mod indicators;
pub(super) use indicators::Index as StudyIndex;
pub use indicators::{ChartIndicatorPanel, ChartIndicatorValues, ChartIndicators};

impl ChartCandle {
    fn validate(self) -> Result<(), ChartError> {
        time::validate(self.time as f64)?;
        if ![self.open, self.high, self.low, self.close]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(ChartError::NonFinite);
        }
        if self.low > self.open.min(self.close) || self.high < self.open.max(self.close) {
            return Err(ChartError::InvalidRange);
        }
        Ok(())
    }

    pub(super) fn point(self) -> ChartPoint {
        ChartPoint {
            id: self.time,
            x: self.time as f64,
            y: Some(self.close),
        }
    }
}

/// A nonempty, contiguous span of original observations, in chronological order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartCandleBucket {
    pub first_time: i64,
    pub last_time: i64,
    pub count: usize,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u128,
}
impl From<ChartCandle> for ChartCandleBucket {
    fn from(c: ChartCandle) -> Self {
        Self {
            first_time: c.time,
            last_time: c.time,
            count: 1,
            open: c.open,
            high: c.high,
            low: c.low,
            close: c.close,
            volume: c.volume.into(),
        }
    }
}
impl ChartCandleBucket {
    fn merge(self, later: Self) -> Self {
        Self {
            last_time: later.last_time,
            count: self.count + later.count,
            high: self.high.max(later.high),
            low: self.low.min(later.low),
            close: later.close,
            volume: self.volume + later.volume,
            ..self
        }
    }
}

const BLOCK: usize = 32;
const FANOUT: usize = 8;
#[derive(Debug)]
struct Data {
    header: Arc<[ChartSeries]>,
    bars: Column<ChartCandle>,
    flat: OnceLock<Vec<ChartCandle>>,
    levels: Vec<Column<ChartCandleBucket>>,
    expanded: OnceLock<[ChartSeries; 1]>,
    bounds: series::Bounds,
}

/// Shared, time-ordered history. Cloning a series shares its index and samples.
#[derive(Clone, Debug)]
pub struct ChartCandleSeries(Arc<Data>, Option<stream::Stamp>);

impl ChartCandleSeries {
    /// Validate the complete history and build a compact hierarchy of summaries.
    pub fn new(
        id: u64,
        name: impl Into<String>,
        bars: Vec<ChartCandle>,
    ) -> Result<Self, ChartError> {
        let name = name.into();
        label(&name)?;
        if bars.len() > MAX_CHART_SAMPLES {
            return Err(ChartError::Capacity);
        }
        let mut previous = None;
        let mut bounds = series::Bounds::default();
        for c in &bars {
            if previous == Some(c.time) {
                return Err(ChartError::DuplicateIdentity);
            }
            if previous > Some(c.time) {
                return Err(ChartError::InvalidRange);
            }
            previous = Some(c.time);
            c.validate()?;
            bounds.x.include(c.time as f64);
            bounds.y.include(c.low);
            bounds.y.include(c.high);
        }
        let mut levels = vec![
            bars.chunks(BLOCK)
                .map(|s| {
                    s.iter()
                        .copied()
                        .map(ChartCandleBucket::from)
                        .reduce(ChartCandleBucket::merge)
                        .unwrap()
                })
                .collect::<Vec<_>>(),
        ];
        while levels.last().unwrap().len() > 1 {
            let next = levels
                .last()
                .unwrap()
                .chunks(FANOUT)
                .map(|s| s.iter().copied().reduce(ChartCandleBucket::merge).unwrap())
                .collect();
            levels.push(next);
        }
        Ok(Self(
            Arc::new(Data {
                header: Arc::from([ChartSeries {
                    id,
                    label: name,
                    points: vec![],
                }]),
                bars: bars.into(),
                flat: OnceLock::new(),
                levels: levels.into_iter().map(Column::from).collect(),
                expanded: OnceLock::new(),
                bounds,
            }),
            None,
        ))
    }
    pub fn id(&self) -> u64 {
        self.0.header[0].id
    }
    pub fn label(&self) -> &str {
        &self.0.header[0].label
    }
    pub fn len(&self) -> usize {
        self.0.bars.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Read one bar without materializing a streamed snapshot.
    pub fn get(&self, index: usize) -> Option<&ChartCandle> {
        (index < self.len()).then(|| &self.0.bars[index])
    }
    /// Contiguous view. A streamed tail is flattened lazily once per snapshot.
    pub fn bars(&self) -> &[ChartCandle] {
        self.0.bars.slice(&self.0.flat)
    }
    fn locate(&self, key: ChartPointKey) -> Option<usize> {
        if self.id() != key.series {
            return None;
        }
        let i = self.0.bars.partition(0..self.len(), |c| c.time < key.point);
        self.get(i).filter(|c| c.time == key.point).map(|_| i)
    }
    pub(super) fn expanded(&self) -> &[ChartSeries] {
        self.0.expanded.get_or_init(|| {
            [ChartSeries {
                id: self.id(),
                label: self.label().into(),
                points: (0..self.len()).map(|i| self.0.bars[i].point()).collect(),
            }]
        })
    }
    pub(super) fn point(&self, key: ChartPointKey) -> Option<&ChartPoint> {
        let i = self.locate(key)?;
        Some(&self.expanded()[0].points[i])
    }
    /// Exact OHLC and total volume on a half-open index range. Empty or invalid
    /// ranges return None. Only two partial blocks need individual samples.
    pub fn aggregate(&self, range: Range<usize>) -> Option<ChartCandleBucket> {
        if range.is_empty() || range.end > self.len() {
            return None;
        }
        let (mut a, mut b) = (range.start, range.end);
        let mut left: Option<ChartCandleBucket> = None;
        let mut right: Option<ChartCandleBucket> = None;
        for (i, width) in std::iter::once(BLOCK)
            .chain(std::iter::repeat(FANOUT))
            .enumerate()
        {
            let get = |j: usize| {
                if i == 0 {
                    self.0.bars[j].into()
                } else {
                    self.0.levels[i - 1][j]
                }
            };
            while a < b && !a.is_multiple_of(width) {
                let item = get(a);
                left = Some(left.map_or(item, |l| l.merge(item)));
                a += 1;
            }
            while a < b && !b.is_multiple_of(width) {
                b -= 1;
                let item = get(b);
                right = Some(right.map_or(item, |r| item.merge(r)));
            }
            if a == b {
                break;
            }
            a /= width;
            b /= width;
        }
        match (left, right) {
            (Some(l), Some(r)) => Some(l.merge(r)),
            _ => left.or(right),
        }
    }
    pub(super) fn nearest_time(&self, range: Range<usize>, t: f64) -> usize {
        let bars = &self.0.bars;
        let i = bars.partition(range.clone(), |c| (c.time as f64) < t);
        if i > range.start
            && (i == range.end || t - bars[i - 1].time as f64 <= bars[i].time as f64 - t)
        {
            i - 1
        } else {
            i
        }
    }
    pub(super) fn visible(&self, x: ChartRange) -> Range<usize> {
        self.0
            .bars
            .partition(0..self.len(), |c| (c.time as f64) < x.minimum)
            ..self
                .0
                .bars
                .partition(0..self.len(), |c| c.time as f64 <= x.maximum)
    }
    pub(super) fn ranges(
        &self,
        settings: &ChartSettings,
    ) -> Result<(ChartRange, ChartRange), ChartError> {
        let (mut x, mut y) = self.0.bounds.ranges(settings)?;
        let bars = &self.0.bars;
        if settings.x_range.is_none() && bars.len() >= 2 {
            let n = bars.len();
            x.minimum = (x.minimum - (bars[1].time - bars[0].time) as f64 * 0.5).max(time::MIN);
            x.maximum =
                (x.maximum + (bars[n - 1].time - bars[n - 2].time) as f64 * 0.5).min(time::MAX);
        }
        if settings.y_range.is_none()
            && let Some(s) = self.aggregate(self.visible(x))
        {
            let scale = settings.y_scale;
            let fit = scale.automatic([s.low, s.high].into_iter(), false)?;
            let domain = scale.domain(fit)?;
            let pad = (domain.maximum - domain.minimum) * 0.07;
            y = scale
                .raw(ChartRange {
                    minimum: domain.minimum - pad,
                    maximum: domain.maximum + pad,
                })
                .unwrap_or(fit);
        }
        Ok((x, y))
    }
}

impl ChartModel {
    /// Create a Candlestick or Ohlc model with UTC time and linear or log prices.
    pub fn from_candles(
        data: ChartCandleSeries,
        settings: ChartSettings,
    ) -> Result<Self, ChartError> {
        if !matches!(settings.view, ChartView::Candlestick | ChartView::Ohlc)
            || settings.x_scale != ChartScale::UtcMilliseconds
            || settings.y_scale == ChartScale::UtcMilliseconds
        {
            return Err(ChartError::InvalidView);
        }
        label(&settings.x_title)?;
        label(&settings.y_title)?;
        let mut model = Self::simple(data.0.header.clone(), None, data.0.bounds, settings)?;
        (model.x_range, model.y_range) = data.ranges(&model.settings)?;
        model.candles = Some(data);
        Ok(model)
    }
    pub fn candle_series(&self) -> Option<&ChartCandleSeries> {
        self.candles.as_ref()
    }
    pub fn candle(&self, key: ChartPointKey) -> Option<&ChartCandle> {
        let data = self.candles.as_ref()?;
        data.get(data.locate(key)?)
    }
    pub fn replace_candles(
        &mut self,
        data: ChartCandleSeries,
        settings: ChartSettings,
    ) -> Result<(), ChartError> {
        let same = self
            .candles
            .as_ref()
            .is_some_and(|prior| Arc::ptr_eq(&prior.0, &data.0));
        let mut next = Self::from_candles(data, settings)?;
        if same {
            next.studies = self.studies.clone();
            (next.x_range, next.y_range) = next
                .candles
                .as_ref()
                .unwrap()
                .study_ranges(&next.settings, next.studies.as_deref())?;
        } else if self.studies.is_some() {
            next.set_indicators(self.indicators())?;
        }
        next.selected = self
            .selected
            .filter(|k| self.candles.is_some() && next.candle(*k).is_some());
        self.install(next);
        Ok(())
    }
    pub(super) fn describe_candle(&self, key: ChartPointKey) -> Option<String> {
        let c = self.candle(key)?;
        Some(format!(
            "{}  {}  O {}  H {}  L {}  C {}  V {}",
            self.candle_series()?.label(),
            self.settings.x_scale.format_value(c.time as f64).ok()?,
            Self::format_number(c.open),
            Self::format_number(c.high),
            Self::format_number(c.low),
            Self::format_number(c.close),
            c.volume
        ))
    }
}

/// Price and volume rectangles clipped to the two plot panels. A flat candle
/// has a horizontal body. OHLC uses the open and close ticks instead.
#[derive(Clone, Debug)]
pub struct ChartCandleGlyph {
    pub bucket: ChartCandleBucket,
    pub center: f32,
    /// Values at the last original close in this displayed UTC bucket.
    pub indicators: Option<ChartIndicatorValues>,
    pub wick: Option<Rect>,
    pub body: Option<Rect>,
    pub open_tick: Option<Rect>,
    pub close_tick: Option<Rect>,
    pub volume: Option<Rect>,
    indices: Range<usize>,
}

/// Resolved UTC interval and shared price/volume geometry for the current view.
#[derive(Clone, Debug)]
pub struct ChartCandlePlot {
    pub price: Rect,
    pub rsi: Option<ChartIndicatorPanel>,
    pub macd: Option<ChartIndicatorPanel>,
    pub volume: Rect,
    pub max_volume: u128,
    pub interval_ms: i64,
    pub glyphs: Vec<ChartCandleGlyph>,
    data: ChartCandleSeries,
    visible: Range<usize>,
    x: ChartRange,
    y: ChartRange,
    scale: ChartScale,
}

// Prefer round price levels. Near the limits of f64 the ordinary range
// ticks handle subnormal intervals and unrepresentable spacing.
pub(super) fn price_ticks(range: ChartRange) -> Option<Vec<f64>> {
    let target = (range.maximum - range.minimum) / 5.;
    let unit = 10f64.powf(target.log10().floor());
    let step = [1., 2., 2.5, 5., 10.]
        .into_iter()
        .map(|n| n * unit)
        .find(|s| *s >= target && s.is_finite() && *s > 0.)?;
    let first = (range.minimum / step).ceil();
    if first.abs() >= (1u64 << 52) as f64 {
        return None;
    }
    let ticks = (0..=5)
        .map(|i| (first + f64::from(i)) * step)
        .filter(|v| *v >= range.minimum && *v <= range.maximum)
        .collect::<Vec<_>>();
    (ticks.len() >= 3 && ticks.windows(2).all(|pair| pair[0] < pair[1])).then_some(ticks)
}

// Fixed UTC periods deliberately preserve empty hours, weekends and other gaps.
fn interval(span: f64, width: f32) -> i64 {
    let max_columns = ((width / 8.) as usize).clamp(1, MAX_CHART_COLUMNS - 1);
    let needed = (span / max_columns as f64).ceil() as i64;
    const DAY: i64 = 86_400_000;
    [
        1,
        2,
        5,
        10,
        20,
        50,
        100,
        200,
        500,
        1000,
        2000,
        5000,
        10000,
        15000,
        30000,
        60000,
        120000,
        180000,
        300000,
        600000,
        900000,
        1800000,
        3600000,
        7200000,
        14400000,
        21600000,
        43200000,
        DAY,
        2 * DAY,
        7 * DAY,
        14 * DAY,
        30 * DAY,
        90 * DAY,
        180 * DAY,
        365 * DAY,
    ]
    .into_iter()
    .find(|&s| s >= needed)
    .unwrap_or_else(|| ((needed - 1) / (365 * DAY) + 1) * 365 * DAY)
}
impl ChartCandlePlot {
    pub fn visible_count(&self) -> usize {
        self.visible.len()
    }
    pub(super) fn draw(
        model: &ChartModel,
        data: &ChartCandleSeries,
        plot: Rect,
    ) -> Result<Self, ChartError> {
        let rsi = model.indicators().and_then(|cfg| cfg.rsi).is_some();
        let macd = model.indicators().and_then(|cfg| cfg.macd).is_some();
        let count = u8::from(rsi) + u8::from(macd);
        let section = |top: f32, height: f32| {
            Rect::new(
                plot.x,
                plot.y + plot.height * top,
                plot.width,
                plot.height * height,
            )
        };
        let (price, volume) = match count {
            0 => (section(0., 0.74), section(0.8, 0.2)),
            1 => (section(0., 0.53), section(0.57, 0.13)),
            _ => (section(0., 0.43), section(0.46, 0.10)),
        };
        let rsi = rsi.then(|| ChartIndicatorPanel {
            bounds: if count == 1 {
                section(0.74, 0.26)
            } else {
                section(0.59, 0.18)
            },
            range: ChartRange {
                minimum: 0.,
                maximum: 100.,
            },
        });
        let x = model.x_range;
        let visible = data.visible(x);
        let span = x.maximum - x.minimum;
        let interval_ms = interval(span, plot.width);
        let mut start = visible.start;
        let bars = &data.0.bars;
        let mut groups = Vec::new();
        let mut max_volume = 0;
        while start < visible.end {
            let end_time = (bars[start].time.div_euclid(interval_ms) + 1) * interval_ms;
            let end = bars.partition(start..visible.end, |c| c.time < end_time);
            let bucket = data.aggregate(start..end).unwrap();
            let middle = (bucket.first_time + bucket.last_time) as f64 * 0.5;
            let center = price.x + price.width * x.fraction(middle)? as f32;
            max_volume = max_volume.max(bucket.volume);
            groups.push((start..end, bucket, center));
            start = end;
        }
        let mut glyphs = Vec::with_capacity(groups.len());
        let y = |v: f64| -> Result<f32, ChartError> {
            Ok(price.y + price.height * (1. - model.y_fraction(v)?) as f32)
        };
        let ohlc = model.settings.view == ChartView::Ohlc;
        for (i, (indices, bucket, center)) in groups.iter().enumerate() {
            let cx = *center;
            let left = if i == 0 {
                f32::INFINITY
            } else {
                cx - groups[i - 1].2
            };
            let right = groups.get(i + 1).map_or(f32::INFINITY, |s| s.2 - cx);
            let width = (left.min(right) * 0.68).clamp(1., 18.);
            let half = width * 0.5;
            let stem = width.min(1.4);
            let vertical = |w: f32, high: f64, low: f64| -> Result<Option<Rect>, ChartError> {
                if high < model.y_range.minimum || low > model.y_range.maximum {
                    return Ok(None);
                }
                let top = y(high.min(model.y_range.maximum))?;
                let bottom = y(low.max(model.y_range.minimum))?;
                let height = (bottom - top).max(1.5);
                Ok(price.intersection(Rect::new(
                    cx - w * 0.5,
                    (top + bottom - height) * 0.5,
                    w,
                    height,
                )))
            };
            let tick = |x: f32, value: f64| -> Result<Option<Rect>, ChartError> {
                if !ohlc || !(model.y_range.minimum..=model.y_range.maximum).contains(&value) {
                    return Ok(None);
                }
                Ok(price.intersection(Rect::new(x, y(value)? - 0.9, half, 1.8)))
            };
            let vol = if bucket.volume > 0 {
                let height =
                    (volume.height * (bucket.volume as f64 / max_volume as f64) as f32).max(1.);
                volume.intersection(Rect::new(
                    cx - half,
                    volume.y + volume.height - height,
                    width,
                    height,
                ))
            } else {
                None
            };
            glyphs.push(ChartCandleGlyph {
                indices: indices.clone(),
                indicators: model
                    .studies
                    .as_ref()
                    .map(|index| index.at(data, indices.end - 1)),
                bucket: *bucket,
                center: cx,
                volume: vol,
                wick: vertical(stem, bucket.high, bucket.low)?,
                body: if ohlc {
                    None
                } else {
                    vertical(
                        width,
                        bucket.open.max(bucket.close),
                        bucket.open.min(bucket.close),
                    )?
                },
                open_tick: tick(cx - half, bucket.open)?,
                close_tick: tick(cx, bucket.close)?,
            });
        }
        let macd = if macd {
            let peak = glyphs
                .iter()
                .filter_map(|g| g.indicators)
                .flat_map(|v| [v.macd, v.signal, v.histogram])
                .flatten()
                .map(f64::abs)
                .fold(0., f64::max);
            let max = if peak > 0. { peak * 1.12 } else { 1. };
            if !(max * 2.).is_finite() {
                return Err(ChartError::CoordinateOverflow);
            }
            Some(ChartIndicatorPanel {
                bounds: if count == 1 {
                    section(0.74, 0.26)
                } else {
                    section(0.8, 0.20)
                },
                range: ChartRange {
                    minimum: -max,
                    maximum: max,
                },
            })
        } else {
            None
        };
        Ok(Self {
            price,
            rsi,
            macd,
            volume,
            max_volume,
            interval_ms,
            glyphs,
            data: data.clone(),
            visible,
            x,
            y: model.y_range,
            scale: model.settings.y_scale,
        })
    }
    fn key(&self, i: usize) -> ChartPointKey {
        ChartPointKey {
            series: self.data.id(),
            point: self.data.0.bars[i].time,
        }
    }
    pub(super) fn mark(&self, key: ChartPointKey) -> Option<ChartMark> {
        let i = self.data.locate(key)?;
        if !self.visible.contains(&i) {
            return None;
        }
        let c = self.data.0.bars[i];
        let f = self.scale.fraction(self.y, c.close).ok()?;
        if !(0.0..=1.0).contains(&f) {
            return None;
        }
        Some(ChartMark {
            key,
            position: Point::new(
                self.price.x + self.price.width * self.x.fraction(c.time as f64).ok()? as f32,
                self.price.y + self.price.height * (1. - f) as f32,
            ),
        })
    }
    pub(super) fn navigate(
        &self,
        current: Option<ChartPointKey>,
        reverse: bool,
    ) -> Option<ChartPointKey> {
        if self.visible.is_empty() {
            return None;
        }
        let first = self.visible.start;
        let last = self.visible.end - 1;
        let index = current
            .and_then(|k| self.data.locate(k))
            .filter(|i| self.visible.contains(i));
        Some(self.key(match (index, reverse) {
            (Some(i), true) => i.saturating_sub(1).max(first),
            (Some(i), false) => (i + 1).min(last),
            (None, true) => last,
            (None, false) => first,
        }))
    }
    pub(super) fn hit(&self, q: Point, radius: f32) -> Option<ChartPointKey> {
        let oscillator = [self.rsi, self.macd]
            .into_iter()
            .flatten()
            .any(|axis| axis.bounds.contains(q.x, q.y));
        let mut best = None;
        let mut distance = f32::INFINITY;
        for g in &self.glyphs {
            if oscillator {
                let dx = (q.x - g.center).abs();
                if dx <= radius.max(0.5) && dx < distance {
                    best = Some(g);
                    distance = dx;
                }
                continue;
            }
            for r in [g.wick, g.body, g.open_tick, g.close_tick, g.volume]
                .into_iter()
                .flatten()
            {
                let dx = q.x - q.x.clamp(r.x, r.x + r.width);
                let dy = q.y - q.y.clamp(r.y, r.y + r.height);
                let d = dx * dx + dy * dy;
                if d <= radius * radius && d < distance {
                    best = Some(g);
                    distance = d;
                }
            }
        }
        let range = best?.indices.clone();
        let t = self.x.minimum
            + (self.x.maximum - self.x.minimum)
                * f64::from((q.x - self.price.x) / self.price.width);
        Some(self.key(self.data.nearest_time(range, t)))
    }
}
impl ChartGeometry {
    pub fn candle_plot(&self) -> Option<&ChartCandlePlot> {
        self.candles.as_deref()
    }
    pub(crate) fn candle_description(&self) -> Option<String> {
        let p = self.candle_plot()?;
        let (divisor, unit) = [
            (86400000, "дн."),
            (3600000, "ч"),
            (60000, "мин"),
            (1000, "с"),
            (1, "мс"),
        ]
        .into_iter()
        .find(|(d, _)| p.interval_ms % d == 0)
        .unwrap();
        Some(format!(
            "Видно записей {}   ·   Свечей {}   ·   Интервал {} {}   ·   Объём {}",
            p.visible_count(),
            p.glyphs.len(),
            p.interval_ms / divisor,
            unit,
            p.glyphs.iter().map(|g| g.bucket.volume).sum::<u128>()
        ))
    }
}
