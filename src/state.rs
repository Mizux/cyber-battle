use bevy::prelude::*;

use crate::data::chapters::ChapterId;
use crate::data::support::SupportPair;
use crate::theme::palette;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    Title,
    Settings,
    Credits,
    PreBattle,
    Squad,
    ChangeUnit,
    ViewUnit,
    ScriptCutscene,
    DialogueCutscene,
    Battle,
    PostBattleScriptCutscene,
    PostBattleDialogueCutscene,
    SupportSelection,
    SupportDialogueCutscene,
}

#[derive(Resource, Debug, Clone)]
pub struct NavigationContext {
    pub return_stack: Vec<AppState>,
    pub selected_chapter: ChapterId,
    /// When opening `ChangeUnit`, the character index in `SaveData.characters` being replaced (None if adding).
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
    /// Incremented when returning to `Battle` via Try Again so `OnEnter(Battle)` restarts cleanly.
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

/// Fade-in / fade-out scene transition matching Godot's `LoadingScreen` (`playback_speed = 3.0` -> 0.333s each way).
#[derive(Resource, Default)]
pub struct SceneTransition {
    pub phase: TransitionPhase,
    pub target_state: Option<AppState>,
    pub timer: f32,
    pub restart_same_state: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransitionPhase {
    #[default]
    Idle,
    FadingIn,
    FadingOut,
}

pub const FADE_DURATION_SECONDS: f32 = 1.0 / 3.0;

impl SceneTransition {
    pub fn goto(&mut self, target: AppState) {
        self.target_state = Some(target);
        self.restart_same_state = false;
        if self.phase == TransitionPhase::Idle {
            self.phase = TransitionPhase::FadingIn;
            self.timer = 0.0;
        }
    }

    pub fn restart(&mut self, target: AppState) {
        self.target_state = Some(target);
        self.restart_same_state = true;
        if self.phase == TransitionPhase::Idle {
            self.phase = TransitionPhase::FadingIn;
            self.timer = 0.0;
        }
    }

    pub fn is_busy(&self) -> bool {
        self.phase != TransitionPhase::Idle
    }
}

#[derive(Component)]
struct TransitionOverlay;

pub struct SceneTransitionPlugin;

impl Plugin for SceneTransitionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NavigationContext>()
            .init_resource::<SceneTransition>()
            .add_systems(Startup, spawn_transition_overlay)
            .add_systems(Update, update_scene_transition);
    }
}

fn spawn_transition_overlay(mut commands: Commands) {
    commands.spawn((
        TransitionOverlay,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
        GlobalZIndex(1000),
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
}

fn update_scene_transition(
    time: Res<Time>,
    mut transition: ResMut<SceneTransition>,
    current_state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut nav: ResMut<NavigationContext>,
    mut overlay_q: Query<(&mut BackgroundColor, &mut Visibility), With<TransitionOverlay>>,
) {
    let Ok((mut bg, mut vis)) = overlay_q.single_mut() else {
        return;
    };

    match transition.phase {
        TransitionPhase::Idle => {
            *vis = Visibility::Hidden;
            bg.0 = palette::BLACK_TRANSPARENT;
        }
        TransitionPhase::FadingIn => {
            *vis = Visibility::Visible;
            transition.timer += time.delta_secs();
            let alpha = (transition.timer / FADE_DURATION_SECONDS).clamp(0.0, 1.0);
            bg.0 = Color::srgba(0.0, 0.0, 0.0, alpha);
            if transition.timer >= FADE_DURATION_SECONDS {
                if let Some(target) = transition.target_state.take() {
                    if transition.restart_same_state && *current_state.get() == target {
                        nav.battle_restart_requested = true;
                    } else {
                        next_state.set(target);
                    }
                }
                transition.phase = TransitionPhase::FadingOut;
                transition.timer = 0.0;
            }
        }
        TransitionPhase::FadingOut => {
            *vis = Visibility::Visible;
            transition.timer += time.delta_secs();
            let alpha = 1.0 - (transition.timer / FADE_DURATION_SECONDS).clamp(0.0, 1.0);
            bg.0 = Color::srgba(0.0, 0.0, 0.0, alpha);
            if transition.timer >= FADE_DURATION_SECONDS {
                transition.phase = TransitionPhase::Idle;
                transition.timer = 0.0;
                *vis = Visibility::Hidden;
                bg.0 = palette::BLACK_TRANSPARENT;
            }
        }
    }
}
