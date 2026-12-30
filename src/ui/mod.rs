pub mod cutscenes;
pub mod main_menu;
pub mod pre_battle;

use bevy::prelude::*;

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            main_menu::MainMenuPlugin,
            pre_battle::PreBattlePlugin,
            cutscenes::CutscenePlugin,
        ));
    }
}
