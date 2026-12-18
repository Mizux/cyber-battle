pub mod common;
pub mod cutscenes;
pub mod main_menu;
pub mod pre_battle;

use bevy::prelude::*;

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        // Note: `bevy::ui_widgets::ButtonPlugin` is already included in `DefaultPlugins` (`UiWidgetsPlugins`).
        app.add_message::<common::UiButtonActivated>()
            .add_observer(common::forward_button_activate)
            .add_systems(Update, common::update_styled_buttons)
            .add_plugins((
                main_menu::MainMenuPlugin,
                pre_battle::PreBattlePlugin,
                cutscenes::CutscenePlugin,
            ));
    }
}
