//! A deterministic 1024 Hz source, driven by host ticks. No background timer
//! survives switching views or pausing the feed.
use super::*;
use rust_desktop_ui_controls::{ChartPoint, ChartStream};
use std::time::{Duration, Instant};

const CAPACITY: usize = 32_768;
const WINDOW: usize = 4097;
const BATCH: usize = 32;
const INTERVAL: Duration = Duration::from_micros(31_250);

pub(super) struct Live {
    stream: ChartStream,
    next: i64,
    pub(super) expired: bool,
    pub(super) deadline: Option<Instant>,
}

impl Live {
    fn push(&mut self, n: usize) -> Result<(), String> {
        let end = self
            .next
            .checked_add(n as i64)
            .ok_or("Исчерпаны ключи потока")?;
        let points = (self.next..end)
            .map(|id| {
                let x = id as f64 / 1024.;
                let t = std::f64::consts::TAU * x;
                let y = (0.60 + 0.25 * (0.39 * t).sin()) * (2.5 * t + 0.5 * (0.8 * t).cos()).sin()
                    + 0.105 * (8. * t).sin()
                    + 0.035 * (28. * t).cos();
                ChartPoint { id, x, y: Some(y) }
            })
            .collect::<Vec<_>>();
        self.stream.append(&points).map_err(error)?;
        self.next = end;
        Ok(())
    }
}

impl ChartsDemo {
    fn start_live(&mut self, now: Instant) -> Result<(), String> {
        let mut live = Live {
            stream: ChartStream::new(102, "Сигнал · 1024 Гц", CAPACITY).map_err(error)?,
            next: 1,
            expired: false,
            deadline: Some(now + INTERVAL),
        };
        live.push(CAPACITY)?;
        let frame = live.stream.take_pending().unwrap();
        let settings = ChartSettings {
            x_title: "Время, с".into(),
            y_title: "Амплитуда".into(),
            y_range: Some(ChartRange {
                minimum: -1.,
                maximum: 1.,
            }),
            ..Default::default()
        };
        let mut main =
            ChartModel::from_data_series(frame.clone(), settings.clone()).map_err(error)?;
        main.follow_latest(WINDOW).map_err(error)?;
        let overview = ChartModel::from_data_series(
            frame,
            ChartSettings {
                view: ChartView::Sparkline,
                ..settings
            },
        )
        .map_err(error)?;
        self.form
            .ui
            .set_chart_model(self.chart, main)
            .map_err(error)?;
        self.form
            .ui
            .set_chart_model(self.spark, overview)
            .map_err(error)?;
        self.form
            .ui
            .set_label(self.form.find_name("SparkTitle").unwrap(), "Последние 32 с")
            .map_err(error)?;
        self.form
            .ui
            .set_label(
                self.form.find_name("SparkSubtitle").unwrap(),
                "32 768 точек",
            )
            .map_err(error)?;
        self.form
            .ui
            .commands_mut()
            .set_enabled(&"ChartRange".into(), true);
        self.live = Some(live);
        Ok(())
    }

    fn flush_live(&mut self) -> Result<(), String> {
        let Some(live) = &self.live else {
            return Ok(());
        };
        if let Some(frame) = live.stream.take_pending() {
            self.form
                .ui
                .update_chart_stream(self.chart, frame.clone())
                .map_err(error)?;
            self.form
                .ui
                .update_chart_stream(self.spark, frame)
                .map_err(error)?;
        }
        Ok(())
    }

    pub(super) fn history_expired(&mut self) -> bool {
        let Some(live) = &mut self.live else {
            return false;
        };
        let model = self.form.ui.chart_model(self.chart).unwrap();
        let oldest = (live.next - CAPACITY as i64) as f64 / 1024.;
        let expired = !model.is_following_latest() && model.x_range().maximum < oldest;
        std::mem::replace(&mut live.expired, expired) != expired
    }

