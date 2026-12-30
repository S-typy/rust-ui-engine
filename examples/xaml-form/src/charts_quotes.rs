//! Simulated minute quotes. A stalled application skips ticks instead of
//! replaying a backlog. Only the last twelve hours feed the live overview.
use super::*;
use rust_desktop_ui_controls::ChartCandleStream;
use std::time::{Duration, Instant};

const INTERVAL: Duration = Duration::from_millis(250);
const UPDATES: u64 = 16;
const OVERVIEW: usize = 720;
pub(super) fn detail(time: i64) -> ChartRange {
    ChartRange {
        minimum: (time - 72 * MINUTE + MINUTE / 2) as f64,
        maximum: (time + MINUTE / 2) as f64,
    }
}
pub(super) struct Quotes {
    pub(super) stream: ChartCandleStream,
    pub(super) deadline: Option<Instant>,
    ticks: u64,
    started: bool,
}
impl Quotes {
    pub(super) fn new(data: ChartCandleSeries) -> Self {
        Self {
            stream: ChartCandleStream::new(data),
            deadline: None,
            ticks: 0,
            started: false,
        }
    }
    pub(super) fn paused(&self) -> bool {
        self.started && self.deadline.is_none()
    }
    pub(super) fn last(&self) -> ChartCandle {
        let data = self.stream.snapshot();
        *data.get(data.len() - 1).unwrap()
    }
    fn advance(&mut self, now: Instant) -> Result<ChartCandleSeries, String> {
        let mut c = self.last();
        self.ticks += 1;
        if self.ticks.is_multiple_of(UPDATES) {
            c = ChartCandle {
                time: c.time + MINUTE,
                open: c.close,
                high: c.close,
                low: c.close,
                close: c.close,
                volume: 0,
            };
        }
        let t = self.ticks as f64;
        let delta = (8. * (t * 0.49).sin() + 5. * (t * 1.77).cos()).round();
        c.close = ((c.close * 100.).round() + delta) / 100.;
        c.high = c.high.max(c.close);
        c.low = c.low.min(c.close);
        c.volume += 12 + delta.abs() as u64 * 4;
        self.stream.publish(&[c]).map_err(error)?;
        self.deadline = Some(now + INTERVAL);
        Ok(self.stream.take_pending().unwrap())
    }
}
impl ChartsDemo {
    pub(super) fn quote_command(&mut self, action: u8) -> Result<(), String> {
        let q = self.quotes.as_mut().unwrap();
        if action == 21 {
            q.started = true;
            q.deadline = q.deadline.is_none().then(|| Instant::now() + INTERVAL);
            let label = if q.paused() {
                "Продолжить"
            } else {
                "Пауза"
            };
            self.form
                .ui
                .set_label(self.form.find_name("ChartPause").unwrap(), label)
                .map_err(error)?;
        } else {
            let time = q.last().time;
            self.latest_quotes(time)?;
            self.form.ui.reset_chart_view(self.spark).map_err(error)?;
        }
        self.update_modes();
        self.update_hint(self.chart)
    }
    fn latest_quotes(&mut self, time: i64) -> Result<(), String> {
        let mut model = self.form.ui.chart_model(self.chart).unwrap().clone();
        model
            .set_view_ranges(Some(detail(time)), None)
            .map_err(error)?;
        self.form
            .ui
            .set_chart_model(self.chart, model)
            .map_err(error)
    }
    pub(super) fn quote_tick(&mut self, now: Instant) -> Result<(), String> {
        let Some(q) = &mut self.quotes else {
            return Ok(());
        };
        if q.deadline.is_none_or(|due| due > now) {
            return Ok(());
        }
        // Never replace a model underneath an active pan or click.
        if self
            .form
            .ui
            .runtime
            .captured()
            .is_some_and(|id| id == self.chart || id == self.spark)
        {
            q.deadline = Some(now + INTERVAL);
            return Ok(());
        }
        let old = q.last().time;
        let settings = self.form.ui.chart_model(self.chart).unwrap().settings();
        let follow = settings.x_range == Some(detail(old)) && settings.y_range.is_none();
        let data = q.advance(now)?;
        let time = q.last().time;
        let start = data.len().saturating_sub(OVERVIEW);
        let closes = (start..data.len())
            .map(|i| data.get(i).unwrap().close)
            .collect();
        let overview = ChartDataSeries::uniform(
            106,
            "Закрытие",
            start as i64,
            data.get(start).unwrap().time as f64,
            MINUTE as f64,
            closes,
        )
        .map_err(error)?;
        let mut spark = self.form.ui.chart_model(self.spark).unwrap().clone();
        let mut config = spark.settings().clone();
        if q.ticks == 1 {
            config.x_range = None;
            config.y_range = None;
            self.form
                .ui
                .set_label(
                    self.form.find_name("SparkSubtitle").unwrap(),
                    "Последние 12 ч",
                )
                .map_err(error)?;
        }
        spark.replace_data_series(overview, config).map_err(error)?;
        self.form
            .ui
            .set_chart_model(self.spark, spark)
            .map_err(error)?;
        self.form
            .ui
            .update_chart_candles(self.chart, data)
            .map_err(error)?;
        if follow && time != old {
            self.latest_quotes(time)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn command(app: &mut ChartsDemo, name: &str) {
        assert!(app.form.ui.commands_mut().execute(&name.into()));
        app.update(Size::new(1100., 900.), 1.25).unwrap();
    }
    fn tick(app: &mut ChartsDemo) {
        let due = app.quotes.as_ref().unwrap().deadline.unwrap();
        app.quote_tick(due).unwrap();
    }
    #[test]
    fn quote_clock_switches_views_pauses_and_leaves_history_in_place() {
        let mut app = ChartsDemo::new(crate::generated_charts::window_definition(), false).unwrap();
        command(&mut app, "ChartCandles");
        assert!(app.quotes.as_ref().unwrap().deadline.is_none());
        let start = app.quotes.as_ref().unwrap().last();
        command(&mut app, "ChartIndicators");
        let key = rust_desktop_ui_controls::ChartPointKey {
            series: 105,
            point: END,
        };
        app.form
            .ui
            .set_chart_selected(app.chart, Some(key))
            .unwrap();
        let before = app
            .form
            .ui
            .chart_model(app.chart)
            .unwrap()
            .indicators_at(key)
            .unwrap();
        command(&mut app, "ChartPause");
        tick(&mut app);
        let last = app.quotes.as_ref().unwrap().last();
        assert_eq!(last.time, start.time);
        assert!(last.volume > start.volume);
        let after = app
            .form
            .ui
            .chart_model(app.chart)
            .unwrap()
            .indicators_at(key)
            .unwrap();
        assert_ne!(before.ema, after.ema);
        assert_eq!(
            app.form
                .ui
                .chart_model(app.spark)
                .unwrap()
                .data_series()
                .unwrap()
                .len(),
            OVERVIEW
        );
        command(&mut app, "ChartCrosshair");
        command(&mut app, "ChartOhlc");
        assert_eq!(app.cursor, ChartCursorMode::Crosshair);
        for _ in 1..UPDATES {
            tick(&mut app);
        }
        assert_eq!(app.quotes.as_ref().unwrap().last().time, END + MINUTE);
        let m = app.form.ui.chart_model(app.chart).unwrap();
        assert_eq!(m.selected(), Some(key));
        assert!(
            m.indicators_at(rust_desktop_ui_controls::ChartPointKey {
                point: END + MINUTE,
                ..key
            })
            .unwrap()
            .signal
            .is_some()
        );
        assert_eq!(
            app.form
                .ui
                .chart_model(app.chart)
                .unwrap()
                .settings()
                .x_range,
            Some(detail(END + MINUTE))
        );
        command(&mut app, "ChartPause");
        app.quote_tick(Instant::now() + Duration::from_secs(12))
            .unwrap();
        assert_eq!(app.quotes.as_ref().unwrap().ticks, UPDATES);
        app.form.ui.pan_chart(app.chart, -1., 0.).unwrap();
        let range = app
            .form
            .ui
            .chart_model(app.chart)
            .unwrap()
            .settings()
            .x_range;
        command(&mut app, "ChartPause");
        for _ in 0..UPDATES {
            tick(&mut app);
        }
        assert_eq!(
            app.form
                .ui
                .chart_model(app.chart)
                .unwrap()
                .settings()
                .x_range,
            range
        );
        command(&mut app, "ChartLatest");
        assert_eq!(
            app.form
                .ui
                .chart_model(app.chart)
                .unwrap()
                .settings()
                .x_range,
            Some(detail(END + 2 * MINUTE))
        );
        command(&mut app, "ChartUpdate");
        assert_eq!(app.quotes.as_ref().unwrap().last().time, END);
        assert!(app.quotes.as_ref().unwrap().deadline.is_none());
        assert!(
            app.form
                .ui
                .chart_model(app.chart)
                .unwrap()
                .indicators()
                .is_some()
        );
        command(&mut app, "ChartIndicators");
        assert!(
            app.form
                .ui
                .chart_model(app.chart)
                .unwrap()
                .indicators()
                .is_none()
        );
        command(&mut app, "ChartLive");
        assert!(app.quotes.is_none());
        command(&mut app, "ChartCandles");
        assert!(app.live.is_none());
        command(&mut app, "ChartLine");
        assert!(app.quotes.is_none());
    }
}
