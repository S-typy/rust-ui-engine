//! Application-owned themes and example image resources.
use rust_desktop_ui_controls::{
    Controls, ImageSource, Theme, ThemeConfig, ThemeDensity, ThemeMode,
};
use rust_desktop_ui_xaml as xaml;

pub(crate) fn theme(
    mode: xaml::Theme,
    density: xaml::ThemeDensity,
    accent: Option<[u8; 3]>,
) -> Result<Theme, String> {
    let mode = match mode {
        xaml::Theme::Light => ThemeMode::Light,
        xaml::Theme::Dark => ThemeMode::Dark,
        xaml::Theme::HighContrastLight => ThemeMode::HighContrastLight,
        xaml::Theme::HighContrastDark => ThemeMode::HighContrastDark,
    };
    let density = match density {
        xaml::ThemeDensity::Comfortable => ThemeDensity::Comfortable,
        xaml::ThemeDensity::Compact => ThemeDensity::Compact,
        xaml::ThemeDensity::Touch => ThemeDensity::Touch,
    };
    if density == ThemeDensity::Comfortable && accent.is_none() {
        return Ok(match mode {
            ThemeMode::Light => Theme::FluentLight,
            ThemeMode::Dark => Theme::FluentDark,
            ThemeMode::HighContrastLight => Theme::HighContrastLight,
            ThemeMode::HighContrastDark => Theme::HighContrastDark,
        });
    }
    let mut config = ThemeConfig::new(mode).with_density(density);
    if let Some(accent) = accent {
        config = config.with_accent(accent).map_err(|e| e.to_string())?;
    }
    Ok(Theme::Configured(config))
}

pub(crate) const LANDSCAPE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="120" viewBox="0 0 240 120"><defs><linearGradient id="sky" x2="0" y2="1"><stop stop-color="#41b8e6"/><stop offset="1" stop-color="#d8f3f0"/></linearGradient></defs><rect width="240" height="120" rx="12" fill="url(#sky)"/><circle cx="187" cy="30" r="15" fill="#ffe09a"/><path d="M0 112L69 39L140 120H0Z" fill="#376d82"/><path d="M60 120L150 48L240 112V120Z" fill="#427b63"/><path d="M69 39L50 59L70 55L84 59Z" fill="#f7f9fd"/></svg>"##;

// A transparent frame around the drawing exposes the editor's alpha grid.
pub(crate) const POSTCARD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180" viewBox="0 0 320 180">
<defs>
 <linearGradient id="sky" x2="0" y2="1"><stop stop-color="#519fd3"/><stop offset="1" stop-color="#ffdec1"/></linearGradient>
 <linearGradient id="lake" x2="0" y2="1"><stop stop-color="#88d6d3"/><stop offset="1" stop-color="#217e9d"/></linearGradient>
 <clipPath id="frame"><rect x="7" y="7" width="306" height="166" rx="14"/></clipPath>
</defs>
<g clip-path="url(#frame)">
 <rect width="320" height="107" fill="url(#sky)"/>
 <circle cx="221" cy="50" r="20" fill="#fff1ba"/>
 <path fill="#fff" opacity=".65" d="M25 42h74q-5-8-17-7q-14-20-32-3q-18-1-25 10M245 55h62q-10-12-19-7q-14-17-26-1q-11-2-17 8"/>
 <path fill="#6c90b2" d="M6 97L56 61L101 97L133 78L178 96L206 75L222 83L260 60L315 92V112H6Z"/>
 <path fill="#376688" d="M22 108L111 28L164 79L182 63L227 107Z"/>
 <path fill="#f2faff" d="M76 60L111 28L147 63L122 51L114 61L100 50Z"/>
 <path fill="#427e86" d="M2 80L38 89L80 108L153 77L213 104L249 82L316 65V121H4Z"/>
 <path fill="url(#lake)" d="M4 106H316V177H4Z"/>
 <path fill="none" stroke="#e1fff6" stroke-width="2" opacity=".7" d="M124 113H177M196 117H245M208 125H228M84 128H137M157 144H208M105 153H144"/>
 <path fill="#f8f6dd" d="M174 100L158 129H174ZM177 107L188 129H177Z"/>
 <path fill="#bc4d36" d="M155 131H191L185 136H160Z"/>
 <path fill="#18505d" d="M0 94L30 105L94 142L38 137L0 138ZM320 112L281 127L216 155L320 157Z"/>
 <path fill="#133f49" d="M0 126L31 134L131 180H0ZM320 138L185 180H320ZM23 70L8 110H17L4 132H46L34 111H40ZM52 87L37 127H44L32 146H71L60 126H66ZM289 79L270 122H279L264 144H311L299 120H308ZM263 109L246 149H280Z"/>
</g></svg>"##;

pub(crate) fn register_images(ui: &mut Controls) -> Result<(), String> {
    // Original geometry: an abstract landscape and a currentColor compass.
    // Resource decoding cannot access files, network or system fonts.

    const COMPASS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><circle cx="32" cy="32" r="27" fill="none" stroke="currentColor" stroke-width="3"/><path d="M42 19L36 36L20 45L27 27Z" fill="currentColor"/></svg>"##;
    for (name, data) in [
        ("Landscape", LANDSCAPE),
        ("Postcard", POSTCARD),
        ("Compass", COMPASS),
        ("Broken", "<svg>"),
    ] {
        let source = ImageSource::from_bytes(
            data.as_bytes().to_vec(),
            rust_desktop_ui_controls::ImageFormat::Svg,
        )
        .map_err(|e| e.to_string())?;
        ui.register_image_source(name, source)
            .map_err(|e| e.to_string())?;
    }
    // Original 2x2 RGBA checker, encoded as PNG.
    const CHECKER: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6,
        0, 0, 0, 114, 182, 13, 36, 0, 0, 0, 22, 73, 68, 65, 84, 120, 156, 99, 96, 136, 223, 241,
        255, 255, 49, 159, 255, 12, 96, 2, 200, 1, 0, 89, 226, 10, 77, 76, 54, 151, 197, 0, 0, 0,
        0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let checker =
        ImageSource::from_bytes(CHECKER.to_vec(), rust_desktop_ui_controls::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
    ui.register_image_source("Checker", checker)
        .map_err(|e| e.to_string())?;
    Ok(())
}
