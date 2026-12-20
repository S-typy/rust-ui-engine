use crate::{
    ButtonAppearance, ButtonChrome, ButtonContentLayout, ButtonIcon, ButtonStyle, ControlError,
    Controls, IconSymbol, ScrollBarVisibility, ScrollSettings, ScrollViewer, SurfaceKind,
    TextStyle, TextTone,
};
use rust_desktop_ui_core::{
    Axis, Color, Edges, GridPlacement, GridTrack, LayoutKind, LayoutStyle, Length, Mutation, Point,
    Rect, Scene, TextRun, WidgetId,
};
use rust_desktop_ui_data::{DateValue, ScheduleLocal, TimeValue};
pub(super) fn error(e: impl std::fmt::Display) -> ControlError {
    ControlError::Invalid(e.to_string())
}
pub(super) fn size(width: f32, height: f32) -> LayoutStyle {
    LayoutStyle {
        width: Length::Px(width),
        height: Length::Px(height),
        ..Default::default()
    }
}
pub(super) fn position(bounds: Rect) -> LayoutStyle {
    LayoutStyle {
        offset: Point::new(bounds.x, bounds.y),
        ..size(bounds.width, bounds.height)
    }
}
pub(super) fn set_style(
    ui: &mut Controls,
    id: WidgetId,
    style: LayoutStyle,
) -> Result<bool, ControlError> {
    let old = &ui
        .runtime
        .tree()
        .node(id)
        .ok_or_else(|| error("planner control was removed"))?
        .props
        .style;
    if old == &style {
        return Ok(false);
    }
    ui.runtime
        .apply(Mutation::SetStyle { node: id, style })
        .map_err(ControlError::from)?;
    Ok(true)
}
pub(super) fn set_visible(
    ui: &mut Controls,
    id: WidgetId,
    visible: bool,
) -> Result<(), ControlError> {
    let mut props = ui
        .runtime
        .tree()
        .node(id)
        .ok_or_else(|| error("planner control was removed"))?
        .props
        .clone();
    if props.collapsed != visible {
        return Ok(());
    }
    props.collapsed = !visible;
    ui.runtime
        .apply(Mutation::SetProps { node: id, props })
        .map_err(ControlError::from)
}
pub(super) fn stack(ui: &mut Controls, parent: WidgetId) -> Result<WidgetId, ControlError> {
    ui.transparent_panel(
        parent,
        LayoutStyle {
            kind: LayoutKind::Wrap(Axis::Horizontal),
            width: Length::Percent(1.0),
            height: Length::Auto,
            gap: 4.0,
            ..Default::default()
        },
    )
}
/// Reserve chrome/editor rows before assigning the remaining space to the view.
pub(super) fn arrange_planner(
    ui: &mut Controls,
    container: WidgetId,
    rows: &[WidgetId],
    viewport_row: usize,
) -> Result<(), ControlError> {
    if let Some(&status) = rows.last() {
        ui.set_text_style(
            status,
            TextStyle {
                tone: TextTone::Secondary,
                ..Default::default()
            },
        )?;
    }
    let mut style = ui
        .runtime
        .tree()
        .node(container)
        .unwrap()
        .props
        .style
        .clone();
    style.kind = LayoutKind::Grid;
    style.grid_columns = vec![GridTrack::Fr(1.0)];
    style.grid_rows = (0..rows.len())
        .map(|i| {
            if i == viewport_row {
                GridTrack::Fr(1.0)
            } else {
                GridTrack::Auto
            }
        })
        .collect();
    set_style(ui, container, style)?;
    for (i, &id) in rows.iter().enumerate() {
        let mut style = ui.runtime.tree().node(id).unwrap().props.style.clone();
        style.grid_row = GridPlacement {
            start: Some(i as u16 + 1),
            span: 1,
        };
        style.grid_column = GridPlacement {
            start: Some(1),
            span: 1,
        };
        style.height = if i == viewport_row {
            Length::Percent(1.0)
        } else if i + 1 == rows.len() {
            // Status labels have no automatic intrinsic height. Preserve their
            // explicit line area when moving them into an Auto grid track.
            style.height
        } else {
            Length::Auto
        };
        set_style(ui, id, style)?;
    }
    Ok(())
}
pub(super) fn composing(ui: &Controls, editors: &[WidgetId]) -> bool {
    editors.iter().any(|&id| {
        ui.document(id)
            .is_some_and(|doc| doc.composition().is_some())
    })
}
pub(super) fn focus(ui: &mut Controls, id: WidgetId) -> Result<(), ControlError> {
    ui.perform_action(id, crate::SemanticAction::Focus, None)
}
pub(super) fn scroll(
    ui: &mut Controls,
    parent: WidgetId,
    height: f32,
) -> Result<ScrollViewer, ControlError> {
    let view = ui.scroll_view(
        parent,
        LayoutStyle {
            width: Length::Percent(1.0),
            height: Length::Px(height),
            ..Default::default()
        },
        height,
    )?;
    ui.configure_scroll_view(
        view.viewport,
        ScrollSettings {
            horizontal: ScrollBarVisibility::Auto,
            vertical: ScrollBarVisibility::Auto,
        },
    )?;
    set_style(
        ui,
        view.content,
        LayoutStyle {
            kind: LayoutKind::Overlay,
            width: Length::Px(800.0),
            height: Length::Px(height),
            ..Default::default()
        },
    )?;
    Ok(view)
}
pub(super) fn mix(a: Color, b: Color, f: f32) -> Color {
    let channel = |base: f32, ink: f32| base + (ink - base) * f;
    Color {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: 1.,
    }
}

