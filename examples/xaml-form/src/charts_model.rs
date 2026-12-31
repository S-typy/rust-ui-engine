use crate::form::Form;
use rust_desktop_ui_controls::{
    ButtonChrome, ButtonContentLayout, ButtonStyle, ChartCandle, ChartCandleSeries,
    ChartCursorMode, ChartCursorSettings, ChartDataSeries, ChartModel, ChartPoint, ChartRange,
    ChartScale, ChartSeries, ChartSettings, ChartView,
};
use rust_desktop_ui_core::{Edges, LayoutStyle, Length, Size, WidgetId};
use rust_desktop_ui_platform_winit::{DesktopApp, EventResponse, PlatformEvent, accesskit};
use rust_desktop_ui_xaml::WindowDefinition;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
#[path = "charts_family_model.rs"]
mod family;
#[path = "charts_live.rs"]
mod live;
#[path = "charts_settings.rs"]
mod preferences;
#[path = "charts_profile.rs"]
mod profile;
#[path = "charts_quotes.rs"]
mod quotes;
fn signal(generation: u32) -> Result<ChartDataSeries, String> {
    let mut values = (0..1_000_000)
        .map(|i| {
            let x = i as f64 / 1_000_000.;
            let angle = std::f64::consts::TAU * (x * (5. + x * 14.) + 0.07 * f64::from(generation));
            (0.65 + 0.22 * (x * 25.).sin()) * angle.sin() + 0.065 * (x * 1400.).cos()
        })
        .collect::<Vec<_>>();
    values[500_001] = 1.4;
    values[500_002] = -1.35;
    ChartDataSeries::uniform(101, "Сигнал · 1 000 000", 0, 0., 1., values).map_err(error)
}

const MINUTE: i64 = 60_000;
const END: i64 = 1_767_225_600_000;
const HISTORY: usize = 1_000_000;
fn prices(generation: u32) -> Result<(ChartCandleSeries, ChartModel), String> {
    let mut seed = u64::from(generation) + 17;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as f64 / u32::MAX as f64
    };
    let mut open = 12500_i64;
    let mut bars = Vec::with_capacity(HISTORY);
    let mut closes = Vec::with_capacity(HISTORY);
    let start = END - (HISTORY - 1) as i64 * MINUTE;
    for i in 0..HISTORY {
        let trend = 12500. + 2200. * (i as f64 / 56000.).sin() + 900. * (i as f64 / 9300.).cos();
        let delta =
            ((random() + random() - 1.) * 48. + (trend - open as f64) * 0.004).round() as i64;
        let close = open + delta;
        let high = open.max(close) + (random() * 15.) as i64;
        let low = open.min(close) - (random() * 15.) as i64;
        // Vary activity over longer periods so weekly totals retain structure.
        let activity = 1.0 + 0.38 * (i as f64 / 24800.).sin() + 0.27 * (i as f64 / 4990.).cos();
        bars.push(ChartCandle {
            time: start + i as i64 * MINUTE,
            open: open as f64 / 100.,
            high: high as f64 / 100.,
            low: low as f64 / 100.,
            close: close as f64 / 100.,
            volume: ((100. + delta.abs() as f64 * 18. + random() * 600.) * activity).round() as u64,
        });
        closes.push(close as f64 / 100.);
        open = close;
    }
    let spark = ChartDataSeries::uniform(106, "Закрытие", 0, start as f64, MINUTE as f64, closes)
        .map_err(error)?;
    Ok((
        ChartCandleSeries::new(105, "Демо · 1 млн минут", bars).map_err(error)?,
        ChartModel::from_data_series(
            spark,
            ChartSettings {
                view: ChartView::Sparkline,
                x_scale: ChartScale::UtcMilliseconds,
                ..Default::default()
            },
        )
        .map_err(error)?,
    ))
}

// Deterministic two-arm cloud and a marginal histogram in original X units.
fn cloud(generation: u32) -> (ChartSeries, ChartSeries) {
    let mut state = 73u32;
    let mut unit = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(state) / 4294967296.
    };
    let mut bins = [0u32; 160];
    let points = (0..1_000_000)
        .map(|id| {
            let r = unit().powf(1.45);
            let spread = (unit() + unit() + unit() - 1.5) * (0.65 + 0.38 * r);
            let angle = 5.8 * r
                + spread
                + 0.28 * f64::from(generation)
                + std::f64::consts::PI * (id % 2) as f64;
            let (s, c) = angle.sin_cos();
            let x = 92. * r * c + 7. * (unit() - 0.5);
            let y = 45. * r * s + 4. * (unit() - 0.5);
            bins[((x + 100.) / 1.25) as usize] += 1;
            ChartPoint { id, x, y: Some(y) }
        })
        .collect();
    (
        ChartSeries {
            id: 103,
            label: "Облако · 1 000 000".into(),
            points,
        },
        ChartSeries {
            id: 104,
            label: "Число точек".into(),
            points: bins
                .into_iter()
                .enumerate()
                .map(|(i, count)| ChartPoint {
                    id: i as i64,
                    x: -100. + (i as f64 + 0.5) * 1.25,
                    y: Some(f64::from(count)),
                })
                .collect(),
        },
    )
}

