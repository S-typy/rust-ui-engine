//! Explicit, versioned storage for the chart demo. No quotes, selection or viewport.
use super::*;
use rust_desktop_ui_controls::{
    ChartIndicatorColors, ChartIndicators, ChartPanelLayout, MAX_CHART_SAMPLES, Srgba8,
};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: u64 = 16 * 1024;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Profile {
    pub enabled: [bool; 5],
    // SMA, EMA, Bollinger, RSI, fast, slow, signal.
    pub periods: [usize; 7],
    pub deviations: f64,
    pub colors: [Option<Srgba8>; 6],
    pub layout: ChartPanelLayout,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            enabled: [true; 5],
            periods: [20, 20, 20, 14, 12, 26, 9],
            deviations: 2.,
            colors: [None; 6],
            layout: ChartPanelLayout::default(),
        }
    }
}
impl Profile {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .periods
            .iter()
            .any(|n| !(1..=MAX_CHART_SAMPLES).contains(n))
        {
            return Err(format!("Период от 1 до {MAX_CHART_SAMPLES}"));
        }
        if self.periods[4] >= self.periods[5] {
            return Err("MACD — быстрый период должен быть меньше медленного".into());
        }
        if !self.deviations.is_finite() || self.deviations <= 0. || self.deviations > 100. {
            return Err("Множитель σ должен быть больше 0 и не больше 100".into());
        }
        Ok(())
    }
    pub fn inks(self) -> ChartIndicatorColors {
        let [sma, ema, bollinger, rsi, macd, signal] = self.colors;
        ChartIndicatorColors {
            sma,
            ema,
            bollinger,
            rsi,
            macd,
            signal,
        }
    }
    pub fn studies(self) -> Option<ChartIndicators> {
        let [sma, ema, bb, rsi, macd] = self.enabled;
        let [a, b, c, d, fast, slow, signal] = self.periods;
        self.enabled.contains(&true).then_some(ChartIndicators {
            sma: sma.then_some(a),
            ema: ema.then_some(b),
            bollinger: bb.then_some((c, self.deviations)),
            rsi: rsi.then_some(d),
            macd: macd.then_some((fast, slow, signal)),
        })
    }
    pub fn install(self, model: &mut ChartModel) -> Result<(), String> {
        self.validate()?;
        model.set_indicators(self.studies()).map_err(error)?;
        model.set_panel_layout(self.layout).map_err(error)?;
        model.set_indicator_colors(self.inks()).map_err(error)?;
        Ok(())
    }
    fn encode(self) -> Result<Vec<u8>, String> {
        self.validate()?;
        serde_json::to_vec_pretty(&serde_json::json!({
            "version":1,"enabled":self.enabled,"periods":self.periods,
            "deviations":self.deviations,
            "colors":self.colors.map(|c|c.map(|v|v.to_string())),
            "shares":self.layout.shares(),
        }))
        .map_err(error)
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let invalid = "Некорректный файл настроек";
        let mut fields: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(bytes).map_err(|_| invalid)?;
        if fields.remove("version").and_then(|v| v.as_u64()) != Some(1) {
            return Err("Неизвестная версия настроек".into());
        }
        let mut take = |key: &str| fields.remove(key).ok_or(invalid);
        let enabled = serde_json::from_value(take("enabled")?).map_err(|_| invalid)?;
        let periods = serde_json::from_value(take("periods")?).map_err(|_| invalid)?;
        let deviations = serde_json::from_value(take("deviations")?).map_err(|_| invalid)?;
        let shares = serde_json::from_value(take("shares")?).map_err(|_| invalid)?;
        let layout = ChartPanelLayout::new(shares).map_err(|_| "Неверные размеры панелей")?;
        let codes: [Option<String>; 6] =
            serde_json::from_value(take("colors")?).map_err(|_| invalid)?;
        if !fields.is_empty() {
            return Err(invalid.into());
        }
        let mut colors = [None; 6];
        for (c, s) in colors.iter_mut().zip(codes) {
            *c = s
                .map(|s| s.parse())
                .transpose()
                .map_err(|_| "Неверный цвет линии")?;
        }
        let profile = Self {
            enabled,
            periods,
            deviations,
            layout,
            colors,
        };
        profile.validate()?;
        Ok(profile)
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        let file = fs::File::open(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "Нет сохранённых настроек"
            } else {
                "Не удалось открыть настройки"
            }
        })?;
        if !file.metadata().map_err(error)?.is_file() {
            return Err("Ожидается файл настроек".into());
        }
        let mut bytes = Vec::new();
        file.take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(error)?;
        if bytes.len() as u64 > LIMIT {
            return Err("Файл настроек слишком большой".into());
        }
        Self::decode(&bytes)
    }
    pub fn save(self, path: &Path) -> Result<(), String> {
        let bytes = self.encode()?;
        fs::create_dir_all(path.parent().ok_or("Недоступен каталог настроек")?).map_err(error)?;
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .map_err(error)?;
        let result = (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result.map_err(error)
    }
}
pub(super) fn path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".local/state")));
    Some(
        base.filter(|p| p.is_absolute())?
            .join("rust-ui-engine")
            .join("chart-indicators.json"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versioned_profiles_validate_even_disabled_fields() {
        let p = Profile {
            enabled: [false, true, true, false, true],
            periods: [9, 17, 14, 9, 7, 23, 4],
            deviations: 1.75,
            colors: [
                Some(Srgba8::new(1, 2, 3, 155)),
                None,
                None,
                None,
                None,
                None,
            ],
            layout: ChartPanelLayout::new([0.38, 0.2, 0.15, 0.27]).unwrap(),
        };
        let bytes = p.encode().unwrap();
        assert_eq!(Profile::decode(&bytes).unwrap(), p);
        assert_eq!(
            Profile::default().studies(),
            Some(ChartIndicators::default())
        );
        for (field, value) in [
            ("version", serde_json::json!(2)),
            ("extra", serde_json::json!(0)),
            ("enabled", serde_json::json!([false])),
            ("periods", serde_json::json!([0, 17, 14, 9, 7, 23, 4])),
            ("periods", serde_json::json!([4, 17, 14, 9, 24, 23, 4])),
            ("shares", serde_json::json!([0.82, 0.02, 0.08, 0.08])),
            ("deviations", serde_json::json!(0)),
            (
                "colors",
                serde_json::json!(["#xy", null, null, null, null, null]),
            ),
        ] {
            let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            json[field] = value;
            assert!(
                Profile::decode(&serde_json::to_vec(&json).unwrap()).is_err(),
                "{field}"
            );
        }
    }
}