pub(super) fn planner_group(
    ui: &mut Controls,
    parent: WidgetId,
    vertical: bool,
) -> Result<WidgetId, ControlError> {
    let group = ui.transparent_panel(
        parent,
        LayoutStyle {
            kind: if vertical {
                LayoutKind::Stack(Axis::Vertical)
            } else {
                LayoutKind::Wrap(Axis::Horizontal)
            },
            width: Length::Percent(1.),
            height: Length::Auto,
            padding: Edges::all(if vertical { 10. } else { 6. }),
            gap: if vertical { 8. } else { 4. },
            ..Default::default()
        },
    )?;
    ui.set_surface(group, SurfaceKind::Card)?;
    Ok(group)
}

pub(super) fn planner_button(
    ui: &mut Controls,
    id: WidgetId,
    label: &str,
    chrome: ButtonChrome,
    icon: Option<IconSymbol>,
) -> Result<(), ControlError> {
    let icon = icon.map(ButtonIcon::new);
    let style = ButtonStyle {
        padding: Some(Edges {
            left: 7.,
            right: 7.,
            top: 4.,
            bottom: 4.,
        }),
        ..Default::default()
    };
    let dim =
        ui.measure_button_content(label, &style, icon, ButtonContentLayout::Leading, 2048.)?;
    set_style(ui, id, size(dim.width.ceil() + 5., 34.))?;
    ui.set_button_style(id, style)?;
    ui.set_button_chrome(id, chrome)?;
    ui.set_button_icon(id, icon)
}

pub(super) fn field(
    ui: &mut Controls,
    row: WidgetId,
    caption: &str,
    description: &str,
    width: f32,
) -> Result<WidgetId, ControlError> {
    let column = ui.transparent_panel(
        row,
        LayoutStyle {
            kind: LayoutKind::Stack(Axis::Vertical),
            gap: 3.,
            ..size(width, 55.)
        },
    )?;
    let label = ui.label(column, caption, size(width, 20.))?;
    ui.set_text_style(
        label,
        TextStyle {
            font_size: Some(12.),
            tone: TextTone::Secondary,
            wrap: false,
            ..Default::default()
        },
    )?;
    ui.edit_box(column, description, "", size(width, 32.))
}

pub(super) fn line(
    ui: &mut Controls,
    scene: &mut Scene,
    text: &str,
    b: Rect,
    ink: Color,
    size: f32,
    weight: u16,
) -> Result<(), ControlError> {
    if b.width < 4. || b.height < 4. || text.is_empty() {
        return Ok(());
    }
    let mut run = TextRun::new(text, b, ink, size);
    run.wrap = false;
    run.weight = weight;
    run.clip = b;
    scene.text(ui.fit_scene_line(&run)?);
    Ok(())
}