fn sample(generation: u32) -> Vec<ChartSeries> {
    use rust_desktop_ui_data::{
        CellValue, DataRow, DataTable, FieldSchema, FieldType, TableSchema,
    };
    let mut y = FieldSchema::new("Y", FieldType::Real);
    y.nullable = true;
    let schema = TableSchema::new(vec![FieldSchema::new("X", FieldType::Real), y]).unwrap();
    [(1, "Доход"), (2, "Расход")]
        .into_iter()
        .map(|(id, label)| {
            let rows = (0..7)
                .map(|i| {
                    DataRow::new(
                        i,
                        vec![
                            CellValue::Real(i as f64),
                            if i == 3 {
                                CellValue::Null
                            } else {
                                CellValue::Real(if id == 1 {
                                    (i as f64 - 2.0) * 3.0 + generation as f64
                                } else {
                                    (6 - i) as f64 + generation as f64 * 0.5
                                })
                            },
                        ],
                    )
                })
                .collect();
            ChartSeries::from_table(
                &DataTable::new(schema.clone(), rows).unwrap(),
                id,
                label,
                "X",
                "Y",
            )
            .unwrap()
        })
        .collect()
}
fn log_sample(generation: u32) -> Vec<ChartSeries> {
    let mut data = sample(generation);
    for series in &mut data {
        for point in &mut series.points {
            point.x = 10.0f64.powf(point.id as f64 / 2.0);
            point.y = point.y.map(|_| {
                10.0f64.powf((point.id as f64 + generation as f64 * 0.1) / 2.0)
                    * if series.id == 1 { 1.0 } else { 0.5 }
            });
        }
    }
    data
}
fn time_sample(generation: u32, calendar: bool) -> Vec<ChartSeries> {
    use rust_desktop_ui_data::{DateValue, ScheduleInstant, TimeValue};
    let noon = TimeValue::new(12, 0, 0, 0).unwrap();
    let start = ScheduleInstant::from_utc(DateValue::new(2024, 2, 28).unwrap(), noon)
        .unwrap()
        .0;
    let mut data = sample(generation);
    for series in &mut data {
        for p in &mut series.points {
            let seconds = if calendar {
                ScheduleInstant::from_utc(DateValue::new(2024, 1 + p.id as u8, 1).unwrap(), noon)
                    .unwrap()
                    .0
            } else {
                start + p.id * 43200
            };
            p.x = (seconds * 1000) as f64;
        }
    }
    data
}
fn settings(view: ChartView) -> ChartSettings {
    ChartSettings {
        view,
        x_title: "Период".into(),
        y_title: "Сумма".into(),
        ..Default::default()
    }
}
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub struct ChartsDemo {
    form: Form,
    chart: WidgetId,
    spark: WidgetId,
    actions: Rc<RefCell<VecDeque<u8>>>,
    generation: u32,
    time_calendar: bool,
    live: Option<live::Live>,
    quotes: Option<quotes::Quotes>,
    profile: profile::Profile,
    profile_path: Option<std::path::PathBuf>,
    editor: Option<preferences::Editor>,
    cursor: ChartCursorMode,
    diagnostics: bool,
    last: String,
}
impl ChartsDemo {
    pub fn new(definition: WindowDefinition, diagnostics: bool) -> Result<Self, String> {
        let mut form = Form::new(definition, false)?;
        let host = form.find_name("ChartHost").unwrap();
        let sparkhost = form.find_name("SparkHost").unwrap();
        let style = LayoutStyle {
            width: Length::Percent(1.0),
            height: Length::Percent(1.0),
            ..Default::default()
        };
        let chart = form
            .ui
            .chart(
                host,
                ChartModel::new(sample(0), settings(ChartView::Line)).map_err(error)?,
                LayoutStyle {
                    grid_column: rust_desktop_ui_core::GridPlacement {
                        start: Some(1),
                        span: 1,
                    },
                    grid_row: rust_desktop_ui_core::GridPlacement {
                        start: Some(1),
                        span: 1,
                    },
                    ..style.clone()
                },
            )
            .map_err(error)?;
        let spark = form
            .ui
            .chart(
                sparkhost,
                ChartModel::new(sample(0), settings(ChartView::Sparkline)).map_err(error)?,
                style,
            )
            .map_err(error)?;
        form.view.names.insert("ChartMain".into(), chart);
        form.view.names.insert("ChartSpark".into(), spark);
        form.ui
            .set_automation_name(chart, "Основная диаграмма")
            .map_err(error)?;
        form.ui
            .set_automation_name(spark, "Компактный график")
            .map_err(error)?;
        let actions = Rc::new(RefCell::new(VecDeque::new()));
        let style = ButtonStyle {
            padding: Some(Edges::all(7.)),
            ..Default::default()
        };
        for (index, (name, label)) in [
            ("ChartLine", "Линии"),
            ("ChartScatter", "Точки"),
            ("ChartBar", "Столбцы"),
            ("ChartSparkline", "Sparkline"),
            ("ChartUpdate", "Обновить"),
            ("ChartRange", "Диапазон"),
            ("ChartReset", "Сбросить"),
            ("ChartPie", "Доли"),
            ("ChartHeatmap", "Тепловая карта"),
            ("ChartTreemap", "Дерево площадей"),
            ("ChartSunburst", "Кольца дерева"),
            ("ChartSankey", "Потоки"),
            ("ChartStackedBar", "Накопление"),
            ("ChartArea", "Области"),
            ("ChartStackedArea", "Слои областей"),
            ("ChartLog", "Логарифм"),
            ("ChartTime", "Время UTC"),
            ("ChartCalendar", "Календарь UTC"),
            ("ChartLinear", "Линейная"),
            ("ChartSignal", "Сигнал · 1 млн"),
            ("ChartLive", "Поток"),
            ("ChartPause", "Пауза"),
            ("ChartLatest", "К последним"),
            ("ChartCloud", "Облако · 1 млн"),
            ("ChartCandles", "Свечи"),
            ("ChartOhlc", "OHLC"),
            ("ChartCrosshair", "Перекрестие"),
            ("ChartRollover", "По точкам"),
            ("ChartIndicators", "Индикаторы"),
            ("ChartSettings", "Настроить"),
        ]
        .into_iter()
        .enumerate()
        {
            form.ui.commands_mut().register(name, label);
            let q = actions.clone();
            form.ui.commands_mut().on_execute(&name.into(), move || {
                let mut q = q.borrow_mut();
                if q.len() < 16 {
                    q.push_back(index as u8)
                }
            });
            let group = match index {
                4..=6 => "ChartActions",
                7..=11 => "ChartFamilies",
                26..=27 => "ChartCursorModes",
                15..=23 => "ChartScales",
                _ => "ChartViews",
            };
            let host = form.find_name(group).unwrap();
            let command = group == "ChartActions";
            let width = if command {
                116.
            } else {
                form.ui
                    .measure_button_content(
                        if index == 21 {
                            "Продолжить"
                        } else {
                            label
                        },
                        &style,
                        None,
                        ButtonContentLayout::Leading,
                        2048.,
                    )
                    .map_err(error)?
                    .width
                    .ceil()
                    + 8.
            };
            let id = form
                .ui
                .button(
                    host,
                    label,
                    Some(name.into()),
                    LayoutStyle {
                        width: Length::Px(width),
                        height: Length::Px(if command { 36. } else { 32. }),
                        ..Default::default()
                    },
                )
                .map_err(error)?;
            form.ui.set_button_style(id, style).map_err(error)?;
            form.ui
                .set_button_chrome(
                    id,
                    match index {
                        4 => ButtonChrome::Primary,
                        5 | 6 => ButtonChrome::Standard,
                        _ => ButtonChrome::Tab,
                    },
                )
                .map_err(error)?;
            form.view.names.insert(name.into(), id);
        }
        preferences::register(&mut form.ui, &actions);
        let mut demo = Self {
            form,
            chart,
            spark,
            actions,
            generation: 0,
            time_calendar: false,
            live: None,
            quotes: None,
            profile: Default::default(),
            profile_path: profile::path(),
            editor: None,
            cursor: ChartCursorMode::Rollover,
            diagnostics,
            last: String::new(),
        };
        demo.update_modes();
        Ok(demo)
    }
    fn update_modes(&mut self) {
        let model = self.form.ui.chart_model(self.chart).unwrap();
        let settings = model.settings();
        let cartesian = model.family().is_none();
        let scale = settings.x_scale;
        let dense = model.data_series().is_some();
        let cloud = model.is_indexed_scatter();
        let financial = model.candle_series().is_some();
        let studies = model.indicators().is_some();
        let view = settings.view;
        let live = self.live.is_some();
        let range = if live {
            !model.is_following_latest()
        } else {
            cartesian && (settings.x_range.is_some() || settings.y_range.is_some())
        };
        for id in [self.chart, self.spark] {
            self.form
                .ui
                .set_chart_cursor(
                    id,
                    ChartCursorSettings {
                        mode: if cartesian {
                            self.cursor
                        } else {
                            ChartCursorMode::Off
                        },
                        group: Some(1),
                        tooltip: id == self.chart,
                    },
                )
                .expect("mounted chart");
        }
        let registry = self.form.ui.commands_mut();
        for (name, mode) in [
            ("ChartCrosshair", ChartCursorMode::Crosshair),
            ("ChartRollover", ChartCursorMode::Rollover),
        ] {
            registry.set_enabled(&name.into(), cartesian);
            registry.set_checked(&name.into(), Some(cartesian && self.cursor == mode));
        }
        registry.set_enabled(&"ChartPause".into(), live || financial);
        registry.set_enabled(&"ChartLatest".into(), live || financial);
        for (name, mode) in [
            ("ChartLine", ChartView::Line),
            ("ChartScatter", ChartView::Scatter),
            ("ChartBar", ChartView::Bar),
            ("ChartSparkline", ChartView::Sparkline),
            ("ChartStackedBar", ChartView::StackedBar),
            ("ChartArea", ChartView::Area),
            ("ChartStackedArea", ChartView::StackedArea),
            ("ChartPie", ChartView::Pie),
            ("ChartHeatmap", ChartView::Heatmap),
            ("ChartTreemap", ChartView::Treemap),
            ("ChartSunburst", ChartView::Sunburst),
            ("ChartSankey", ChartView::Sankey),
            ("ChartCandles", ChartView::Candlestick),
            ("ChartOhlc", ChartView::Ohlc),
        ] {
            registry.set_checked(&name.into(), Some(mode == view));
        }
        for (name, on) in [
            (
                "ChartLinear",
                cartesian && !dense && !cloud && scale == ChartScale::Linear,
            ),
            ("ChartSignal", dense && !live),
            ("ChartCloud", cloud),
            ("ChartIndicators", studies),
            ("ChartSettings", self.editor.is_some()),
            ("ChartLive", live),
            (
                "ChartPause",
                self.live.as_ref().is_some_and(|s| s.deadline.is_none())
                    || self.quotes.as_ref().is_some_and(|s| s.paused()),
            ),
            ("ChartLog", scale == ChartScale::Log10),
            (
                "ChartTime",
                !financial && scale == ChartScale::UtcMilliseconds && !self.time_calendar,
            ),
            (
                "ChartCalendar",
                !financial && scale == ChartScale::UtcMilliseconds && self.time_calendar,
            ),
            ("ChartRange", range),
        ] {
            registry.set_checked(&name.into(), Some(on));
        }
    }
    fn show_prices(&mut self, action: u8) -> Result<(), String> {
        let mut model = self.form.ui.chart_model(self.chart).unwrap().clone();
        let detail = quotes::detail(self.quotes.as_ref().map_or(END, |q| q.last().time));
        let mut s = if model.candle_series().is_some() {
            model.settings().clone()
        } else {
            ChartSettings {
                view: ChartView::Candlestick,
                x_scale: ChartScale::UtcMilliseconds,
                x_range: Some(detail),
                x_title: "Время".into(),
                y_title: "Цена".into(),
                ..Default::default()
            }
        };
        match action {
            24 => s.view = ChartView::Candlestick,
            25 => s.view = ChartView::Ohlc,
            28 | 29 => {}
            5 => s.x_range = s.x_range.is_none().then_some(detail),
            4 => self.generation = (self.generation + 1) % 5,
            _ => unreachable!(),
        }
        let data = if let Some(source) = model.candle_series()
            && action != 4
        {
            source.clone()
        } else {
            let (source, overview) = prices(self.generation)?;
            self.form
                .ui
                .set_chart_model(self.spark, overview)
                .map_err(error)?;
            for (name, label) in [
                ("SparkTitle", "Цена закрытия"),
                ("SparkSubtitle", "Весь период"),
            ] {
                self.form
                    .ui
                    .set_label(self.form.find_name(name).unwrap(), label)
                    .map_err(error)?;
            }
            if s.x_range == Some(detail) {
                s.x_range = Some(quotes::detail(END));
            }
            let quotes = quotes::Quotes::new(source);
            let data = quotes.stream.snapshot();
            self.quotes = Some(quotes);
            self.form
                .ui
                .set_label(self.form.find_name("ChartPause").unwrap(), "Запустить")
                .map_err(error)?;
            data
        };
        model.replace_candles(data, s).map_err(error)?;
        model.set_panel_layout(self.profile.layout).map_err(error)?;
        model
            .set_indicator_colors(self.profile.inks())
            .map_err(error)?;
        if action == 28 {
            let enabled = model.indicators().is_none();
            if enabled && self.profile.studies().is_none() {
                self.profile.enabled.fill(true);
            }
            model
                .set_indicators(if enabled {
                    self.profile.studies()
                } else {
                    None
                })
                .map_err(error)?;
        }
        self.form
            .ui
            .set_chart_model(self.chart, model)
            .map_err(error)?;
        self.form
            .ui
            .commands_mut()
            .set_enabled(&"ChartRange".into(), true);
        self.update_modes();
        self.update_hint(self.chart)
    }
    fn show_cloud(&mut self, action: u8) -> Result<(), String> {
        let mut model = self.form.ui.chart_model(self.chart).unwrap().clone();
        if action == 5 {
            let overview = model.settings().x_range.is_none() && model.settings().y_range.is_none();
            model
                .set_view_ranges(
                    overview.then_some(ChartRange {
                        minimum: -0.36,
                        maximum: 0.36,
                    }),
                    overview.then_some(ChartRange {
                        minimum: -0.18,
                        maximum: 0.18,
                    }),
                )
                .map_err(error)?;
        } else {
            let mut s = if action == 4 {
                model.settings().clone()
            } else {
                ChartSettings {
                    view: ChartView::Scatter,
                    ..Default::default()
                }
            };
            s.x_title = "X".into();
            s.y_title = "Y".into();
            if action == 4 {
                self.generation = (self.generation + 1) % 5;
            }
            let (points, histogram) = cloud(self.generation);
            model.replace_scatter(points, s).map_err(error)?;
            let overview =
                ChartModel::new(vec![histogram], settings(ChartView::Sparkline)).map_err(error)?;
            self.form
                .ui
                .set_chart_model(self.spark, overview)
                .map_err(error)?;
            self.form
                .ui
                .set_label(
                    self.form.find_name("SparkTitle").unwrap(),
                    "Распределение X",
                )
                .map_err(error)?;
            self.form
                .ui
                .set_label(
                    self.form.find_name("SparkSubtitle").unwrap(),
                    "160 интервалов",
                )
                .map_err(error)?;
            self.form
                .ui
                .commands_mut()
                .set_enabled(&"ChartRange".into(), true);
        }
        self.form
            .ui
            .set_chart_model(self.chart, model)
            .map_err(error)?;
        self.update_modes();
        self.update_hint(self.chart)
    }

