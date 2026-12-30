//! Close-based indicators. Checkpoints cover sealed blocks only. The open
//! observation is always evaluated from the state before its block.
use super::*;

const STEP: usize = 128;

/// Periods count original candles, independent of the displayed UTC interval.
/// An absent field disables that calculation and its visual representation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartIndicators {
    pub sma: Option<usize>,
    pub ema: Option<usize>,
    /// Window and positive multiplier of the population standard deviation.
    pub bollinger: Option<(usize, f64)>,
    pub rsi: Option<usize>,
    /// Fast, slow and signal EMA periods.
    pub macd: Option<(usize, usize, usize)>,
}
impl Default for ChartIndicators {
    fn default() -> Self {
        Self {
            sma: Some(20),
            ema: Some(20),
            bollinger: Some((20, 2.)),
            rsi: Some(14),
            macd: Some((12, 26, 9)),
        }
    }
}
impl ChartIndicators {
    fn validate(self) -> Result<(), ChartError> {
        let mut periods = vec![self.sma, self.ema, self.rsi];
        if let Some((n, k)) = self.bollinger {
            if !k.is_finite() || k <= 0. {
                return Err(ChartError::InvalidRange);
            }
            periods.push(Some(n));
        }
        if let Some((fast, slow, signal)) = self.macd {
            if fast >= slow {
                return Err(ChartError::InvalidRange);
            }
            periods.extend([Some(fast), Some(slow), Some(signal)]);
        }
        if periods.iter().all(Option::is_none)
            || periods
                .into_iter()
                .flatten()
                .any(|n| !(1..=MAX_CHART_SAMPLES).contains(&n))
        {
            return Err(ChartError::InvalidRange);
        }
        Ok(())
    }
}

