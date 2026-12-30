//! Button activation bridging and themed hover/pressed/disabled visual styling.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::Activate;

use crate::{AppSystems, theme::palette};

pub(super) fn plugin(app: &mut App) {
    // Note: `bevy::ui_widgets::ButtonPlugin` is already included in `DefaultPlugins` (`UiWidgetsPlugins`).
    app.add_message::<UiButtonActivated>()
        .add_observer(forward_button_activate)
        .add_systems(Update, update_styled_buttons.in_set(AppSystems::Update));
}

/// Marker for interactive themed buttons (handles hover/press/disabled visual styling).
#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component)]
pub struct StyledButton {
    pub disabled: bool,
}

/// Buffered message emitted whenever any `bevy::ui_widgets::Button` is activated.
#[derive(Message, Debug, Clone, Copy)]
pub struct UiButtonActivated(pub Entity);

/// Global observer bridging Bevy 0.20 `ui_widgets::Activate` entity events to `UiButtonActivated`.
fn forward_button_activate(activate: On<Activate>, mut writer: MessageWriter<UiButtonActivated>) {
    writer.write(UiButtonActivated(activate.entity));
}

/// Keeps all `StyledButton` visuals synchronized with the Florentine24 theme states.
fn update_styled_buttons(
    mut btn_q: Query<(
        &StyledButton,
        &Hovered,
        Has<Pressed>,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&Children>,
    )>,
    mut text_q: Query<&mut TextColor>,
) {
    for (styled, hovered, pressed, mut bg, mut border, children) in &mut btn_q {
        if styled.disabled {
            bg.0 = palette::SCREEN_BG;
            *border = BorderColor::all(palette::DISABLED_BORDER);
            if let Some(ch) = children {
                for c in ch.iter() {
                    if let Ok(mut tc) = text_q.get_mut(c) {
                        tc.0 = palette::TEXT_DISABLED;
                    }
                }
            }
            continue;
        }

        *border = BorderColor::all(palette::BUTTON_BORDER);
        bg.0 = if pressed {
            palette::BUTTON_PRESSED_BG
        } else if hovered.get() {
            palette::BUTTON_HOVER_BG
        } else {
            palette::PANEL_BG
        };
        if let Some(ch) = children {
            for c in ch.iter() {
                if let Ok(mut tc) = text_q.get_mut(c) {
                    tc.0 = palette::TEXT_WHITE;
                }
            }
        }
    }
}
