//! Finite, bounded Cartesian data and the shared drawing/hit-test geometry.
use super::{
    chart_family::ChartFamily,
    chart_family_geometry::{self, ChartRegion},
};
use rust_desktop_ui_core::{Point, Rect};
use rust_desktop_ui_data::{CellValue, DataTable, FieldType};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};
#[path = "chart_series.rs"]
mod series;
pub use series::{
    ChartAppend, ChartDataSeries, ChartMarkerMode, ChartStream, MAX_CHART_COLUMNS, MAX_CHART_RUNS,
    MAX_CHART_SAMPLES,
};
#[path = "chart_cartesian.rs"]
mod cartesian;
pub use cartesian::ChartArea;
#[path = "chart_navigation.rs"]
mod navigation;
#[path = "chart_scale.rs"]
mod scale;
pub use scale::ChartScale;
#[path = "chart_panels.rs"]
mod panels;
pub use panels::{ChartIndicatorColors, ChartPanelDivider, ChartPanelLayout};
#[path = "chart_finance.rs"]
mod finance;
pub use finance::{
    ChartCandle, ChartCandleBucket, ChartCandleGlyph, ChartCandlePlot, ChartCandleSeries,
    ChartCandleStream, ChartIndicatorPanel, ChartIndicatorValues, ChartIndicators,
};
#[path = "chart_scatter.rs"]
mod scatter;
pub use scatter::{ChartDensityCell, MAX_CHART_DENSITY_CELLS};
#[path = "chart_stacked_area.rs"]
mod stacked_area;
#[path = "chart_time.rs"]
mod time;

