use super::*;
use crate::theme::Elevation;
use rust_desktop_ui_core::{RuleEdge, SurfaceShadow};

/// The row owns cell geometry. The editor paints once over the value area,
/// including any embedded actions. It must not add another rounded frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CellEditor {
    Table,
    Number,
    Property,
}

impl Control {
    pub(super) fn cell_presentation(&self, theme: Theme) -> Option<CellEditor> {
        self.cell_editor.filter(|_| theme.uses_fluent_shades())
    }

    pub(super) fn effective_editor_style(
        &self,
        theme: Theme,
        mut style: EditBoxStyle,
    ) -> EditBoxStyle {
        if let Some(cell) = self.cell_presentation(theme) {
            style.padding.get_or_insert(Edges {
                left: 8.,
                right: if cell == CellEditor::Property { 8. } else { 5. },
                top: 3.,
                bottom: 3.,
            });
        }
        style
    }
}

impl CellEditor {
    pub(super) fn paint(
        self,
        scene: &mut Scene,
        b: Rect,
        clip: Rect,
        style: crate::editor::ResolvedEditBoxStyle,
        invalid: bool,
    ) {
        fill_clipped(scene, b, clip, style.background);
        if !style.focus_visible && !invalid && self == Self::Property {
            return;
        }
        let color = if style.focus_visible && !invalid {
            style.accent
        } else {
            style.border
        };
        let w = b.width.min(1.);
        let h = b.height.min(1.);
        for (edge, rect) in [
            (
                RuleEdge::Bottom,
                Rect::new(b.x, b.y + b.height - h, b.width, h),
            ),
            (RuleEdge::Top, Rect::new(b.x, b.y, b.width, h)),
            (RuleEdge::Left, Rect::new(b.x, b.y, w, b.height)),
            (
                RuleEdge::Right,
                Rect::new(b.x + b.width - w, b.y, w, b.height),
            ),
        ] {
            if let Some(strip) = rect.intersection(clip) {
                scene.fill_rect(strip, color, Some(edge));
            }
            // The inspector already draws the divider and the selected name.
            if self == Self::Property && !invalid {
                break;
            }
        }
    }
}

/// Shared surface for a retained control. Frame geometry never grows on
/// hover or focus, and the optional lower edge stays inside the same clip.
struct ControlFrame {
    fill: Color,
    border: Color,
    width: f32,
    radius: f32,
    lower: Option<Color>,
    shadow: Option<SurfaceShadow>,
}

impl ControlFrame {
    fn paint(self, scene: &mut Scene, bounds: Rect, clip: Rect) {
        let half = bounds.width.min(bounds.height) * 0.5;
        if half <= 0. {
            return;
        }
        let radius = self.radius.min(half);
        let width = self.width.min(half);
        if self.shadow.is_some() {
            scene.rounded_surface(bounds, clip, radius, self.fill, self.shadow);
        } else {
            editor_fill(scene, bounds, clip, radius, self.fill);
        }
        if width <= 0. || self.border.a == 0. {
            return;
        }
        shape_border(scene, bounds, clip, radius, width, self.border);
        // A custom translucent border is painted just once, including at the bottom.
        if let Some(color) = self.lower.filter(|c| *c != self.border && c.a > 0.) {
            let edge = width.min(1.);
            let strip = Rect::new(
                bounds.x + radius,
                bounds.y + bounds.height - edge,
                (bounds.width - 2. * radius).max(0.),
                edge,
            );
            if let Some(strip) = strip.intersection(clip) {
                scene.fill_rect(strip, color, Some(RuleEdge::Bottom));
            }
        }
    }
}