pub(super) fn accent(
    ui: &mut Controls,
    id: WidgetId,
    ink: Color,
    selected: bool,
) -> Result<(), ControlError> {
    let t = ui.theme().tokens();
    let contrast = ui.theme().is_high_contrast();
    let appearance = |amount, edge| ButtonAppearance {
        background: Some(if contrast {
            t.surface
        } else {
            mix(t.surface, ink, amount)
        }),
        border: Some(if selected {
            t.focus
        } else if contrast {
            t.text
        } else {
            mix(t.surface, ink, edge)
        }),
        foreground: Some(t.text),
        ..Default::default()
    };
    ui.set_button_style(
        id,
        ButtonStyle {
            padding: Some(Edges::all(0.)),
            corner_radius: Some(5.),
            border_width: Some(if selected || contrast { 2. } else { 1. }),
            normal: appearance(if selected { 0.22 } else { 0.10 }, 0.40),
            hovered: appearance(0.18, 0.84),
            pressed: appearance(0.26, 1.),
            ..Default::default()
        },
    )
}
#[derive(Clone, Debug, PartialEq)]
pub struct PlannerCaption {
    pub bounds: Rect,
    pub text: String,
    pub heading: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PlannerRule {
    pub bounds: Rect,
}
pub(super) fn weekday(date: DateValue) -> &'static str {
    ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"][super::scheduler_model::monday_offset(date) as usize]
}
pub(super) fn day_text(date: DateValue) -> String {
    let month = [
        "янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
    ][usize::from(date.month() - 1)];
    format!("{}, {} {}", weekday(date), date.day(), month)
}
pub(super) fn local_text(value: ScheduleLocal) -> String {
    let d = value.date();
    let t = value.time();
    format!(
        "{:02}.{:02}.{:04} {:02}:{:02}:{:02}",
        d.day(),
        d.month(),
        d.year(),
        t.hour(),
        t.minute(),
        t.second()
    )
}
pub(super) fn parse_local(text: &str) -> Result<ScheduleLocal, ControlError> {
    let parts = text.split(['.', ' ', ':']).collect::<Vec<_>>();
    if parts.len() != 6 {
        return Err(error("Дата и время: ДД.ММ.ГГГГ ЧЧ:ММ:СС"));
    }
    let parse = |s: &str| s.parse::<u16>().map_err(error);
    let to_u8 = |s: &str| u8::try_from(parse(s)?).map_err(error);
    let date =
        DateValue::new(parse(parts[2])?, to_u8(parts[1])?, to_u8(parts[0])?).map_err(error)?;
    let time =
        TimeValue::new(to_u8(parts[3])?, to_u8(parts[4])?, to_u8(parts[5])?, 0).map_err(error)?;
    let value = ScheduleLocal::new(date, time).map_err(error)?;
    if local_text(value) != text {
        return Err(error("Дата и время: ДД.ММ.ГГГГ ЧЧ:ММ:СС"));
    }
    Ok(value)
}
pub(super) fn utc_zone() -> Result<rust_desktop_ui_data::ScheduleTimeZone, ControlError> {
    use rust_desktop_ui_data::{ScheduleInstant, ScheduleTimeZone, ScheduleUtcInterval};
    ScheduleTimeZone::new(
        "UTC",
        ScheduleUtcInterval::new(ScheduleInstant(-62135596800), ScheduleInstant(253402300799))
            .map_err(error)?,
        0,
        vec![],
    )
    .map_err(error)
}
pub(super) fn utc_text(value: rust_desktop_ui_data::ScheduleInstant) -> String {
    utc_zone()
        .and_then(|z| z.to_local(value).map_err(error))
        .map(local_text)
        .unwrap_or_else(|_| format!("UTC {}", value.0))
}
pub(super) fn parse_utc(text: &str) -> Result<rust_desktop_ui_data::ScheduleInstant, ControlError> {
    utc_zone()?
        .resolve(parse_local(text)?, Default::default())
        .map_err(error)?
        .ok_or_else(|| error("UTC interval cannot be skipped"))
}