pub const MAX_CHART_SERIES: usize = 16;
pub const MAX_CHART_POINTS: usize = 4096;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartView {
    #[default]
    Line,
    Scatter,
    /// Price candles and volume, constructed with ChartModel::from_candles.
    Candlestick,
    /// Open-left and close-right ticks on the high to low stem.
    Ohlc,
    Bar,
    /// Positive and negative observations accumulate separately at each X.
    StackedBar,
    /// A line filled to zero; each series requires strictly increasing X.
    Area,
    /// Signed cumulative bands on identical, strictly increasing X coordinates.
    /// A missing observation breaks that band and the bands stacked above it.
    StackedArea,
    /// The same line geometry, without axes or a legend in the presenter.
    Sparkline,
    Pie,
    Heatmap,
    Treemap,
    Sunburst,
    Sankey,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartRange {
    pub minimum: f64,
    pub maximum: f64,
}
impl ChartRange {
    fn validate(self) -> Result<(), ChartError> {
        if !self.minimum.is_finite()
            || !self.maximum.is_finite()
            || self.minimum >= self.maximum
            || !(self.maximum - self.minimum).is_finite()
        {
            return Err(ChartError::InvalidRange);
        }
        Ok(())
    }
    fn fraction(self, value: f64) -> Result<f64, ChartError> {
        let value = (value - self.minimum) / (self.maximum - self.minimum);
        if !value.is_finite() || value.abs() > 1e12 {
            return Err(ChartError::CoordinateOverflow);
        }
        Ok(value)
    }
    pub fn ticks(self) -> Result<Vec<f64>, ChartError> {
        self.validate()?;
        let mut values = Vec::new();
        for index in 0..=4 {
            let value = if index == 4 {
                self.maximum
            } else {
                self.minimum + (self.maximum - self.minimum) * (index as f64 / 4.0)
            };
            if values.last() != Some(&value) {
                values.push(value);
            }
        }
        Ok(values)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSettings {
    pub view: ChartView,
    pub x_scale: ChartScale,
    pub y_scale: ChartScale,
    pub x_range: Option<ChartRange>,
    pub y_range: Option<ChartRange>,
    pub legend: bool,
    pub x_title: String,
    pub y_title: String,
}
impl Default for ChartSettings {
    fn default() -> Self {
        Self {
            view: ChartView::Line,
            x_scale: ChartScale::Linear,
            y_scale: ChartScale::Linear,
            x_range: None,
            y_range: None,
            legend: true,
            x_title: String::new(),
            y_title: String::new(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartPoint {
    pub id: i64,
    pub x: f64,
    pub y: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSeries {
    pub id: u64,
    pub label: String,
    /// Input order is the line traversal order. NULL breaks a line.
    pub points: Vec<ChartPoint>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChartPointKey {
    pub series: u64,
    pub point: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartError {
    Capacity,
    InvalidLabel,
    DuplicateIdentity,
    NonFinite,
    InvalidRange,
    CoordinateOverflow,
    InvalidViewport,
    UnknownPoint,
    UnsupportedField,
    InexactInteger,
    InvalidView,
    InvalidWeight,
    InvalidTopology,
    DuplicateCategory,
    StreamMismatch,
    StaleSnapshot,
}
impl std::fmt::Display for ChartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Chart: {self:?}")
    }
}
impl std::error::Error for ChartError {}

fn label(value: &str) -> Result<(), ChartError> {
    if value.len() > 256 || value.chars().any(char::is_control) {
        return Err(ChartError::InvalidLabel);
    }
    Ok(())
}
impl ChartSeries {
    /// Reads an already accepted snapshot; performs no provider I/O or conversion
    /// through display strings. Integers outside ±2^53 are rejected.
    pub fn from_table(
        table: &DataTable,
        id: u64,
        title: impl Into<String>,
        x_field: &str,
        y_field: &str,
    ) -> Result<Self, ChartError> {
        let title = title.into();
        label(&title)?;
        if table.rows().len() > MAX_CHART_POINTS {
            return Err(ChartError::Capacity);
        }
        if x_field.len() > 256 || y_field.len() > 256 {
            return Err(ChartError::UnsupportedField);
        }
        let field = |name: &str| {
            let index = table
                .schema()
                .field_index(name)
                .ok_or(ChartError::UnsupportedField)?;
            if !matches!(
                table.schema().fields()[index].kind,
                FieldType::Integer | FieldType::Real
            ) {
                return Err(ChartError::UnsupportedField);
            }
            Ok(index)
        };
        let x = field(x_field)?;
        let y = field(y_field)?;
        let number = |v: &CellValue| match v {
            CellValue::Integer(v)
                if (-9_007_199_254_740_992..=9_007_199_254_740_992).contains(v) =>
            {
                Ok(*v as f64)
            }
            CellValue::Integer(_) => Err(ChartError::InexactInteger),
            CellValue::Real(v) if v.is_finite() => Ok(*v),
            _ => Err(ChartError::UnsupportedField),
        };
        let points = table
            .rows()
            .iter()
            .map(|row| {
                Ok(ChartPoint {
                    id: row.key,
                    x: number(&row.values[x])?,
                    y: if row.values[y] == CellValue::Null {
                        None
                    } else {
                        Some(number(&row.values[y])?)
                    },
                })
            })
            .collect::<Result<_, ChartError>>()?;
        Ok(Self {
            id,
            label: title,
            points,
        })
    }
}

#[derive(Clone, Debug)]
pub struct ChartModel {
    series: Arc<[ChartSeries]>,
    source: Option<Arc<ChartDataSeries>>,
    candles: Option<ChartCandleSeries>,
    studies: Option<Arc<finance::StudyIndex>>,
    panels: ChartPanelLayout,
    inks: ChartIndicatorColors,
    scatter: Option<Arc<scatter::Index>>,
    bounds: Option<series::Bounds>,
    latest: Option<usize>,
    pixel_scale: f32,
    markers: ChartMarkerMode,
    cache: Arc<Mutex<Option<Arc<ChartGeometry>>>>,
    family: Option<ChartFamily>,
    settings: ChartSettings,
    x_range: ChartRange,
    y_range: ChartRange,
    selected: Option<ChartPointKey>,
    stacks: Arc<cartesian::Stacks>,
}
fn automatic(values: impl Iterator<Item = f64>, zero: bool) -> Result<ChartRange, ChartError> {
    let mut minimum = f64::INFINITY;
    let mut maximum = f64::NEG_INFINITY;
    for v in values {
        minimum = minimum.min(v);
        maximum = maximum.max(v);
    }
    if minimum == f64::INFINITY {
        return Ok(ChartRange {
            minimum: 0.0,
            maximum: 1.0,
        });
    }
    if zero {
        minimum = minimum.min(0.0);
        maximum = maximum.max(0.0);
    }
    if minimum == maximum {
        let padding = minimum.abs().max(1.0) * 0.05;
        minimum -= padding;
        maximum += padding;
    }
    let range = ChartRange { minimum, maximum };
    range.validate()?;
    Ok(range)
}
impl ChartModel {
    pub fn new(series: Vec<ChartSeries>, settings: ChartSettings) -> Result<Self, ChartError> {
        if !matches!(
            settings.view,
            ChartView::Line
                | ChartView::Scatter
                | ChartView::Bar
                | ChartView::Sparkline
                | ChartView::StackedBar
                | ChartView::Area
                | ChartView::StackedArea
        ) {
            return Err(ChartError::InvalidView);
        }
        if (settings.x_scale != ChartScale::Linear || settings.y_scale != ChartScale::Linear)
            && !matches!(
                settings.view,
                ChartView::Line | ChartView::Scatter | ChartView::Sparkline
            )
        {
            return Err(ChartError::InvalidView);
        }
        if series.len() > MAX_CHART_SERIES {
            return Err(ChartError::Capacity);
        }
        label(&settings.x_title)?;
        label(&settings.y_title)?;
        let mut identities = HashSet::new();
        let mut bounds = series::Bounds::default();
        let mut count = 0usize;
        for s in &series {
            label(&s.label)?;
            if !identities.insert(s.id) {
                return Err(ChartError::DuplicateIdentity);
            }
            count = count
                .checked_add(s.points.len())
                .ok_or(ChartError::Capacity)?;
            if count > MAX_CHART_POINTS {
                return Err(ChartError::Capacity);
            }
            let mut keys = HashSet::new();
            for p in &s.points {
                if !keys.insert(p.id) {
                    return Err(ChartError::DuplicateIdentity);
                }
                if !p.x.is_finite() || p.y.is_some_and(|v| !v.is_finite()) {
                    return Err(ChartError::NonFinite);
                }
                bounds.x.include(p.x);
                if let Some(y) = p.y {
                    bounds.y.include(y);
                }
                for (scale, value) in [(settings.x_scale, Some(p.x)), (settings.y_scale, p.y)] {
                    if scale == ChartScale::UtcMilliseconds
                        && value.is_some_and(|v| v.fract() != 0.0)
                    {
                        return Err(ChartError::InvalidRange);
                    }
                }
            }
        }
        if matches!(
            settings.view,
            ChartView::Line | ChartView::Scatter | ChartView::Sparkline
        ) {
            return Self::simple(series.into(), None, bounds, settings);
        }
        let stacks = cartesian::validate(&series, settings.view)?;
        let mut x_range = match settings.x_range {
            Some(r) => r,
            None => settings.x_scale.automatic(
                series.iter().flat_map(|s| s.points.iter().map(|p| p.x)),
                false,
            )?,
        };
        let y_range = match settings.y_range {
            Some(r) => r,
            None if matches!(
                settings.view,
                ChartView::StackedBar | ChartView::StackedArea
            ) =>
            {
                automatic(
                    stacks
                        .iter()
                        .flatten()
                        .flatten()
                        .flat_map(|(a, b)| [*a, *b]),
                    true,
                )?
            }
            None => settings.y_scale.automatic(
                series
                    .iter()
                    .flat_map(|s| s.points.iter().filter_map(|p| p.y)),
                matches!(settings.view, ChartView::Bar | ChartView::Area),
            )?,
        };
        if matches!(settings.view, ChartView::Bar | ChartView::StackedBar)
            && settings.x_range.is_none()
        {
            let mut xs: Vec<f64> = series
                .iter()
                .flat_map(|s| s.points.iter().map(|p| p.x))
                .collect();
            xs.sort_by(f64::total_cmp);
            xs.dedup();
            if let Some(gap) = xs.windows(2).map(|w| w[1] - w[0]).reduce(f64::min) {
                // A half category interval on either side retains complete endpoint
                // bars. The geometry uses at most 80% of this category interval.
                let pad = gap * 0.5;
                x_range.minimum = (x_range.minimum - pad).next_down();
                x_range.maximum = (x_range.maximum + pad).next_up();
            }
        }
        settings.x_scale.domain(x_range)?;
        settings.y_scale.domain(y_range)?;
        // The complete normalized candidate is checked before publication, including
        // points outside explicit ranges. Extremely ill-conditioned scales refuse.
        for p in series.iter().flat_map(|s| &s.points) {
            settings.x_scale.fraction(x_range, p.x)?;
            if let Some(y) = p.y {
                settings.y_scale.fraction(y_range, y)?;
            }
        }
        for (base, end) in stacks.iter().flatten().flatten() {
            y_range.fraction(*base)?;
            y_range.fraction(*end)?;
        }
        Ok(Self {
            series: series.into(),
            source: None,
            candles: None,
            studies: None,
            panels: Default::default(),
            inks: Default::default(),
            scatter: None,
            bounds: None,
            pixel_scale: 1.,
            markers: ChartMarkerMode::Auto,
            latest: None,
            cache: Arc::default(),
            family: None,
            settings,
            x_range,
            y_range,
            selected: None,
            stacks: Arc::new(stacks),
        })
    }
    fn simple(
        series: Arc<[ChartSeries]>,
        source: Option<ChartDataSeries>,
        bounds: series::Bounds,
        settings: ChartSettings,
    ) -> Result<Self, ChartError> {
        let (x_range, y_range) = bounds.ranges(&settings)?;
        Ok(Self {
            series,
            source: source.map(Arc::new),
            candles: None,
            studies: None,
            panels: Default::default(),
            inks: Default::default(),
            scatter: None,
            bounds: Some(bounds),
            settings,
            x_range,
            y_range,
            selected: None,
            family: None,
            stacks: Arc::default(),
            latest: None,
            cache: Arc::default(),
            markers: ChartMarkerMode::Auto,
            pixel_scale: 1.,
        })
    }

    /// Opt in to indexed Line or Sparkline rendering, preserving the original keys.
    pub fn from_data_series(
        data: ChartDataSeries,
        settings: ChartSettings,
    ) -> Result<Self, ChartError> {
        if !matches!(settings.view, ChartView::Line | ChartView::Sparkline) {
            return Err(ChartError::InvalidView);
        }
        label(&settings.x_title)?;
        label(&settings.y_title)?;
        let bounds = data.bounds;
        Self::simple(data.series.clone(), Some(data), bounds, settings)
    }
    pub fn data_series(&self) -> Option<&ChartDataSeries> {
        self.source.as_deref()
    }
    pub fn replace_data_series(
        &mut self,
        data: ChartDataSeries,
        settings: ChartSettings,
    ) -> Result<(), ChartError> {
        let mut candidate = Self::from_data_series(data, settings)?;
        candidate.selected = self.selected.filter(|key| {
            self.family.is_none() && candidate.sample(*key).is_some_and(|p| p.y.is_some())
        });
        self.install(candidate);
        Ok(())
    }
    fn install(&mut self, mut candidate: Self) {
        candidate.markers = self.markers;
        candidate.pixel_scale = self.pixel_scale;
        *self = candidate;
    }
    pub fn marker_mode(&self) -> ChartMarkerMode {
        self.markers
    }
    pub fn set_marker_mode(&mut self, mode: ChartMarkerMode) {
        self.markers = mode;
    }
    /// Physical pixels per layout unit for indexed lines and scatter density.
    pub fn set_pixel_scale(&mut self, scale: f32) -> Result<bool, ChartError> {
        if !scale.is_finite() || scale <= 0. {
            return Err(ChartError::InvalidViewport);
        }
        if scale == self.pixel_scale {
            return Ok(false);
        }
        self.pixel_scale = scale;
        self.cache = Arc::default();
        Ok(true)
    }
    pub fn pixel_scale(&self) -> f32 {
        self.pixel_scale
    }
    /// Construct typed non-Cartesian data. Explicit X/Y ranges and axis titles
    /// are rejected because they do not describe these observations.
    pub fn from_family(family: ChartFamily, settings: ChartSettings) -> Result<Self, ChartError> {
        family.validate(settings.view)?;
        if settings.x_range.is_some()
            || settings.y_range.is_some()
            || !settings.x_title.is_empty()
            || !settings.y_title.is_empty()
            || settings.x_scale != ChartScale::Linear
            || settings.y_scale != ChartScale::Linear
        {
            return Err(ChartError::InvalidRange);
        }
        Ok(Self {
            series: Arc::default(),
            source: None,
            candles: None,
            studies: None,
            panels: Default::default(),
            inks: Default::default(),
            scatter: None,
            bounds: None,
            pixel_scale: 1.,
            markers: ChartMarkerMode::Auto,
            latest: None,
            cache: Arc::default(),
            family: Some(family),
            settings,
            x_range: ChartRange {
                minimum: 0.0,
                maximum: 1.0,
            },
            y_range: ChartRange {
                minimum: 0.0,
                maximum: 1.0,
            },
            selected: None,
            stacks: Arc::default(),
        })
    }
    pub fn family(&self) -> Option<&ChartFamily> {
        self.family.as_ref()
    }
    /// Atomically replace a family's accepted data and retain a selectable key.
    pub fn replace_family(
        &mut self,
        family: ChartFamily,
        settings: ChartSettings,
    ) -> Result<(), ChartError> {
        let mut candidate = Self::from_family(family, settings)?;
        candidate.selected = self.selected.filter(|key| {
            self.family.as_ref().is_some_and(|old| {
                std::mem::discriminant(old)
                    == std::mem::discriminant(candidate.family.as_ref().unwrap())
            }) && candidate.describe(*key).is_some()
        });
        self.install(candidate);
        Ok(())
    }
    /// Human-readable values in the observation's own units; used by the view
    /// and its accessible summary. A missing/zero partition has no selection.
    pub fn describe(&self, key: ChartPointKey) -> Option<String> {
        if let Some(family) = &self.family {
            return family.describe(key);
        }
        if self.candles.is_some() {
            return self.describe_candle(key);
        }
        let series = self.series.iter().find(|s| s.id == key.series)?;
        let point = self.sample(key)?;
        let mut description = format!(
            "{}: X {}, Y {}",
            series.label,
            self.settings.x_scale.format_value(point.x).ok()?,
            self.settings.y_scale.format_value(point.y?).ok()?
        );
        if matches!(
            self.settings.view,
            ChartView::StackedBar | ChartView::StackedArea
        ) {
            let row = self.series.iter().position(|s| s.id == key.series)?;
            let column = series.points.iter().position(|p| p.id == key.point)?;
            if let Some((base, end)) = self.stacks[row][column] {
                description.push_str(&format!(
                    "; интервал {} … {}",
                    Self::format_number(base),
                    Self::format_number(end)
                ));
            } else {
                description.push_str("; накопление недоступно");
            }
        }
        Some(description)
    }
    /// Legend labels in stable input order. Hierarchies use their root nodes;
    /// Heatmap uses its numeric scale and Sankey labels nodes on the plot.
    pub fn legend_labels(&self) -> Vec<&str> {
        match &self.family {
            Some(ChartFamily::Pie(slices)) => slices.iter().map(|s| s.label.as_str()).collect(),
            Some(ChartFamily::Hierarchy(nodes)) => {
                let roots: Vec<_> = nodes.iter().filter(|n| n.parent.is_none()).collect();
                if roots.len() == 1 {
                    let children: Vec<_> = nodes
                        .iter()
                        .filter(|n| n.parent == Some(roots[0].id))
                        .map(|n| n.label.as_str())
                        .collect();
                    if !children.is_empty() && children.len() <= MAX_CHART_SERIES {
                        return children;
                    }
                }
                roots.iter().map(|n| n.label.as_str()).collect()
            }
            Some(_) => vec![],
            None => self.series.iter().map(|s| s.label.as_str()).collect(),
        }
    }
    pub fn replace(
        &mut self,
        series: Vec<ChartSeries>,
        settings: ChartSettings,
    ) -> Result<(), ChartError> {
        let mut candidate = Self::new(series, settings)?;
        candidate.selected = self.selected.filter(|key| {
            self.family.is_none() && candidate.point(*key).is_some_and(|p| p.y.is_some())
        });
        self.install(candidate);
        Ok(())
    }
    pub(super) fn headers(&self) -> &[ChartSeries] {
        &self.series
    }
    /// Compatibility snapshot. Uniform signals, rings and candle closes expand on demand.
    /// Use sample for allocation-free reads.
    pub fn series(&self) -> &[ChartSeries] {
        if let Some(data) = &self.candles {
            return data.expanded();
        }
        self.source
            .as_deref()
            .map_or(&self.series, ChartDataSeries::expanded)
    }
    /// Tick coordinates in original units, aligned for the selected axis scale.
    pub fn x_ticks(&self) -> Result<Vec<f64>, ChartError> {
        self.settings.x_scale.ticks(self.x_range)
    }
    pub fn y_ticks(&self) -> Result<Vec<f64>, ChartError> {
        if self.candles.is_some()
            && self.settings.y_scale == ChartScale::Linear
            && let Some(ticks) = finance::price_ticks(self.y_range)
        {
            return Ok(ticks);
        }
        self.settings.y_scale.ticks(self.y_range)
    }
    /// Compact axis label; UTC context and dates are also present in the title.
    pub fn x_tick_label(&self, value: f64) -> Result<String, ChartError> {
        self.settings.x_scale.tick_label(self.x_range, value)
    }
    pub fn y_tick_label(&self, value: f64) -> Result<String, ChartError> {
        self.settings.y_scale.tick_label(self.y_range, value)
    }
    pub(super) fn cursor_coordinate(
        &self,
        horizontal: bool,
        fraction: f64,
    ) -> Result<f64, ChartError> {
        let (scale, range) = if horizontal {
            (self.settings.x_scale, self.x_range)
        } else {
            (self.settings.y_scale, self.y_range)
        };
        if fraction <= 0. {
            return Ok(range.minimum);
        }
        if fraction >= 1. {
            return Ok(range.maximum);
        }
        let d = scale.domain(range)?;
        scale.unproject(d.minimum + (d.maximum - d.minimum) * fraction)
    }
    pub(super) fn x_fraction(&self, value: f64) -> Result<f64, ChartError> {
        self.settings.x_scale.fraction(self.x_range, value)
    }
    pub(super) fn y_fraction(&self, value: f64) -> Result<f64, ChartError> {
        self.settings.y_scale.fraction(self.y_range, value)
    }
    pub(super) fn axis_titles(&self) -> [String; 2] {
        [
            (self.settings.x_scale, &self.settings.x_title, self.x_range),
            (self.settings.y_scale, &self.settings.y_title, self.y_range),
        ]
        .map(|(scale, title, range)| {
            let caption = scale.caption(title);
            if scale == ChartScale::UtcMilliseconds {
                let a = scale.format_value(range.minimum).unwrap();
                let b = scale.format_value(range.maximum).unwrap();
                if a[..10] == b[..10] {
                    format!("{caption} · {}", &a[..10])
                } else {
                    format!("{caption} · {} — {}", &a[..10], &b[..10])
                }
            } else {
                caption
            }
        })
    }
    pub fn settings(&self) -> &ChartSettings {
        &self.settings
    }
    pub fn x_range(&self) -> ChartRange {
        self.x_range
    }
    pub fn y_range(&self) -> ChartRange {
        self.y_range
    }
    pub fn selected(&self) -> Option<ChartPointKey> {
        self.selected
    }
    /// Get a single original observation without expanding compact data.
    pub fn sample(&self, key: ChartPointKey) -> Option<ChartPoint> {
        if self.candles.is_some() {
            return self.candle(key).copied().map(ChartCandle::point);
        }
        if let Some(data) = &self.source {
            return data.sample(key);
        }
        self.point(key).copied()
    }
    /// Borrow an observation. Like series(), this expands a compact source on demand.
    pub fn point(&self, key: ChartPointKey) -> Option<&ChartPoint> {
        if let Some(data) = &self.candles {
            return data.point(key);
        }
        if let Some(index) = &self.scatter {
            return index
                .locate(&self.series[0], key)
                .map(|i| &self.series[0].points[i]);
        }
        if let Some(data) = &self.source {
            return data.point(key);
        }
        self.series
            .iter()
            .find(|s| s.id == key.series)?
            .points
            .iter()
            .find(|p| p.id == key.point)
    }
    pub fn select(&mut self, key: Option<ChartPointKey>) -> Result<(), ChartError> {
        if key.is_some_and(|key| self.describe(key).is_none()) {
            return Err(ChartError::UnknownPoint);
        }
        self.selected = key;
        Ok(())
    }
    pub fn format_number(value: f64) -> String {
        let fixed = format!("{value:.3}");
        if fixed.len() > 12 || value != 0.0 && fixed.parse::<f64>().ok() == Some(0.0) {
            return format!("{value:.3e}");
        }
        let result = fixed.trim_end_matches('0').trim_end_matches('.');
        if result == "-0" {
            "0".into()
        } else {
            result.into()
        }
    }
    /// Geometry is clipped to `plot`. Positions are converted to f32 only after
    /// f64 range reduction; drawing and hit testing share these exact positions.
    /// An independent editable copy of the current drawing geometry.
    pub fn geometry(&self, plot: Rect) -> Result<ChartGeometry, ChartError> {
        self.shared_geometry(plot).map(|g| (*g).clone())
    }
    /// A one-plot cache shared across unchanged clones, selection and marker changes.
    pub fn shared_geometry(&self, plot: Rect) -> Result<Arc<ChartGeometry>, ChartError> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(g) = cache.as_ref()
            && g.plot == plot
        {
            return Ok(g.clone());
        }
        let g = Arc::new(self.build_geometry(plot)?);
        *cache = Some(g.clone());
        Ok(g)
    }
    fn build_geometry(&self, plot: Rect) -> Result<ChartGeometry, ChartError> {
        if [plot.x, plot.y, plot.width, plot.height]
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1e6)
            || plot.width < 1.0
            || plot.height < 1.0
        {
            return Err(ChartError::InvalidViewport);
        }
        let position = |x: f64, y: f64| {
            Point::new(
                (f64::from(plot.x) + x.clamp(0.0, 1.0) * f64::from(plot.width)) as f32,
                (f64::from(plot.y) + (1.0 - y.clamp(0.0, 1.0)) * f64::from(plot.height)) as f32,
            )
        };
        let mut result = ChartGeometry {
            plot,
            x_ticks: self.x_ticks()?,
            y_ticks: self.y_ticks()?,
            points: Vec::new(),
            segments: Vec::new(),
            bars: Vec::new(),
            areas: Vec::new(),
            regions: Vec::new(),
            raw: None,
            candles: None,
            scatter: None,
            density: Vec::new(),
            isolated: HashSet::new(),
        };
        if let Some(data) = &self.candles {
            result.candles = Some(Arc::new(ChartCandlePlot::draw(self, data, plot)?));
            return Ok(result);
        }
        if let Some(index) = &self.scatter {
            result.scatter = Some(Arc::new(scatter::View::draw(self, index, &mut result)?));
            return Ok(result);
        }
        if let Some(data) = &self.source {
            result.raw = Some(Arc::new(series::LineView::draw(self, data, &mut result)?));
            return Ok(result);
        }
        if let Some(family) = &self.family {
            result.x_ticks.clear();
            result.y_ticks.clear();
            result.regions = chart_family_geometry::geometry(family, self.settings.view, plot)?;
            result.points = result
                .regions
                .iter()
                .map(|r| ChartMark {
                    key: r.key,
                    position: r.anchor,
                })
                .collect();
            return Ok(result);
        }
        let slot = if matches!(self.settings.view, ChartView::Bar | ChartView::StackedBar) {
            let mut xs: Vec<f64> = self
                .series
                .iter()
                .flat_map(|s| &s.points)
                .map(|p| self.x_fraction(p.x))
                .collect::<Result<_, _>>()?;
            xs.sort_by(f64::total_cmp);
            xs.dedup();
            xs.windows(2)
                .map(|w| w[1] - w[0])
                .filter(|v| *v > 0.0)
                .fold(0.75f64, f64::min)
                * 0.8
        } else {
            0.
        };
        let stacked = matches!(
            self.settings.view,
            ChartView::StackedBar | ChartView::StackedArea
        );
        let count = if stacked {
            1.0
        } else {
            self.series.len().max(1) as f64
        };
        let baseline = if self.y_range.minimum >= 0.0 {
            0.0
        } else if self.y_range.maximum <= 0.0 {
            1.0
        } else {
            self.y_range.fraction(0.0)?
        };
        for (series_index, series) in self.series.iter().enumerate() {
            let mut previous = None;
            for (point_index, point) in series.points.iter().enumerate() {
                let Some(value) = point.y else {
                    previous = None;
                    continue;
                };
                let x = self.x_fraction(point.x)?;
                let (base, end) = if stacked {
                    let Some(span) = self.stacks[series_index][point_index] else {
                        continue;
                    };
                    span
                } else {
                    (0.0, value)
                };
                let y = self.y_fraction(end)?;
                let key = ChartPointKey {
                    series: series.id,
                    point: point.id,
                };
                if !matches!(self.settings.view, ChartView::Bar | ChartView::StackedBar)
                    && (0.0..=1.0).contains(&x)
                    && (0.0..=1.0).contains(&y)
                {
                    if matches!(self.settings.view, ChartView::Line | ChartView::Sparkline)
                        && previous.is_none()
                        && series
                            .points
                            .get(point_index + 1)
                            .is_none_or(|next| next.y.is_none())
                    {
                        result.isolated.insert(key);
                    }
                    result.points.push(ChartMark {
                        key,
                        position: position(x, y),
                    });
                }
                match self.settings.view {
                    ChartView::Line | ChartView::Sparkline | ChartView::Area => {
                        if let Some((px, py, _)) = previous
                            && let Some((a, b)) = clip_segment((px, py), (x, y))
                        {
                            result.segments.push(ChartLine {
                                series: series.id,
                                start: position(a.0, a.1),
                                end: position(b.0, b.1),
                            });
                        }
                        if self.settings.view == ChartView::Area
                            && let Some((px, py, previous_key)) = previous
                        {
                            cartesian::area(
                                &mut result.areas,
                                plot,
                                (px, py),
                                (x, y),
                                baseline,
                                previous_key,
                                key,
                            );
                        }
                        previous = Some((x, y, key));
                    }
                    ChartView::Scatter | ChartView::StackedArea => {}
                    ChartView::Bar | ChartView::StackedBar => {
                        let index = if stacked { 0 } else { series_index };
                        let baseline = if stacked {
                            self.y_range.fraction(base)?
                        } else {
                            baseline
                        };
                        let left = (x - slot / 2.0 + slot * index as f64 / count).max(0.0);
                        let right = (x - slot / 2.0 + slot * (index + 1) as f64 / count).min(1.0);
                        let top = y.max(baseline).min(1.0);
                        let bottom = y.min(baseline).max(0.0);
                        if right > left && top >= bottom && (top > bottom || y == baseline) {
                            let a = position(left, top);
                            let b = position(right, bottom);
                            result.bars.push(ChartBar {
                                key,
                                bounds: Rect::new(a.x, a.y, b.x - a.x, b.y - a.y),
                            });
                            result.points.push(ChartMark {
                                key,
                                position: position((left + right) / 2.0, y),
                            });
                        }
                    }
                    _ => unreachable!("family geometry is handled above"),
                }
            }
        }
        if self.settings.view == ChartView::StackedArea {
            stacked_area::geometry(self, &mut result)?;
        }
        Ok(result)
    }
}
// Liang–Barsky against the unit plot. Candidate normalization is already bounded.
fn clip_segment(a: (f64, f64), b: (f64, f64)) -> Option<((f64, f64), (f64, f64))> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let mut lo = 0.0f64;
    let mut hi = 1.0f64;
    for (p, q) in [(-dx, a.0), (dx, 1.0 - a.0), (-dy, a.1), (dy, 1.0 - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                lo = lo.max(r);
            } else {
                hi = hi.min(r);
            }
            if lo > hi {
                return None;
            }
        }
    }
    Some((
        (a.0 + lo * dx, a.1 + lo * dy),
        (a.0 + hi * dx, a.1 + hi * dy),
    ))
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartMark {
    pub key: ChartPointKey,
    pub position: Point,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartLine {
    pub series: u64,
    pub start: Point,
    pub end: Point,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartBar {
    pub key: ChartPointKey,
    pub bounds: Rect,
}
#[derive(Clone, Debug)]
pub struct ChartGeometry {
    pub plot: Rect,
    pub x_ticks: Vec<f64>,
    pub y_ticks: Vec<f64>,
    pub points: Vec<ChartMark>,
    pub segments: Vec<ChartLine>,
    pub bars: Vec<ChartBar>,
    pub areas: Vec<ChartArea>,
    pub regions: Vec<ChartRegion>,
    /// Nonempty cells instead of individual markers for a dense scatter viewport.
    pub density: Vec<ChartDensityCell>,
    candles: Option<Arc<ChartCandlePlot>>,
    scatter: Option<Arc<scatter::View>>,
    raw: Option<Arc<series::LineView>>,
    pub(super) isolated: HashSet<ChartPointKey>,
}
impl ChartGeometry {
    pub(super) fn indexed_rollover(&self, x: f64) -> Option<Vec<ChartMark>> {
        Some(self.raw.as_ref()?.rollover(x))
    }

    /// Resolve a visible observation, even if it is absent from the reduced path.
    pub fn mark(&self, key: ChartPointKey) -> Option<ChartMark> {
        if let Some(view) = &self.candles {
            return view.mark(key);
        }
        if let Some(view) = &self.scatter {
            return view.mark(key);
        }
        if let Some(view) = &self.raw {
            return view.mark(key);
        }
        self.points.iter().find(|p| p.key == key).copied()
    }

    pub(super) fn navigate(
        &self,
        current: Option<ChartPointKey>,
        reverse: bool,
    ) -> Option<ChartPointKey> {
        if let Some(view) = &self.candles {
            return view.navigate(current, reverse);
        }
        if let Some(view) = &self.scatter {
            return view.navigate(current, reverse);
        }
        if let Some(view) = &self.raw {
            return view.navigate(current, reverse);
        }
        if self.points.is_empty() {
            return None;
        }
        let index = match current {
            None if reverse => self.points.len() - 1,
            Some(k) => self
                .points
                .iter()
                .position(|p| p.key == k)
                .map(|i| {
                    if reverse {
                        i.saturating_sub(1)
                    } else {
                        (i + 1).min(self.points.len() - 1)
                    }
                })
                .unwrap_or(0),
            _ => 0,
        };
        Some(self.points[index].key)
    }
    /// Bars win over markers; equal-distance marks use series/input order.
    pub fn hit_test(&self, point: Point, radius: f32) -> Option<ChartPointKey> {
        if !radius.is_finite()
            || radius < 0.0
            || !point.x.is_finite()
            || !point.y.is_finite()
            || point.x < self.plot.x
            || point.x > self.plot.x + self.plot.width
            || point.y < self.plot.y
            || point.y > self.plot.y + self.plot.height
        {
            return None;
        }
        if let Some(view) = &self.candles {
            return view.hit(point, radius);
        }
        if let Some(view) = &self.scatter {
            return view.hit(point, radius);
        }
        if let Some(view) = &self.raw {
            return view.hit(point, radius);
        }
        if !self.regions.is_empty() {
            return self
                .regions
                .iter()
                .rev()
                .find(|r| r.contains(point, self.plot))
                .map(|r| r.key);
        }
        if let Some(bar) = self
            .bars
            .iter()
            .rev()
            .find(|bar| bar.bounds.contains(point.x, point.y))
        {
            return Some(bar.key);
        }
        let mut nearest = None;
        let mut distance = f64::from(radius).powi(2);
        for mark in &self.points {
            let d = (f64::from(mark.position.x) - f64::from(point.x)).powi(2)
                + (f64::from(mark.position.y) - f64::from(point.y)).powi(2);
            if d <= distance && (d < distance || nearest.is_none()) {
                distance = d;
                nearest = Some(mark.key);
            }
        }
        nearest.or_else(|| {
            self.areas
                .iter()
                .rev()
                .find_map(|area| area.hit_test(point, self.plot))
        })
    }
}
#[cfg(test)]
#[path = "chart_model_tests.rs"]
mod tests;
