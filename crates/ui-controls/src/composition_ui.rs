use crate::{ControlError, Controls};
use rust_desktop_ui_core::*;
pub(crate) fn error(e: impl ToString) -> ControlError {
    ControlError::Invalid(e.to_string())
}
pub(crate) fn cell(row: u16, col: u16) -> LayoutStyle {
    LayoutStyle {
        grid_row: GridPlacement {
            start: Some(row),
            span: 1,
        },
        grid_column: GridPlacement {
            start: Some(col),
            span: 1,
        },
        ..Default::default()
    }
}
pub(crate) fn toolbar(
    ui: &mut Controls,
    parent: WidgetId,
    row: u16,
    items: &[(&'static str, &'static str)],
) -> Result<Vec<(WidgetId, &'static str)>, ControlError> {
    let host = ui.transparent_panel(
        parent,
        LayoutStyle {
            kind: LayoutKind::Wrap(Axis::Horizontal),
            gap: 4.0,
            ..cell(row, 1)
        },
    )?;
    items
        .iter()
        .map(|(label, action)| {
            let measured = ui.measure_button_content(
                label,
                &crate::ButtonStyle::default(),
                None,
                crate::ButtonContentLayout::Leading,
                2048.0,
            )?;
            Ok((
                ui.button(
                    host,
                    *label,
                    None,
                    LayoutStyle {
                        width: Length::Px(measured.width.ceil() + 4.0),
                        height: Length::Px(measured.height.ceil().max(36.0)),
                        ..Default::default()
                    },
                )?,
                *action,
            ))
        })
        .collect()
}
pub(crate) fn frame(
    ui: &mut Controls,
    parent: WidgetId,
    style: LayoutStyle,
) -> Result<WidgetId, ControlError> {
    ui.panel(
        parent,
        LayoutStyle {
            kind: LayoutKind::Grid,
            grid_columns: vec![GridTrack::Fr(1.0)],
            grid_rows: vec![GridTrack::Auto, GridTrack::Fr(1.0), GridTrack::Auto],
            gap: 6.0,
            ..style
        },
    )
}
pub(crate) fn text(
    scene: &mut Scene,
    text: impl Into<String>,
    bounds: Rect,
    color: Color,
    size: f32,
) {
    scene.text(TextRun::new(text, bounds, color, size));
}

type DesignStrip = (WidgetId, Vec<(WidgetId, &'static str)>);

/// The report and dashboard hosts can append file actions to this same wrapping row.
pub(crate) fn design_strip(
    ui: &mut Controls,
    parent: WidgetId,
    items: &[(&'static str, &'static str)],
) -> Result<DesignStrip, ControlError> {
    use crate::{ButtonChrome, ButtonIcon, ButtonStyle, IconSymbol};
    ui.set_surface(parent, crate::SurfaceKind::Transparent)?;
    let strip = ui.panel(
        parent,
        LayoutStyle {
            kind: LayoutKind::Wrap(Axis::Horizontal),
            padding: Edges::all(5.),
            gap: 3.,
            ..cell(1, 1)
        },
    )?;
    ui.set_surface(strip, crate::SurfaceKind::Card)?;
    let mut actions = Vec::new();
    for &(label, key) in items {
        let chrome = match key {
            "preview" | "mode" | "settings_apply" => ButtonChrome::Primary,
            _ => ButtonChrome::Flat,
        };
        let icon = match key {
            "preview" => Some(IconSymbol::Eye),
            "mode" => Some(IconSymbol::Edit),
            "settings_apply" => Some(IconSymbol::Check),
            "add" => Some(IconSymbol::Add),
            "clear" => Some(IconSymbol::Filter),
            _ => None,
        }
        .map(ButtonIcon::new);
        let style = ButtonStyle {
            padding: Some(Edges::all(5.)),
            ..Default::default()
        };
        let size = ui.measure_button_content(
            label,
            &style,
            icon,
            crate::ButtonContentLayout::Leading,
            2048.,
        )?;
        let width = (size.width.ceil() + 2.).max(if matches!(key, "preview" | "mode") {
            126.
        } else {
            36.
        });
        let id = ui.button(
            strip,
            label,
            None,
            LayoutStyle {
                width: Length::Px(width),
                height: Length::Px(size.height.ceil().max(36.)),
                ..Default::default()
            },
        )?;
        ui.set_button_chrome(id, chrome)?;
        ui.set_button_style(id, style)?;
        if icon.is_some() {
            ui.set_button_icon(id, icon)?;
        }
        actions.push((id, key));
    }
    Ok((strip, actions))
}

pub(crate) fn show_part(ui: &mut Controls, id: WidgetId, show: bool) -> Result<(), ControlError> {
    let current = &ui
        .runtime
        .tree()
        .node(id)
        .ok_or_else(|| error("Missing composition part"))?
        .props;
    if current.visible != show || current.collapsed == show {
        let mut props = current.clone();
        props.visible = show;
        props.collapsed = !show;
        ui.runtime.apply(Mutation::SetProps { node: id, props })?;
    }
    Ok(())
}

pub(crate) fn caption(ui: &mut Controls, id: WidgetId, heading: bool) -> Result<(), ControlError> {
    use crate::{TextDisplaySettings, TextStyle, TextTone, TextTrimming};
    ui.set_text_style(
        id,
        TextStyle {
            font_size: Some(if heading { 16. } else { 13. }),
            font_weight: Some(if heading { 600 } else { 400 }),
            tone: if heading {
                TextTone::Primary
            } else {
                TextTone::Secondary
            },
            wrap: false,
            ..Default::default()
        },
    )?;
    ui.set_text_display(
        id,
        TextDisplaySettings {
            max_lines: Some(1),
            trimming: TextTrimming::CharacterEllipsis,
        },
    )
}