    pub(super) fn live_tick(&mut self, now: Instant) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Ok(());
        };
        let Some(due) = live.deadline.filter(|&t| t <= now) else {
            return Ok(());
        };
        // Make at most eight batches after a stall. Only the newest snapshot
        // is sent to the controls; there is no queue of intermediate frames.
        let mut deadline = due;
        for _ in 0..8 {
            live.push(BATCH)?;
            deadline += INTERVAL;
            if deadline > now {
                break;
            }
        }
        live.deadline = Some(if deadline <= now {
            now + INTERVAL
        } else {
            deadline
        });
        self.flush_live()
    }

    pub(super) fn live_command(&mut self, action: u8) -> Result<bool, String> {
        let now = Instant::now();
        match action {
            20 if self.live.is_none() => self.start_live(now)?,
            20 | 22 if self.live.is_some() => {
                self.form
                    .ui
                    .follow_chart_latest(self.chart, WINDOW)
                    .map_err(error)?;
                self.form.ui.reset_chart_view(self.spark).map_err(error)?;
            }
            21 if self.live.is_some() => {
                let live = self.live.as_mut().unwrap();
                live.deadline = live.deadline.is_none().then_some(now + INTERVAL);
            }
            4 if self.live.is_some() => {
                self.live.as_mut().unwrap().push(BATCH)?;
                self.flush_live()?;
            }
            5 if self.live.is_some() => {
                let ui = &mut self.form.ui;
                if ui.chart_model(self.chart).unwrap().is_following_latest() {
                    ui.pan_chart(self.chart, -1., 0.).map_err(error)?;
                } else {
                    ui.reset_chart_view(self.chart).map_err(error)?;
                }
            }
            _ => return Ok(false),
        }
        let caption = if self.live.as_ref().is_some_and(|s| s.deadline.is_none()) {
            "Продолжить"
        } else {
            "Пауза"
        };
        self.form
            .ui
            .set_label(self.form.find_name("ChartPause").unwrap(), caption)
            .map_err(error)?;
        self.update_modes();
        self.update_hint(self.chart)?;
        Ok(true)
    }

    pub(super) fn stream_hint(&self) -> String {
        let live = self.live.as_ref().unwrap();
        let model = self.form.ui.chart_model(self.chart).unwrap();
        let state = if live.deadline.is_none() {
            "Пауза"
        } else {
            "Запись"
        };
        let position = if model.is_following_latest() {
            "последние 4 с"
        } else if live.expired {
            "данные вышли за пределы буфера"
        } else {
            "просмотр истории"
        };
        format!(
            "{state} · {position}. Ctrl + колесо меняет масштаб. «К последним» возвращает текущие данные."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(app: &mut ChartsDemo, size: Size, name: &str) {
        assert!(app.form.ui.commands_mut().execute(&name.into()), "{name}");
        app.update(size, 1.).unwrap();
    }
    fn revision(app: &ChartsDemo) -> u64 {
        let read = |id| {
            app.form
                .ui
                .chart_model(id)
                .unwrap()
                .data_series()
                .unwrap()
                .stream_revision()
                .unwrap()
        };
        assert_eq!(read(app.chart), read(app.spark));
        read(app.chart)
    }

    #[test]
    fn timed_batches_pause_and_resume_without_losing_the_history_view() {
        for width in [760., 1100.] {
            let mut app =
                ChartsDemo::new(crate::generated_charts::window_definition(), false).unwrap();
            let size = Size::new(width, 900.);
            app.update(size, 1.).unwrap();
            command(&mut app, size, "ChartLive");
            assert_eq!(revision(&app), 1);
            let due = app.live.as_ref().unwrap().deadline.unwrap();
            app.live_tick(due - INTERVAL).unwrap();
            assert_eq!(revision(&app), 1);
            app.live_tick(due + INTERVAL * 3).unwrap();
            assert_eq!(revision(&app), 5);
            let main = app.form.ui.chart_model(app.chart).unwrap();
            assert_eq!(
                main.x_range(),
                ChartRange {
                    minimum: 28.125,
                    maximum: 32.125
                }
            );
            command(&mut app, size, "ChartRange");
            let fixed = app.form.ui.chart_model(app.chart).unwrap().x_range();
            assert!(fixed.maximum < 32.125);
            app.live_tick(due + INTERVAL * 100).unwrap();
            assert_eq!(revision(&app), 13);
            assert_eq!(app.form.ui.chart_model(app.chart).unwrap().x_range(), fixed);
            command(&mut app, size, "ChartPause");
            assert!(app.live.as_ref().unwrap().deadline.is_none());
            for label in ["Продолжить", "К последним"] {
                assert!(
                    app.form.ui.scene().texts.iter().any(|t| t.text == label),
                    "{label} at {width}"
                );
            }
            app.live_tick(due + INTERVAL * 200).unwrap();
            assert_eq!(revision(&app), 13);
            command(&mut app, size, "ChartUpdate");
            assert_eq!(revision(&app), 14);
            app.live.as_mut().unwrap().push(CAPACITY).unwrap();
            app.flush_live().unwrap();
            app.update(size, 1.).unwrap();
            assert!(app.stream_hint().contains("вышли"));
            command(&mut app, size, "ChartLatest");
            let main = app.form.ui.chart_model(app.chart).unwrap();
            assert!(main.is_following_latest());
            assert_eq!(main.x_range().maximum, 64. + 13. / 32.);
            command(&mut app, size, "ChartPause");
            assert!(app.live.as_ref().unwrap().deadline.is_some());
            command(&mut app, size, "ChartBar");
            assert!(app.live.is_none());
            assert!(
                app.form
                    .ui
                    .chart_model(app.spark)
                    .unwrap()
                    .data_series()
                    .is_none()
            );
        }
    }
}