impl crate::editor::ResolvedEditBoxStyle {
    pub(super) fn paint_frame(
        self,
        scene: &mut Scene,
        bounds: Rect,
        clip: Rect,
        theme: Theme,
        focus: f32,
    ) {
        let outline = self.focus_visible && !theme.is_fluent();
        ControlFrame {
            fill: self.background,
            border: if outline { self.accent } else { self.border },
            width: if outline {
                self.border_width.max(2.)
            } else {
                self.border_width
            },
            radius: self.corner_radius,
            lower: self.bottom_border,
            shadow: None,
        }
        .paint(scene, bounds, clip);
        if (self.focus_visible || focus > 0.) && theme.is_fluent() {
            let radius = self
                .corner_radius
                .min(bounds.width.min(bounds.height) * 0.5);
            let indent = radius.max(2.).min((bounds.width - 2.).max(0.) * 0.5);
            // Keep a visible focus cue on the first frame and extend it
            // symmetrically. A lost focus contracts and fades immediately.
            let fraction = 0.22 + 0.78 * focus;
            let indent = indent + (bounds.width * 0.5 - indent) * (1. - fraction);
            let thickness = 2.0_f32.min(bounds.height);
            fill_clipped(
                scene,
                Rect::new(
                    bounds.x + indent,
                    bounds.y + bounds.height - thickness,
                    (bounds.width - 2. * indent).max(0.),
                    thickness,
                ),
                clip,
                if self.focus_visible {
                    self.accent
                } else {
                    Color {
                        a: self.accent.a * focus,
                        ..self.accent
                    }
                },
            );
        }
    }
}

impl crate::button::ResolvedButtonStyle {
    pub(super) fn paint_frame(self, scene: &mut Scene, bounds: Rect, clip: Rect, radius: f32) {
        ControlFrame {
            fill: self.background,
            border: self.border,
            width: self.border_width,
            radius,
            lower: Some(self.bottom_border),
            shadow: self.shadow,
        }
        .paint(scene, bounds, clip);
    }

    pub(super) fn paint_focus(
        self,
        scene: &mut Scene,
        bounds: Rect,
        clip: Rect,
        indicator: Option<(Rect, f32)>,
    ) {
        if !self.focus_visible {
            return;
        }
        // Leave the label alone when the indicator has space for a focus halo.
        if self.compact_focus
            && let Some((shape, radius)) = indicator
        {
            let gap = 4.;
            let outer = Rect::new(
                shape.x - gap,
                shape.y - gap,
                shape.width + gap * 2.,
                shape.height + gap * 2.,
            );
            if shape.width > 0. && shape.height > 0. && outer.intersection(bounds) == Some(outer) {
                shape_border(scene, outer, clip, radius + gap, 2., self.accent);
                return;
            }
        }
        let inset = if self.compact_focus
            && indicator.is_none()
            && self.border_width > 0.
            && bounds.width.min(bounds.height) > 4.
        {
            0.
        } else {
            2.0_f32.min(bounds.width * 0.5).min(bounds.height * 0.5)
        };
        let focus = Rect::new(
            bounds.x + inset,
            bounds.y + inset,
            (bounds.width - 2. * inset).max(0.),
            (bounds.height - 2. * inset).max(0.),
        );
        shape_border(
            scene,
            focus,
            clip,
            (self.corner_radius - inset).max(0.),
            2.,
            self.accent,
        );
    }
}

/// Semantic text color that follows the current theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextTone {
    #[default]
    Primary,
    Secondary,
}

/// Typography for a non-editable label. Explicit colors survive theme changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub font_size: Option<f32>,
    pub font_weight: Option<u16>,
    pub foreground: Option<Color>,
    pub tone: TextTone,
    pub wrap: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_size: None,
            font_weight: None,
            foreground: None,
            tone: TextTone::Primary,
            wrap: true,
        }
    }
}