    fn refresh(&mut self) -> Result<(), String> {
        let actions = self.actions.borrow_mut().drain(..).collect::<Vec<_>>();
        for action in actions {
            if let Some(m) = self.form.ui.chart_model(self.chart)
                && m.candle_series().is_some()
                && self.form.ui.runtime.captured() != Some(self.chart)
            {
                self.profile.layout = m.panel_layout();
            }
            if action >= 30 {
                self.edit_settings(action)?;
                continue;
            }
            if action == 29 && self.editor.is_some() {
                self.close_settings()?;
                continue;
            }
            if self.editor.is_some() && !matches!(action, 4 | 5 | 21 | 22 | 24..=27) {
                self.close_settings()?;
            }
            if matches!(action, 26 | 27) {
                let mode = if action == 26 {
                    ChartCursorMode::Crosshair
                } else {
                    ChartCursorMode::Rollover
                };
                self.cursor = if self.cursor == mode {
                    ChartCursorMode::Off
                } else {
                    mode
                };
                self.update_modes();
                continue;
            }
            if self.quotes.is_some() && matches!(action, 21 | 22) {
                self.quote_command(action)?;
                continue;
            }
            if !matches!(action, 4 | 5 | 24 | 25 | 28 | 29) && self.quotes.take().is_some() {
                self.form
                    .ui
                    .set_label(self.form.find_name("ChartPause").unwrap(), "Пауза")
                    .map_err(error)?;
            }
            if self.live_command(action)? {
                continue;
            }
            if self.live.take().is_some() {
                self.form
                    .ui
                    .set_label(self.form.find_name("ChartPause").unwrap(), "Пауза")
                    .map_err(error)?;
                self.form
                    .ui
                    .set_label(self.form.find_name("SparkSubtitle").unwrap(), "Весь период")
                    .map_err(error)?;
                self.form
                    .ui
                    .set_chart_model(
                        self.chart,
                        ChartModel::new(sample(self.generation), settings(ChartView::Line))
                            .map_err(error)?,
                    )
                    .map_err(error)?;
            }
            let mut m = self.form.ui.chart_model(self.chart).unwrap().clone();
            if action == 23 || (m.is_indexed_scatter() && matches!(action, 4 | 5)) {
                self.show_cloud(action)?;
                continue;
            }
            if matches!(action, 24 | 25 | 28 | 29)
                || (m.candle_series().is_some() && matches!(action, 4 | 5))
            {
                self.show_prices(action)?;
                if action == 29 {
                    self.open_settings()?;
                }
                continue;
            }
            let mut s = m.settings().clone();
            if m.is_indexed_scatter() || m.candle_series().is_some() {
                s = settings(ChartView::Line);
                self.form
                    .ui
                    .set_label(self.form.find_name("SparkSubtitle").unwrap(), "Весь период")
                    .map_err(error)?;
            }
            let dense = m.data_series().is_some();
            let show_signal = action == 19 || (dense && matches!(action, 0 | 3..=5));
            if dense && !show_signal {
                s = settings(ChartView::Line);
            }
            match action {
                19 => {
                    s = settings(ChartView::Line);
                    s.x_title = "Отсчёт".into();
                    s.y_title = "Амплитуда".into();
                }
                5 if dense => {
                    s.x_range = if s.x_range.is_some() {
                        None
                    } else {
                        Some(ChartRange {
                            minimum: 499_968.,
                            maximum: 500_032.,
                        })
                    };
                    s.y_range = None;
                }
                0 => s.view = ChartView::Line,
                1 => s.view = ChartView::Scatter,
                2 => s.view = ChartView::Bar,
                3 => s.view = ChartView::Sparkline,
                4 => self.generation = (self.generation + 1) % 5,
                5 if m.family().is_none() => {
                    if s.x_range.is_some() {
                        s.x_range = None;
                        s.y_range = None
                    } else {
                        s.x_range = Some(ChartRange {
                            minimum: if s.x_scale == ChartScale::UtcMilliseconds {
                                m.series()[0].points[1].x
                            } else if s.x_scale == ChartScale::Log10 {
                                10.0
                            } else {
                                0.5
                            },
                            maximum: if s.x_scale == ChartScale::UtcMilliseconds {
                                m.series()[0].points[5].x
                            } else if s.x_scale == ChartScale::Log10 {
                                1000.0
                            } else {
                                5.5
                            },
                        });
                        s.y_range = Some(ChartRange {
                            minimum: if s.y_scale == ChartScale::Log10 {
                                1.0
                            } else {
                                -2.0
                            },
                            maximum: if s.y_scale == ChartScale::Log10 {
                                1000.0
                            } else {
                                12.0
                            },
                        });
                    }
                }
                6 => {
                    self.generation = 0;
                    s = settings(ChartView::Line);
                }
                7 => s.view = ChartView::Pie,
                8 => s.view = ChartView::Heatmap,
                9 => s.view = ChartView::Treemap,
                10 => s.view = ChartView::Sunburst,
                11 => s.view = ChartView::Sankey,
                12 => s.view = ChartView::StackedBar,
                13 => s.view = ChartView::Area,
                14 => s.view = ChartView::StackedArea,
                15 => {
                    s = settings(ChartView::Line);
                    s.x_scale = ChartScale::Log10;
                    s.y_scale = ChartScale::Log10;
                }
                18 => {
                    s = settings(if m.family().is_some() {
                        ChartView::Line
                    } else {
                        s.view
                    });
                }
                16 | 17 => {
                    self.time_calendar = action == 17;
                    s = settings(ChartView::Line);
                    s.x_scale = ChartScale::UtcMilliseconds;
                }
                _ => {}
            }
            if show_signal {
                if action == 4 || !dense {
                    m.replace_data_series(signal(self.generation)?, s)
                        .map_err(error)?;
                } else if action == 5 {
                    m.set_view_ranges(s.x_range, s.y_range).map_err(error)?;
                } else {
                    m.replace_data_series(m.data_series().unwrap().clone(), s)
                        .map_err(error)?;
                }
            } else if matches!(
                s.view,
                ChartView::Pie
                    | ChartView::Heatmap
                    | ChartView::Treemap
                    | ChartView::Sunburst
                    | ChartView::Sankey
            ) {
                let view = s.view;
                m.replace_family(
                    family::sample(view, self.generation),
                    ChartSettings {
                        view,
                        ..Default::default()
                    },
                )
                .map_err(error)?;
            } else {
                if (m.family().is_some() && !matches!(action, 15..=17))
                    || matches!(
                        s.view,
                        ChartView::Bar
                            | ChartView::Area
                            | ChartView::StackedBar
                            | ChartView::StackedArea
                    ) && (s.x_scale != ChartScale::Linear || s.y_scale != ChartScale::Linear)
                {
                    s = settings(s.view);
                }
                let data = if s.x_scale == ChartScale::UtcMilliseconds {
                    time_sample(self.generation, self.time_calendar)
                } else if s.x_scale == ChartScale::Log10 || s.y_scale == ChartScale::Log10 {
                    log_sample(self.generation)
                } else {
                    sample(self.generation)
                };
                m.replace(data, s).map_err(error)?;
            }
            let cartesian = m.family().is_none();
            let signal = m.data_series().cloned();
            let title = if signal.is_some() {
                "Сигнал"
            } else {
                "Доход и расход"
            };
            self.form
                .ui
                .set_label(self.form.find_name("SparkTitle").unwrap(), title.to_owned())
                .map_err(error)?;
            self.form.ui.set_chart_model(self.chart, m).map_err(error)?;
            self.update_modes();
            self.update_hint(self.chart)?;
            self.form
                .ui
                .commands_mut()
                .set_enabled(&"ChartRange".into(), cartesian);
            let mut spark = self.form.ui.chart_model(self.spark).unwrap().clone();
            if let Some(data) = signal {
                spark
                    .replace_data_series(data, settings(ChartView::Sparkline))
                    .map_err(error)?;
            } else {
                let main = self.form.ui.chart_model(self.chart).unwrap();
                let mut config = settings(ChartView::Sparkline);
                let data = if cartesian {
                    config.x_scale = main.settings().x_scale;
                    config.y_scale = main.settings().y_scale;
                    main.series().to_vec()
                } else {
                    sample(self.generation)
                };
                spark.replace(data, config).map_err(error)?;
            }
            self.form
                .ui
                .set_chart_model(self.spark, spark)
                .map_err(error)?;
        }
        if let Some(event) = self.form.ui.take_chart_selection_changes().last() {
            self.update_hint(event.control)?;
        }
        let model = self.form.ui.chart_model(self.chart).unwrap();
        let settings = model.settings();
        let range = if self.live.is_some() {
            !model.is_following_latest()
        } else {
            settings.x_range.is_some() || settings.y_range.is_some()
        };
        let id = "ChartRange".into();
        let changed = self.form.ui.commands().checked(&id) != Some(range);
        if changed {
            self.form.ui.commands_mut().set_checked(&id, Some(range));
        }
        if self.history_expired() || (changed && self.live.is_some()) {
            self.update_hint(self.chart)?;
        }
        Ok(())
    }
    fn update_hint(&mut self, source: WidgetId) -> Result<(), String> {
        let ui = &self.form.ui;
        let model = ui.chart_model(source).unwrap();
        // Full charts already show the selected value. A sparkline has no caption.
        if self.live.is_some() {
            return self
                .form
                .ui
                .set_label(
                    self.form.find_name("ChartResult").unwrap(),
                    self.stream_hint(),
                )
                .map_err(error);
        }
        let hint = if model.settings().view == ChartView::Sparkline && model.selected().is_some() {
            ui.chart_semantic_value(source).unwrap()
        } else if model.family().is_some() {
            "Выберите элемент диаграммы мышью или стрелками. Escape отменяет жест."
        } else if model.candle_series().is_some() {
 match self.quotes.as_ref(){
 Some(q) if q.deadline.is_some()=>"Идёт демонстрация котировок. Новая свеча каждые 4 секунды. «К последним» возвращает последние 72 минуты.",
 Some(q) if q.paused()=>"Поток остановлен. «Продолжить» возобновляет обновление свечей.",
 _=>"«Запустить» включает демонстрацию котировок. «Диапазон» переключает 72 минуты и всю историю."}
 } else if ui.chart_model(self.chart).unwrap().is_indexed_scatter() {
            "Цвет показывает число точек в ячейке. «Диапазон» приближает центр. Ctrl + колесо меняет масштаб, Ctrl + 0 возвращает обзор."
        } else if model.data_series().is_some() {
            "«Диапазон» покажет два соседних пика. Ctrl + колесо меняет масштаб, Ctrl + 0 возвращает весь сигнал."
        } else if model.settings().x_scale == ChartScale::Linear {
            "За период 3 нет данных. Ctrl + колесо меняет масштаб, Ctrl + 0 возвращает исходный вид."
        } else {
            "Ctrl + колесо меняет масштаб, Ctrl + стрелки сдвигают область, Ctrl + 0 возвращает исходный вид."
        }.to_owned();
        self.form
            .ui
            .set_label(self.form.find_name("ChartResult").unwrap(), hint)
            .map_err(error)
    }
    fn diagnostic(&mut self) {
        if !self.diagnostics {
            return;
        }
        let m = self.form.ui.chart_model(self.chart).unwrap();
        let state = format!(
            "chart-state view={:?} selected={:?} generation={} range={} status={:?} x={:?} y={:?}",
            m.settings().view,
            m.selected(),
            self.generation,
            if m.settings().x_range.is_some() {
                "manual"
            } else {
                "auto"
            },
            self.form.ui.chart_display_status(self.chart),
            m.x_range(),
            m.y_range()
        );
        let snapshot = crate::batch_diagnostics::snapshot(&self.form.ui, &self.form.view);
        let combined = format!("{state}{snapshot}");
        if combined != self.last {
            println!("{state}");
            self.last = combined;
            if let Ok(Some(g)) = self.form.ui.chart_geometry(self.chart) {
                for p in g.points {
                    println!(
                        "chart-point series={} key={} x={} y={}",
                        p.key.series, p.key.point, p.position.x, p.position.y
                    );
                }
            }
            println!("batch-state {snapshot}");
        }
    }
}
impl DesktopApp for ChartsDemo {
    fn title(&self) -> String {
        self.form.title()
    }
    fn scene(&self) -> &rust_desktop_ui_core::Scene {
        self.form.scene()
    }
    fn update(&mut self, size: Size, scale: f32) -> Result<(), String> {
        self.refresh()?;
        for id in [self.chart, self.spark] {
            self.form
                .ui
                .set_chart_pixel_scale(id, scale)
                .map_err(error)?;
        }
        self.form.update(size, scale)?;
        self.diagnostic();
        Ok(())
    }
    fn event(&mut self, event: PlatformEvent) -> Result<EventResponse, String> {
        if matches!(event, PlatformEvent::Tick) {
            let now = std::time::Instant::now();
            self.live_tick(now)?;
            self.quote_tick(now)?;
        }
        let mut response = self.form.event(event)?;
        self.refresh()?;
        response.redraw = true;
        Ok(response)
    }
    fn set_waker(&mut self, w: Option<rust_desktop_ui_platform_winit::AppWaker>) {
        self.form.set_waker(w)
    }
    fn pointer_capture_lost(&mut self) -> Result<EventResponse, String> {
        self.form.pointer_capture_lost()
    }
    fn wake_after(&self) -> Option<std::time::Duration> {
        let delay = self.form.wake_after();
        if let Some(deadline) = self
            .live
            .as_ref()
            .and_then(|s| s.deadline)
            .or_else(|| self.quotes.as_ref().and_then(|q| q.deadline))
        {
            let due = deadline.saturating_duration_since(std::time::Instant::now());
            Some(delay.map_or(due, |d| d.min(due)))
        } else {
            delay
        }
    }
    fn ime_cursor(&self) -> Option<rust_desktop_ui_core::Rect> {
        self.form.ime_cursor()
    }
    fn ime_target(&self) -> Option<WidgetId> {
        self.form.ime_target()
    }
    fn ime_composition_active(&self) -> Option<bool> {
        self.form.ime_composition_active()
    }
    fn accessibility(&mut self, scale: f32) -> accesskit::TreeUpdate {
        self.form.accessibility(scale)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rust_desktop_ui_core::{InputEvent, PointerButton};
    #[test]
    #[ignore = "requires a hardware GPU adapter"]
    fn render_analytics_visual_states() {
        use rust_desktop_ui_images::encode_bitmap_png;
        use rust_desktop_ui_render_wgpu::OffscreenRenderer;
        use rust_desktop_ui_xaml::Theme;
        let mut gpu = pollster::block_on(OffscreenRenderer::new()).unwrap();
        eprintln!("GPU {:?}", gpu.adapter_info());
        let output = std::env::var_os("UI_VISUAL_FRAME_DIR")
            .map(|dir| std::path::PathBuf::from(dir).join("analytics"));
        if let Some(dir) = &output {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (theme, variant) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            for state in [
                "form",
                "selected",
                "signal",
                "peaks",
                "stream",
                "history",
                "cloud",
                "cloud-detail",
                "candles",
                "ohlc",
                "crosshair",
                "rollover",
                "quote",
                "indicators",
                "indicator-readout",
                "indicator-scope",
                "settings",
                "settings-narrow",
                "custom-lines",
                "panel-drag",
                "candles-history",
                "bars",
                "pie",
                "heatmap",
                "layers",
                "gauges",
                "warning",
                "danger",
                "dashboard",
                "filtered",
                "designer",
            ] {
                let size = match state {
                    "bars" | "settings-narrow" => Size::new(760., 900.),
                    "gauges" | "danger" => Size::new(1000., 820.),
                    "warning" => Size::new(760., 820.),
                    "dashboard" | "filtered" => Size::new(1280., 900.),
                    "designer" => Size::new(885., 596.),
                    _ => Size::new(1100., 900.),
                };
                let mut app: Box<dyn DesktopApp> = match state {
                    "dashboard" | "filtered" | "designer" => {
                        Box::new(crate::composition_app::CompositionDemo::dashboard_frame(
                            theme, state, size,
                        ))
                    }
                    "gauges" | "warning" | "danger" => {
                        let mut window = crate::generated_gauge::window_definition();
                        window.theme = theme;
                        let mut app = Form::new_with_model(window, false, None).unwrap();
                        app.ui.set_visual_transitions(false);
                        let mut model = crate::gauge_model::State::install(&mut app.ui, &app.view)
                            .unwrap()
                            .unwrap();
                        let name = match state {
                            "danger" => "GaugeHigh",
                            "warning" => "GaugeWarning",
                            _ => "GaugeLow",
                        };
                        assert!(model.command(&mut app.ui, name).unwrap());
                        Box::new(app)
                    }
                    _ => {
                        let mut window = crate::generated_charts::window_definition();
                        window.theme = theme;
                        let mut app = ChartsDemo::new(window, false).unwrap();
                        app.form.ui.set_visual_transitions(false);
                        if let Some(command) = match state {
                            "bars" => Some("ChartBar"),
                            "signal" | "peaks" => Some("ChartSignal"),
                            "stream" | "history" => Some("ChartLive"),
                            "cloud" | "cloud-detail" => Some("ChartCloud"),
                            "candles" | "candles-history" | "quote" => Some("ChartCandles"),
                            "crosshair" => Some("ChartCrosshair"),
                            "ohlc" => Some("ChartOhlc"),
                            "settings" | "settings-narrow" | "custom-lines" | "panel-drag"
                            | "indicators" | "indicator-readout" | "indicator-scope" => {
                                Some("ChartIndicators")
                            }
                            "pie" => Some("ChartPie"),
                            "heatmap" => Some("ChartHeatmap"),
                            "layers" => Some("ChartStackedArea"),
                            _ => None,
                        } {
                            assert!(app.form.ui.commands_mut().execute(&command.into()));
                        }
                        if state == "history" {
                            app.update(size, 1.).unwrap();
                            assert!(app.form.ui.commands_mut().execute(&"ChartRange".into()));
                            assert!(app.form.ui.commands_mut().execute(&"ChartPause".into()));
                        }
                        if matches!(state, "peaks" | "cloud-detail" | "candles-history") {
                            assert!(app.form.ui.commands_mut().execute(&"ChartRange".into()));
                        }
                        app.update(size, 1.).unwrap();
                        if matches!(state, "settings" | "settings-narrow") {
                            assert!(app.form.ui.commands_mut().execute(&"ChartSettings".into()));
                            app.update(size, 1.).unwrap();
                            assert!(app.editor.is_some());
                        }
                        if state == "custom-lines" {
                            let mut p = profile::Profile::default();
                            p.enabled[4] = false;
                            p.periods[0] = 9;
                            p.colors[0] = Some(rust_desktop_ui_core::Srgba8::rgb(215, 60, 130));
                            let mut m = app.form.ui.chart_model(app.chart).unwrap().clone();
                            p.install(&mut m).unwrap();
                            app.form.ui.set_chart_model(app.chart, m).unwrap();
                        }
                        if state == "panel-drag" {
                            let geo = app
                                .form
                                .ui
                                .chart_shared_geometry(app.chart)
                                .unwrap()
                                .unwrap();
                            let b = geo.candle_plot().unwrap().dividers[0].bounds;
                            let position = rust_desktop_ui_core::Point::new(
                                b.x + b.width * 0.5,
                                b.y + b.height * 0.5,
                            );
                            app.event(PlatformEvent::Input(InputEvent::PointerDown {
                                position,
                                button: PointerButton::Primary,
                                modifiers: Default::default(),
                            }))
                            .unwrap();
                            app.event(PlatformEvent::Input(InputEvent::PointerMoved {
                                position: rust_desktop_ui_core::Point::new(
                                    position.x,
                                    position.y - 39.,
                                ),
                            }))
                            .unwrap();
                            app.update(size, 1.).unwrap();
                            assert!(
                                app.form
                                    .ui
                                    .chart_model(app.chart)
                                    .unwrap()
                                    .panel_layout()
                                    .shares()[1]
                                    > 0.15
                            );
                        }
                        if state == "quote" {
                            assert!(app.form.ui.commands_mut().execute(&"ChartPause".into()));
                            app.update(size, 1.).unwrap();
                            let due = app.quotes.as_ref().unwrap().deadline.unwrap();
                            app.quote_tick(due).unwrap();
                            app.update(size, 1.).unwrap();
                        }
                        if matches!(state, "quote" | "rollover" | "crosshair") {
                            let plot = app
                                .form
                                .ui
                                .chart_shared_geometry(app.chart)
                                .unwrap()
                                .unwrap()
                                .plot;
                            let fx = if state == "quote" { 0.994 } else { 0.337 };
                            let position = rust_desktop_ui_core::Point::new(
                                plot.x + fx * plot.width,
                                plot.y + 0.38 * plot.height,
                            );
                            app.event(PlatformEvent::Input(InputEvent::PointerMoved { position }))
                                .unwrap();
                            let cursor = app.form.ui.chart_cursor(app.chart).unwrap().unwrap();
                            let linked = app.form.ui.chart_cursor(app.spark).unwrap().unwrap();
                            assert_eq!(cursor.x, linked.x);
                            assert_eq!(cursor.candle.is_some(), state == "quote");
                            assert!(
                                app.form
                                    .ui
                                    .chart_model(app.chart)
                                    .unwrap()
                                    .selected()
                                    .is_none()
                            );
                        }
                        if state.starts_with("indicator") {
                            if state == "indicator-scope" {
                                assert!(
                                    app.form.ui.commands_mut().execute(&"ChartCrosshair".into())
                                );
                                assert!(app.form.ui.commands_mut().execute(&"ChartOhlc".into()));
                                app.update(size, 1.).unwrap();
                            }
                            let geo = app
                                .form
                                .ui
                                .chart_shared_geometry(app.chart)
                                .unwrap()
                                .unwrap();
                            let panel = geo.candle_plot().unwrap();
                            assert!(panel.rsi.is_some() && panel.macd.is_some());
                            if state != "indicators" {
                                let axis = panel.macd.unwrap().bounds;
                                let position = rust_desktop_ui_core::Point::new(
                                    panel.glyphs[49].center,
                                    axis.y + axis.height * 0.37,
                                );
                                app.event(PlatformEvent::Input(InputEvent::PointerMoved {
                                    position,
                                }))
                                .unwrap();
                                let c = app.form.ui.chart_cursor(app.chart).unwrap().unwrap();
                                if state == "indicator-scope" {
                                    assert_eq!(c.oscillator.unwrap().0, "MACD");
                                } else {
                                    assert!(c.indicators.unwrap().histogram.is_some());
                                }
                                assert_eq!(
                                    app.form.ui.chart_cursor(app.spark).unwrap().unwrap().x,
                                    c.x
                                );
                            }
                        }
                        if state == "ohlc" {
                            let geo = app
                                .form
                                .ui
                                .chart_shared_geometry(app.chart)
                                .unwrap()
                                .unwrap();
                            let g = &geo.candle_plot().unwrap().glyphs[35];
                            let rect = g.close_tick.unwrap();
                            let position = rust_desktop_ui_core::Point::new(
                                rect.x + rect.width * 0.5,
                                rect.y + rect.height * 0.5,
                            );
                            for input in [
                                InputEvent::PointerDown {
                                    position,
                                    button: PointerButton::Primary,
                                    modifiers: Default::default(),
                                },
                                InputEvent::PointerUp {
                                    position,
                                    button: PointerButton::Primary,
                                    modifiers: Default::default(),
                                },
                            ] {
                                app.event(PlatformEvent::Input(input)).unwrap();
                            }
                            assert_eq!(
                                app.form
                                    .ui
                                    .chart_model(app.chart)
                                    .unwrap()
                                    .selected()
                                    .unwrap()
                                    .point,
                                g.bucket.first_time
                            );
                        }
                        if matches!(state, "selected" | "cloud-detail") {
                            let p = app
                                .form
                                .ui
                                .chart_geometry(app.chart)
                                .unwrap()
                                .unwrap()
                                .points[4];
                            for event in [
                                InputEvent::PointerDown {
                                    position: p.position,
                                    button: PointerButton::Primary,
                                    modifiers: Default::default(),
                                },
                                InputEvent::PointerUp {
                                    position: p.position,
                                    button: PointerButton::Primary,
                                    modifiers: Default::default(),
                                },
                            ] {
                                app.event(PlatformEvent::Input(event)).unwrap();
                            }
                            assert_eq!(
                                app.form.ui.chart_model(app.chart).unwrap().selected(),
                                Some(p.key)
                            );
                        }
                        Box::new(app)
                    }
                };
                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                    app.update(size, scale).unwrap();
                    let bitmap = gpu
                        .render(
                            app.scene(),
                            [
                                (size.width * scale).round() as u32,
                                (size.height * scale).round() as u32,
                            ],
                            scale,
                        )
                        .unwrap();
                    if let Some(dir) = &output {
                        std::fs::write(
                            dir.join(format!("{state}-{variant}-{}.png", (scale * 100.) as u32)),
                            encode_bitmap_png(&bitmap).unwrap(),
                        )
                        .unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn price_modes_keep_source_selection_and_restore_other_demos() {
        let mut app = ChartsDemo::new(crate::generated_charts::window_definition(), false).unwrap();
        let size = Size::new(1100., 900.);
        let mut selected = None;
        let mut source = None;
        for cmd in [
            "ChartPie",
            "ChartCandles",
            "ChartOhlc",
            "ChartRange",
            "ChartUpdate",
            "ChartRange",
            "ChartLine",
            "ChartLive",
            "ChartReset",
        ] {
            assert!(app.form.ui.commands_mut().execute(&cmd.into()));
            app.update(size, 1.25).unwrap();
            let ui = &mut app.form.ui;
            let model = ui.chart_model(app.chart).unwrap();
            if let Some(data) = model.candle_series() {
                assert_eq!(model.selected(), selected);
                assert_eq!(data.bars().len(), HISTORY);
                assert_eq!(ui.commands().checked(&"ChartTime".into()), Some(false));
                assert!(ui.commands().enabled(&"ChartRange".into()));
                let geo = ui.chart_shared_geometry(app.chart).unwrap().unwrap();
                let p = geo.candle_plot().unwrap();
                assert_eq!(
                    p.visible_count(),
                    if model.settings().x_range.is_some() {
                        72
                    } else {
                        HISTORY
                    }
                );
                if cmd == "ChartCandles" {
                    source = Some(data.clone());
                    let glyph = &p.glyphs[12];
                    let r = glyph.volume.unwrap();
                    selected = geo.hit_test(
                        rust_desktop_ui_core::Point::new(glyph.center, r.y + 0.5),
                        0.,
                    );
                    assert_eq!(selected.unwrap().point, glyph.bucket.first_time);
                    ui.set_chart_selected(app.chart, selected).unwrap();
                } else if cmd == "ChartOhlc" {
                    assert!(std::ptr::eq(source.as_ref().unwrap().bars(), data.bars()));
                    assert!(p.glyphs.iter().all(|g| g.body.is_none()
                        && g.open_tick.is_some()
                        && g.close_tick.is_some()));
                } else if cmd == "ChartUpdate" {
                    let key = selected.unwrap();
                    assert_ne!(source.as_ref().unwrap().bars().last(), data.bars().last());
                    assert!(model.describe(key).unwrap().contains(" V "));
                }
            } else {
                assert!(matches!(
                    cmd,
                    "ChartPie" | "ChartLine" | "ChartLive" | "ChartReset"
                ));
                if cmd == "ChartLine" {
                    assert_eq!(model.settings().x_scale, ChartScale::Linear);
                }
            }
        }
    }

    #[test]
    fn cloud_preserves_selection_and_leaves_the_histogram_on_mode_change() {
        let mut app = ChartsDemo::new(crate::generated_charts::window_definition(), false).unwrap();
        let size = Size::new(760., 900.);
        let mut selected = None;
        for cmd in [
            "ChartCloud",
            "ChartRange",
            "ChartRange",
            "ChartUpdate",
            "ChartScatter",
            "ChartLive",
            "ChartReset",
        ] {
            assert!(app.form.ui.commands_mut().execute(&cmd.into()));
            app.update(size, 1.25).unwrap();
            let ui = &mut app.form.ui;
            let g = ui.chart_shared_geometry(app.chart).unwrap().unwrap();
            if let Some(count) = g.scatter_count() {
                if g.density.is_empty() {
                    assert!((1..=4096).contains(&count));
                    selected = Some(g.points[0].key);
                    ui.set_chart_selected(app.chart, selected).unwrap();
                } else {
                    assert_eq!(count, 1_000_000);
                }
                assert_eq!(ui.chart_model(app.chart).unwrap().selected(), selected);
                let bins = &ui.chart_model(app.spark).unwrap().series()[0].points;
                assert_eq!(bins.len(), 160);
                assert_eq!(bins.iter().map(|p| p.y.unwrap()).sum::<f64>(), 1_000_000.);
            } else {
                assert!(matches!(cmd, "ChartScatter" | "ChartLive" | "ChartReset"));
                if cmd != "ChartLive" {
                    assert_ne!(ui.chart_model(app.spark).unwrap().series()[0].id, 104);
                }
            }
        }
    }

    #[test]
    fn signal_switches_from_overview_to_two_adjacent_spikes() {
        let mut app = ChartsDemo::new(crate::generated_charts::window_definition(), false).unwrap();
        let size = Size::new(1100., 900.);
        for command in ["ChartSignal", "ChartRange", "ChartRange", "ChartBar"] {
            assert!(app.form.ui.commands_mut().execute(&command.into()));
            app.update(size, 1.5).unwrap();
            let model = app.form.ui.chart_model(app.chart).unwrap();
            if command == "ChartBar" {
                assert!(model.data_series().is_none());
                assert_eq!(model.settings().view, ChartView::Bar);
                continue;
            }
            assert_eq!(model.data_series().unwrap().len(), 1_000_000);
            for id in [app.chart, app.spark] {
                let g = app.form.ui.chart_shared_geometry(id).unwrap().unwrap();
                for i in [500_001, 500_002] {
                    assert!(g.points.iter().any(|m| m.key.point == i));
                }
                if id == app.chart && model.settings().x_range.is_some() {
                    assert_eq!(g.points.len(), 65);
                } else {
                    assert!(g.points.len() > 1000 && g.points.len() <= 8192);
                }
            }
        }
    }

    #[test]
    fn charts_compiled_form_all_modes_have_full_real_geometry_and_live_selection() {
        let mut app = ChartsDemo::new(crate::generated_charts::window_definition(), false).unwrap();
        app.update(Size::new(1100.0, 900.0), 1.0).unwrap();
        for width in [760.0, 1100.0] {
            for command in [
                "ChartLine",
                "ChartScatter",
                "ChartBar",
                "ChartSparkline",
                "ChartPie",
                "ChartHeatmap",
                "ChartTreemap",
                "ChartSunburst",
                "ChartSankey",
                "ChartLog",
            ] {
                let b = app
                    .form
                    .ui
                    .runtime
                    .bounds(app.form.find_name(command).unwrap())
                    .unwrap();
                let p = rust_desktop_ui_core::Point::new(b.x + 10.0, b.y + 10.0);
                for input in [
                    InputEvent::PointerDown {
                        position: p,
                        button: PointerButton::Primary,
                        modifiers: Default::default(),
                    },
                    InputEvent::PointerUp {
                        position: p,
                        button: PointerButton::Primary,
                        modifiers: Default::default(),
                    },
                ] {
                    app.event(PlatformEvent::Input(input)).unwrap();
                }
                app.update(Size::new(width, 900.0), 1.0).unwrap();
                for label in [
                    "Линии",
                    "Точки",
                    "Столбцы",
                    "Sparkline",
                    "Обновить",
                    "Диапазон",
                    "Сбросить",
                    "Доли",
                    "Тепловая карта",
                    "Дерево площадей",
                    "Кольца дерева",
                    "Потоки",
                    "Логарифм",
                    "Индикаторы",
                    "Настроить",
                    "Курсор",
                    "Перекрестие",
                    "По точкам",
                ] {
                    assert!(
                        app.form
                            .ui
                            .scene()
                            .texts
                            .iter()
                            .any(|run| run.text == label),
                        "Missing full caption {label}"
                    );
                }
                assert_eq!(
                    app.form.ui.chart_display_status(app.chart),
                    Some(rust_desktop_ui_controls::ChartDisplayStatus::Full)
                );
                for name in ["ChartLine", "ChartUpdate", "ChartReset"] {
                    let b = app
                        .form
                        .ui
                        .runtime
                        .bounds(app.form.find_name(name).unwrap())
                        .unwrap();
                    let c = app
                        .form
                        .ui
                        .runtime
                        .clip(app.form.find_name(name).unwrap())
                        .unwrap();
                    assert!(b.intersection(c).is_some_and(|r|r.width>=b.width-0.1&&r.height>=b.height-0.1));
                }
                let g = app.form.ui.chart_geometry(app.chart).unwrap().unwrap();
                let p = g.points[0];
                for input in [
                    InputEvent::PointerDown {
                        position: p.position,
                        button: PointerButton::Primary,
                        modifiers: Default::default(),
                    },
                    InputEvent::PointerUp {
                        position: p.position,
                        button: PointerButton::Primary,
                        modifiers: Default::default(),
                    },
                ] {
                    app.event(PlatformEvent::Input(input)).unwrap();
                }
                assert_eq!(
                    app.form.ui.chart_model(app.chart).unwrap().selected(),
                    Some(p.key)
                );
                let result = app
                    .form
                    .ui
                    .semantics()
                    .into_iter()
                    .find(|node| node.id == app.form.find_name("ChartResult").unwrap())
                    .unwrap();
                app.update(Size::new(width, 900.0), 1.0).unwrap();
                let ui = &app.form.ui;
                let description = ui.chart_semantic_value(app.chart).unwrap();
                assert_eq!(
                    description,
                    ui.chart_model(app.chart).unwrap().describe(p.key).unwrap()
                );
                assert_eq!(
                    result.label == description,
                    ui.chart_model(app.chart).unwrap().settings().view == ChartView::Sparkline
                );
                assert_eq!(
                    ui.scene()
                        .texts
                        .iter()
                        .filter(|run| run.text == description)
                        .count(),
                    1
                );
                app.form.ui.commands_mut().execute(&"ChartUpdate".into());
                app.update(Size::new(width, 900.0), 1.0).unwrap();
                assert_eq!(
                    app.form.ui.chart_model(app.chart).unwrap().selected(),
                    Some(p.key)
                );
            }
        }
    }
}
