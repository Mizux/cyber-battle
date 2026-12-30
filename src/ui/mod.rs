pub mod cutscenes;
pub mod main_menu;
pub mod pre_battle;

use bevy::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((main_menu::plugin, pre_battle::plugin, cutscenes::plugin));
}