/// Values after consuming the close at `time`. Disabled and warming-up
/// indicators are absent. Histogram is MACD minus the signal line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChartIndicatorValues {
    pub time: i64,
    pub sma: Option<f64>,
    pub ema: Option<f64>,
    pub upper: Option<f64>,
    pub middle: Option<f64>,
    pub lower: Option<f64>,
    pub rsi: Option<f64>,
    pub macd: Option<f64>,
    pub signal: Option<f64>,
    pub histogram: Option<f64>,
}
impl ChartIndicatorValues {
    pub(crate) fn entries(self) -> [(&'static str, Option<f64>); 9] {
        [
            ("SMA", self.sma),
            ("EMA", self.ema),
            ("BB верх", self.upper),
            ("BB центр", self.middle),
            ("BB низ", self.lower),
            ("RSI", self.rsi),
            ("MACD", self.macd),
            ("Сигнал", self.signal),
            ("Гистограмма", self.histogram),
        ]
    }
    fn prices(self) -> [Option<f64>; 5] {
        [self.sma, self.ema, self.lower, self.middle, self.upper]
    }
}

/// An oscillator shares the candle time axis and has its own vertical range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartIndicatorPanel {
    pub bounds: Rect,
    pub range: ChartRange,
}
impl ChartIndicatorPanel {
    pub fn value_at(self, y: f32) -> f64 {
        let f = f64::from((y - self.bounds.y) / self.bounds.height).clamp(0., 1.);
        self.range.maximum - f * (self.range.maximum - self.range.minimum)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Average(f64);
impl Average {
    // Bootstrap a smoothed series with the arithmetic mean of its first n inputs.
    fn apply(&mut self, v: f64, count: usize, n: usize, wilder: bool) -> Option<f64> {
        let alpha = if count <= n {
            1. / count as f64
        } else if wilder {
            1. / n as f64
        } else {
            2. / (n as f64 + 1.)
        };
        self.0 += (v - self.0) * alpha;
        (count >= n).then_some(self.0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Window {
    mean: f64,
    m2: f64,
}
impl Window {
    // Welford update for the initial window, followed by replacement of the
    // oldest close. No subtraction of two large squared price averages.
    fn slide(&mut self, data: &ChartCandleSeries, i: usize, n: usize, v: f64) -> Option<f64> {
        if n == 1 {
            self.mean = v;
            return Some(v);
        }
        let before = self.mean;
        if i < n {
            self.mean += (v - before) / (i + 1) as f64;
            self.m2 += (v - before) * (v - self.mean);
        } else {
            let out = data.0.bars[i - n].close;
            self.mean += (v - out) / n as f64;
            self.m2 += (v - out) * ((v - self.mean) + (out - before));
            if self.m2 < 0. {
                self.m2 = 0.;
            }
        }
        (i + 1 >= n).then_some(self.mean)
    }
}
#[derive(Clone, Copy, Debug, Default)]
struct State {
    sma: Window,
    bands: Window,
    ema: Average,
    up: Average,
    down: Average,
    fast: Average,
    slow: Average,
    signal: Average,
}
impl State {
    fn push(
        &mut self,
        data: &ChartCandleSeries,
        i: usize,
        cfg: ChartIndicators,
    ) -> ChartIndicatorValues {
        let bar = data.0.bars[i];
        let v = bar.close;
        let mut out = ChartIndicatorValues {
            time: bar.time,
            ..Default::default()
        };
        if let Some(n) = cfg.sma {
            out.sma = self.sma.slide(data, i, n, v);
        }
        if let Some(n) = cfg.ema {
            out.ema = self.ema.apply(v, i + 1, n, false);
        }
        if let Some((n, k)) = cfg.bollinger
            && let Some(mean) = self.bands.slide(data, i, n, v)
        {
            let delta = k * (self.bands.m2 / n as f64).sqrt();
            out.lower = Some(mean - delta);
            out.middle = Some(mean);
            out.upper = Some(mean + delta);
        }
        if let Some(n) = cfg.rsi
            && i > 0
        {
            let change = v - data.0.bars[i - 1].close;
            let gain = self.up.apply(change.max(0.), i, n, true);
            let loss = self.down.apply((-change).max(0.), i, n, true);
            if let (Some(a), Some(b)) = (gain, loss) {
                out.rsi = Some(if a == b {
                    50.
                } else if b == 0. {
                    100.
                } else {
                    100. - 100. / (1. + a / b)
                });
            }
        }
        if let Some((fast, slow, signal)) = cfg.macd {
            let f = self.fast.apply(v, i + 1, fast, false);
            let s = self.slow.apply(v, i + 1, slow, false);
            if let (Some(f), Some(s)) = (f, s) {
                let macd = f - s;
                out.macd = Some(macd);
                out.signal = self.signal.apply(macd, i + 2 - slow, signal, false);
                out.histogram = out.signal.map(|v| macd - v);
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
struct Extent {
    low: f64,
    high: f64,
}
impl Default for Extent {
    fn default() -> Self {
        Self {
            low: f64::INFINITY,
            high: f64::NEG_INFINITY,
        }
    }
}
impl Extent {
    fn add(&mut self, v: ChartIndicatorValues) -> Result<(), ChartError> {
        for y in v.prices().into_iter().flatten() {
            if !y.is_finite() {
                return Err(ChartError::CoordinateOverflow);
            }
            self.low = self.low.min(y);
            self.high = self.high.max(y);
        }
        if [v.macd, v.signal, v.histogram, v.rsi]
            .into_iter()
            .flatten()
            .any(|x| !x.is_finite())
        {
            return Err(ChartError::CoordinateOverflow);
        }
        Ok(())
    }
    fn merge(&mut self, b: Self) {
        self.low = self.low.min(b.low);
        self.high = self.high.max(b.high);
    }
}
#[derive(Clone, Copy, Debug, Default)]
struct Block {
    end: State,
    extent: Extent,
}

#[derive(Clone, Debug)]
pub(in super::super) struct Index {
    cfg: ChartIndicators,
    blocks: Column<Block>,
}
impl Index {
    fn new(cfg: ChartIndicators, data: &ChartCandleSeries) -> Result<Self, ChartError> {
        cfg.validate()?;
        let mut index = Self {
            cfg,
            blocks: vec![].into(),
        };
        index.extend(data)?;
        Ok(index)
    }
    fn start(&self, block: usize) -> State {
        if block == 0 {
            State::default()
        } else {
            self.blocks[block - 1].end
        }
    }
    pub(super) fn extend(&mut self, data: &ChartCandleSeries) -> Result<(), ChartError> {
        // A coalesced update can correct the old last bar before appending.
        // Never reuse a checkpoint that included that open bar.
        let mut state = self.start(self.blocks.len());
        let mut extent = Extent::default();
        for i in self.blocks.len() * STEP..data.len() {
            extent.add(state.push(data, i, self.cfg))?;
            if (i + 1).is_multiple_of(STEP) && i + 1 < data.len() {
                self.blocks
                    .write(self.blocks.len(), Block { end: state, extent });
                extent = Extent::default();
            }
        }
        Ok(())
    }
    pub(super) fn at(&self, data: &ChartCandleSeries, i: usize) -> ChartIndicatorValues {
        let block = i / STEP;
        let mut state = self.start(block);
        for j in block * STEP..i {
            state.push(data, j, self.cfg);
        }
        state.push(data, i, self.cfg)
    }
    fn extent(&self, data: &ChartCandleSeries, r: Range<usize>) -> Result<Extent, ChartError> {
        let mut bounds = Extent::default();
        if r.is_empty() {
            return Ok(bounds);
        }
        for b in r.start / STEP..=(r.end - 1) / STEP {
            let from = b * STEP;
            let to = from + STEP;
            if from >= r.start && to <= r.end && b < self.blocks.len() {
                bounds.merge(self.blocks[b].extent);
            } else {
                let mut state = self.start(b);
                for i in from..to.min(r.end) {
                    let row = state.push(data, i, self.cfg);
                    if i >= r.start {
                        bounds.add(row)?;
                    }
                }
            }
        }
        Ok(bounds)
    }
}
impl ChartCandleSeries {
    pub(in super::super) fn study_ranges(
        &self,
        settings: &ChartSettings,
        studies: Option<&Index>,
    ) -> Result<(ChartRange, ChartRange), ChartError> {
        let (x, mut y) = self.ranges(settings)?;
        if let Some(index) = studies
            && settings.y_range.is_none()
        {
            let extent = index.extent(self, self.visible(x))?;
            if extent.low.is_finite() {
                let scale = settings.y_scale;
                let domain = scale.domain(y)?;
                let margin = (domain.maximum - domain.minimum) * 0.035;
                let lo = if extent.low > 0. || scale != ChartScale::Log10 {
                    scale.project(extent.low)? - margin
                } else {
                    domain.minimum
                };
                let hi = if extent.high > 0. || scale != ChartScale::Log10 {
                    scale.project(extent.high)? + margin
                } else {
                    domain.maximum
                };
                y = scale.raw(ChartRange {
                    minimum: lo.min(domain.minimum),
                    maximum: hi.max(domain.maximum),
                })?;
            }
        }
        Ok((x, y))
    }
}
impl ChartModel {
    /// Configure close-based indicators on a Candlestick or OHLC model.
    /// Passing None removes the overlays and oscillator panels.
    pub fn set_indicators(
        &mut self,
        settings: Option<ChartIndicators>,
    ) -> Result<bool, ChartError> {
        let data = self.candles.as_ref().ok_or(ChartError::InvalidView)?;
        if self.indicators() == settings {
            return Ok(false);
        }
        let index = settings
            .map(|s| Index::new(s, data).map(Arc::new))
            .transpose()?;
        let (x, y) = data.study_ranges(&self.settings, index.as_deref())?;
        self.studies = index;
        self.x_range = x;
        self.y_range = y;
        self.cache = Arc::default();
        Ok(true)
    }
    pub fn indicators(&self) -> Option<ChartIndicators> {
        self.studies.as_ref().map(|s| s.cfg)
    }
    /// Resolve a source candle by its stable series ID and UTC time.
    pub fn indicators_at(&self, key: ChartPointKey) -> Option<ChartIndicatorValues> {
        let data = self.candles.as_ref()?;
        Some(self.studies.as_ref()?.at(data, data.locate(key)?))
    }
}