impl TextStyle {
    pub fn validate(self) -> Result<(), ControlError> {
        if self
            .font_size
            .is_some_and(|size| !size.is_finite() || size <= 0.0 || size > 512.0)
            || self
                .font_weight
                .is_some_and(|weight| !(1..=1000).contains(&weight))
        {
            return Err(ControlError::Invalid(
                "Text size must be in (0, 512] and weight in [1, 1000]".into(),
            ));
        }
        if self.foreground.is_some_and(|color| {
            [color.r, color.g, color.b, color.a]
                .into_iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
        }) {
            return Err(ControlError::Invalid(
                "Text color channels must be finite and in [0, 1]".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn color(self, theme: Theme, enabled: bool) -> Color {
        if !enabled {
            theme.chrome().disabled_text
        } else {
            self.foreground.unwrap_or(match self.tone {
                TextTone::Primary => theme.tokens().text,
                TextTone::Secondary => theme.tokens().muted,
            })
        }
    }
}

/// Theme-relative decoration of a layout panel; it adds no semantic node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceKind {
    #[default]
    Transparent,
    /// A flat content background with no edge, shadow or corner inset.
    Content,
    Card,
}

impl Controls {
    /// A single-line title. The host reserves the system buttons through the
    /// label's padding or its layout slot. Centering uses the parent row, then
    /// clamps the text between the reserved areas. The accessible name stays full.
    pub fn window_title(
        &mut self,
        parent: WidgetId,
        title: impl Into<String>,
        align: TextAlign,
        style: LayoutStyle,
    ) -> Result<WidgetId, ControlError> {
        let id = self.label(parent, title, style)?;
        let c = self.controls.get_mut(&id).unwrap();
        c.window_title = Some(align);
        c.text_style = TextStyle {
            font_size: Some(14.),
            font_weight: Some(600),
            wrap: false,
            ..Default::default()
        };
        Ok(id)
    }

    pub(super) fn paint_window_title(
        &mut self,
        id: WidgetId,
        bounds: Rect,
        clip: Rect,
    ) -> Result<bool, ControlError> {
        let Some(c) = self.controls.get(&id) else {
            return Ok(false);
        };
        let Some(align) = c.window_title else {
            return Ok(false);
        };
        let padding = self.runtime.tree().node(id).unwrap().props.style.padding;
        let area = Rect::new(
            bounds.x + padding.left,
            bounds.y + padding.top,
            (bounds.width - padding.horizontal()).max(0.),
            (bounds.height - padding.vertical()).max(0.),
        );
        let Some(clip) = area.intersection(clip) else {
            return Ok(true);
        };
        let tokens = self.theme.tokens();
        let ink = if self.window_focused || self.theme.is_high_contrast() {
            tokens.text
        } else {
            tokens.muted
        };
        let label = c.label.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut run = TextRun::new(
            label,
            area,
            ink,
            c.text_style.font_size.unwrap_or(tokens.font_size),
        );
        run.weight = c.text_style.font_weight.unwrap_or(600);
        run.wrap = false;
        run.clip = clip;
        let fitted = self
            .engine
            .fit_text(
                &run,
                &[],
                rust_desktop_ui_core::TextTrimming::CharacterEllipsis,
                Some(1),
            )
            .map_err(|e| ControlError::Text(e.to_string()))?;
        let mut run = fitted.run;
        let width = fitted.measured.width.ceil().min(area.width);
        let last = area.x + (area.width - width).max(0.);
        run.bounds.x = match align {
            TextAlign::Start => area.x,
            TextAlign::End => last,
            TextAlign::Center => {
                let row = self
                    .runtime
                    .tree()
                    .parent(id)
                    .and_then(|p| self.runtime.bounds(p))
                    .unwrap_or(area);
                (row.x + (row.width - width) * 0.5).clamp(area.x, last)
            }
        };
        run.bounds.width = width;
        run.bounds.y += ((area.height - fitted.measured.height) * 0.5).max(0.);
        if width > 0. && !run.text.is_empty() {
            self.scene.text(run);
        }
        Ok(true)
    }

    fn require_label(&self, id: WidgetId) -> Result<(), ControlError> {
        if self
            .controls
            .get(&id)
            .is_some_and(|control| matches!(control.kind, Kind::Label))
            && self.runtime.tree().node(id).is_some()
        {
            Ok(())
        } else {
            Err(ControlError::Invalid(
                "Text style requires a live label".into(),
            ))
        }
    }

    pub fn set_text_style(&mut self, id: WidgetId, style: TextStyle) -> Result<(), ControlError> {
        self.require_label(id)?;
        style.validate()?;
        let control = self.controls.get_mut(&id).unwrap();
        if control.text_style != style {
            control.text_style = style;
            self.scene_dirty = true;
        }
        Ok(())
    }

    pub fn text_style(&self, id: WidgetId) -> Option<TextStyle> {
        self.require_label(id).ok()?;
        Some(self.controls[&id].text_style)
    }

    /// Set equal left and right text insets in logical pixels (default 8).
    /// Use zero to align standalone field captions with their editor frames.
    pub fn set_label_inset(&mut self, id: WidgetId, inset: f32) -> Result<(), ControlError> {
        self.require_label(id)?;
        if !inset.is_finite() || !(0.0..=16_384.0).contains(&inset) {
            return Err(ControlError::Invalid("Invalid label inset".into()));
        }
        let control = self.controls.get_mut(&id).unwrap();
        if control.label_inset != inset {
            control.label_inset = inset;
            self.scene_dirty = true;
        }
        Ok(())
    }

    /// Opt into height measured from the current label, typography and width.
    /// Explicit heights remain application-owned until this is enabled.
    pub fn set_text_auto_height(
        &mut self,
        id: WidgetId,
        enabled: bool,
    ) -> Result<(), ControlError> {
        self.require_label(id)?;
        self.controls.get_mut(&id).unwrap().text_auto_height = enabled;
        self.scene_dirty = true;
        Ok(())
    }

    pub fn set_surface(&mut self, id: WidgetId, surface: SurfaceKind) -> Result<(), ControlError> {
        if self.runtime.tree().node(id).is_none() {
            return Err(ControlError::Invalid(
                "Surface requires a live panel".into(),
            ));
        }
        let control = self
            .controls
            .get_mut(&id)
            .filter(|control| matches!(control.kind, Kind::Panel | Kind::Scroll { .. }))
            .ok_or_else(|| ControlError::Invalid("Surface requires a panel".into()))?;
        control.surface = Some(surface);
        control.transparent_panel = true;
        self.scene_dirty = true;
        self.refresh_paints()
    }

    pub fn surface(&self, id: WidgetId) -> Option<SurfaceKind> {
        self.runtime.tree().node(id)?;
        self.controls.get(&id)?.surface
    }

    /// Measures the exact font size, weight and wrapping used by label painting.
    /// Width excludes both horizontal label insets.
    pub fn measure_styled_text(
        &mut self,
        text: &str,
        width: f32,
        style: TextStyle,
    ) -> Result<Size, ControlError> {
        style.validate()?;
        if !width.is_finite() || !(0.0..=16_384.0).contains(&width) {
            return Err(ControlError::Invalid(
                "Text measure width must be finite and in [0, 16384]".into(),
            ));
        }
        if text.len() > 1024 * 1024 {
            return Err(ControlError::Text(TextError::TextTooLong.to_string()));
        }
        let prepared = self
            .engine
            .prepare(
                &TextRun {
                    sensitive: false,
                    bounds: Rect::new(0.0, 0.0, width, 0.0),
                    clip: Rect::new(0.0, 0.0, 0.0, 0.0),
                    text: text.to_owned(),
                    font_size: style.font_size.unwrap_or(self.theme.tokens().font_size),
                    color: style.color(self.theme, true),
                    weight: style.font_weight.unwrap_or(400),
                    align: TextAlign::Start,
                    wrap: style.wrap,
                },
                1.0,
            )
            .map_err(|error| ControlError::Text(error.to_string()))?;
        Ok(Size::new(prepared.width, prepared.height))
    }

    pub(super) fn sync_text_heights(&mut self) -> Result<(), ControlError> {
        let labels: Vec<_> = self
            .controls
            .iter()
            .filter(|(_, control)| control.text_auto_height)
            .filter_map(|(&id, control)| {
                self.runtime.bounds(id).map(|bounds| {
                    (
                        id,
                        (bounds.width - 2. * control.label_inset).clamp(0.0, 16_384.0),
                    )
                })
            })
            .collect();
        for (id, width) in labels {
            let height = self.measure_text_display(id, width)?.height.ceil();
            if self
                .runtime
                .tree()
                .node(id)
                .is_some_and(|node| node.props.style.height != Length::Px(height))
            {
                self.edit_props(id, |props| props.style.height = Length::Px(height))?;
            }
        }
        Ok(())
    }
}

pub(super) fn paint_ribbon(
    scene: &mut Scene,
    bounds: Rect,
    clip: Rect,
    theme: Theme,
    caption_height: f32,
) {
    let chrome = theme.chrome();
    let metrics = theme.metrics();
    let radius = metrics.surface_radius;
    ControlFrame {
        fill: chrome.ribbon_surface,
        border: chrome.surface_border,
        width: metrics.border_width,
        radius,
        lower: None,
        shadow: theme.elevation(Elevation::Ribbon),
    }
    .paint(scene, bounds, clip);
    if caption_height > 0. && theme.uses_fluent_shades() {
        let height = caption_height.min(bounds.height);
        let band = Rect::new(
            bounds.x,
            bounds.y + bounds.height - height,
            bounds.width,
            height,
        );
        if let Some(view) = clip.intersection(band) {
            // Crop the same rounded interior as the command surface.
            editor_fill(
                scene,
                inset(bounds, metrics.border_width),
                view,
                (radius - metrics.border_width).max(0.),
                theme.table().group,
            );
        }
    }
}

/// Passed down the paint traversal, so transparent layout wrappers do not
/// reset the surface and reparenting cannot leave a stale depth behind.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PanelLayer {
    Canvas,
    Raised,
    Inset,
}

impl Controls {
    pub(super) fn panel_layer(&self, id: WidgetId, inherited: PanelLayer) -> PanelLayer {
        let Some(control) = self.controls.get(&id) else {
            return inherited;
        };
        if control.popup_surface || control.ribbon_surface.is_some() {
            return PanelLayer::Raised;
        }
        if !matches!(control.kind, Kind::Panel | Kind::Scroll { .. }) {
            return inherited;
        }
        if control.surface == Some(SurfaceKind::Card)
            || self.groups.get(&id).is_some_and(|group| group.is_card())
            || self.tabs.get(&id).is_some_and(|tabs| !tabs.legacy_layout)
        {
            return match inherited {
                PanelLayer::Canvas => PanelLayer::Raised,
                PanelLayer::Raised | PanelLayer::Inset => PanelLayer::Inset,
            };
        }
        inherited
    }
}

/// Use the same inner rounded outline for the header wash and the card.
/// Cropping the outline to the actual header also works for side expanders.
pub(super) fn paint_card(
    scene: &mut Scene,
    bounds: Rect,
    clip: Rect,
    panel: crate::theme::PanelSurface,
    header: Option<(Rect, Color)>,
) {
    ControlFrame {
        fill: panel.fill,
        border: panel.border,
        width: panel.width,
        radius: panel.radius,
        lower: None,
        shadow: panel.shadow,
    }
    .paint(scene, bounds, clip);
    if let Some((band, color)) = header
        && let Some(view) = clip.intersection(band)
    {
        let inner = inset(bounds, panel.width);
        editor_fill(
            scene,
            inner,
            view,
            (panel.radius - panel.width).max(0.),
            color,
        );
    }
}

pub(super) fn inset(bounds: Rect, amount: f32) -> Rect {
    let x = amount.min(bounds.width / 2.0);
    let y = amount.min(bounds.height / 2.0);
    Rect::new(
        bounds.x + x,
        bounds.y + y,
        (bounds.width - x * 2.0).max(0.0),
        (bounds.height - y * 2.0).max(0.0),
    )
}

/// List and menu rows share the interaction fill and text insets without
/// shrinking the layout or the hit area.
#[derive(Default)]
pub(super) struct RowState {
    pub disabled: bool,
    pub selected: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
}
impl RowState {
    pub fn paint(
        &self,
        scene: &mut Scene,
        bounds: Rect,
        clip: Rect,
        theme: Theme,
        motion: &mut timing::Motion,
        id: WidgetId,
    ) {
        if bounds.width <= 0. || bounds.height <= 0. {
            return;
        }
        let chrome = theme.chrome();
        let vertical = 1.0_f32.min(bounds.height * 0.1);
        let face = Rect::new(
            bounds.x,
            bounds.y + vertical,
            bounds.width,
            bounds.height - vertical * 2.,
        );
        let radius = 4.0_f32.min(face.height.min(face.width) * 0.5);
        let fill = if self.selected {
            theme.selection_fill(self.hovered, self.pressed)
        } else if self.pressed {
            chrome.subtle_pressed
        } else if self.hovered {
            chrome.subtle_hover
        } else {
            Color {
                a: 0.,
                ..chrome.subtle_hover
            }
        };
        let fill = motion.fill(id, fill, !self.disabled, self.pressed);
        if fill.a > 0. {
            editor_fill(scene, face, clip, radius, fill);
        }
        if self.focused {
            shape_border(
                scene,
                face,
                clip,
                radius,
                theme.metrics().border_width,
                theme.tokens().focus,
            );
        }
    }
}

pub(super) fn paint_flyout(scene: &mut Scene, bounds: Rect, viewport: Rect, theme: Theme) {
    let chrome = theme.chrome();
    let radius = theme
        .metrics()
        .surface_radius
        .min(bounds.width.min(bounds.height) * 0.5);
    scene.rounded_surface(
        bounds,
        viewport,
        radius,
        chrome.flyout_surface,
        theme.elevation(Elevation::Flyout),
    );
    shape_border(
        scene,
        bounds,
        viewport,
        radius,
        theme.metrics().border_width,
        chrome.flyout_border,
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FeedbackPart {
    Toast(NotificationSeverity),
    LoadingMask,
    LoadingCard,
    LoadingProgress,
    Step(WidgetId, usize),
    WizardMessage(WidgetId),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusMark {
    Good,
    Danger,
    Accent,
    Warning,
    Neutral,
}

pub(super) fn state_symbol(scene: &mut Scene, tone: StatusMark, b: Rect, clip: Rect, ink: Color) {
    match tone {
        StatusMark::Good | StatusMark::Danger | StatusMark::Neutral => {
            let symbol = match tone {
                StatusMark::Good => IconSymbol::Check,
                StatusMark::Danger => IconSymbol::Close,
                _ => IconSymbol::Remove,
            };
            crate::primitives::paint_icon(scene, symbol, b, clip, ink);
        }
        StatusMark::Accent | StatusMark::Warning => {
            let x = b.x + b.width * 0.5;
            let info = tone == StatusMark::Accent;
            let line = Rect::new(x - 1.25, b.y + if info { 8. } else { 3. }, 2.5, 9.);
            let dot = Rect::new(x - 1.5, b.y + if info { 3. } else { 14. }, 3., 3.);
            scene.rounded_fill(line, clip, 1.25, ink);
            scene.rounded_fill(dot, clip, 1.5, ink);
        }
    }
}

/// Shared face for the selection owner. The inner tile action is hit-testable
/// but contributes no second button surface.
pub(super) struct CollectionCard {
    pub state: ButtonVisualState,
    pub preview: bool,
    pub corner_mark: bool,
}
impl CollectionCard {
    pub fn paint(self, ui: &mut Controls, id: WidgetId, b: Rect, clip: Rect) {
        let Some(clip) = b.intersection(clip) else {
            return;
        };
        let theme = ui.theme;
        let t = theme.tokens();
        let chrome = theme.chrome();
        let s = self.state;
        let hc = theme.is_high_contrast();
        let preview = self.preview && s.enabled && !s.checked;
        let accent = if hc { t.text } else { t.focus };
        let radius = theme
            .metrics()
            .surface_radius
            .min(b.width.min(b.height) * 0.5);
        let base = if s.enabled {
            chrome.card_surface
        } else {
            t.surface
        };
        let fill = if s.checked && !hc {
            theme.selection_fill(s.hovered, s.pressed)
        } else {
            base
        };
        editor_fill(&mut ui.scene, b, clip, radius, fill);
        let overlay = if s.pressed {
            chrome.subtle_pressed
        } else if s.hovered || preview {
            chrome.subtle_hover
        } else {
            Color {
                a: 0.,
                ..chrome.subtle_hover
            }
        };
        let overlay = ui.motion.fill(id, overlay, s.enabled, s.pressed);
        if overlay.a > 0. && !hc && !s.checked {
            editor_fill(&mut ui.scene, b, clip, radius, overlay);
        }
        let edge = if s.checked || preview {
            accent
        } else if hc {
            t.text
        } else if s.hovered || s.pressed {
            chrome.control_bottom_border
        } else {
            chrome.surface_border
        };
        let width = if s.checked {
            2.
        } else {
            theme.metrics().border_width
        };
        shape_border(&mut ui.scene, b, clip, radius, width, edge);
        if s.focused {
            shape_border(
                &mut ui.scene,
                inset(b, 3.),
                clip,
                (radius - 3.).max(0.),
                1.5,
                t.text,
            );
        }
        // Only use a corner with enough reserved space next to a thumbnail.
        // Authored templates and compact samples keep the full content area.
        if (s.checked || preview) && self.corner_mark && b.width >= 100. && b.height >= 60. {
            let disc = Rect::new(b.x + b.width - 26., b.y + 8., 18., 18.);
            if s.checked {
                ui.scene.ellipse(disc, clip, None, accent);
                state_symbol(
                    &mut ui.scene,
                    StatusMark::Good,
                    disc,
                    clip,
                    Theme::on_fill(accent),
                );
            } else {
                crate::primitives::paint_icon(&mut ui.scene, IconSymbol::Eye, disc, clip, accent);
            }
        } else if s.checked || preview {
            let w = (b.width * 0.32).min(42.);
            let mark = Rect::new(b.x + (b.width - w) * 0.5, b.y + b.height - 4., w, 3.);
            ui.scene.rounded_fill(mark, clip, 1.5, accent);
        }
    }
}
