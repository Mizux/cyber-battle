//! The game's main screen states, navigation context, and transitions between them.

pub mod cutscenes;
pub mod gameplay;
pub mod loading;
pub mod pre_battle;
pub mod squad;
pub mod title;
pub mod transition;

use bevy::prelude::*;

use crate::data::chapters::ChapterId;
use crate::data::support::SupportPair;

pub(super) fn plugin(app: &mut App) {
    app.init_state::<Screen>();
    app.init_resource::<NavigationContext>();

    app.add_plugins((
        transition::plugin,
        loading::plugin,
        title::plugin,
        pre_battle::plugin,
        squad::plugin,
        cutscenes::plugin,
        gameplay::plugin,
    ));
}

/// The game's main screen states.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    #[default]
    Loading,
    Title,
    PreBattle,
    Squad,
    ChangeUnit,
    ViewUnit,
    ScriptCutscene,
    DialogueCutscene,
    Gameplay,
    PostBattleScriptCutscene,
    PostBattleDialogueCutscene,
    SupportSelection,
    SupportDialogueCutscene,
}

#[derive(Resource, Debug, Clone)]
pub struct NavigationContext {
    pub return_stack: Vec<Screen>,
    pub selected_chapter: ChapterId,
    /// When opening `ChangeUnit`, the character index in `SaveData.characters` being replaced (`None` if adding).
    pub changing_character_index: Option<usize>,
    /// Slot index in `SaveData.active_units` before opening `ChangeUnit` (for highlight pulse).
    pub changed_slot_index: Option<usize>,
    /// Character index before change (to detect if a swap happened).
    pub changed_character_before: Option<usize>,
    /// Squad count before entering `ChangeUnit` (to highlight added unit).
    pub squad_count_before_change: usize,
    /// When opening `ViewUnit`, which character index in `SaveData.characters` is being viewed.
    pub viewing_character_index: Option<usize>,
    /// Support dialogue pair and level when entering `SupportDialogueCutscene`.
    pub selected_support: Option<(SupportPair, u32)>,
    /// Set when returning to `Gameplay` via Try Again so battle restarts cleanly in place.
    pub battle_restart_requested: bool,
}

impl Default for NavigationContext {
    fn default() -> Self {
        Self {
            return_stack: Vec::new(),
            selected_chapter: ChapterId::Tutorial,
            changing_character_index: None,
            changed_slot_index: None,
            changed_character_before: None,
            squad_count_before_change: 0,
            viewing_character_index: None,
            selected_support: None,
            battle_restart_requested: false,
        }
    }
}
