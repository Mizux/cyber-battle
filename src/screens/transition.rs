//! Fade-in / fade-out screen transition overlay matching Godot's `LoadingScreen`.

use bevy::prelude::*;

use crate::{
    AppSystems,
    screens::{NavigationContext, Screen},
    theme::palette,
};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<SceneTransition>()
        .add_systems(Startup, spawn_transition_overlay)
        .add_systems(Update, update_scene_transition.in_set(AppSystems::Update));
}

/// Fade-in / fade-out scene transition (`playback_speed = 3.0` -> 0.333s each way).
#[derive(Resource, Default)]
pub struct SceneTransition {
    pub phase: TransitionPhase,
    pub target_state: Option<Screen>,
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
    pub fn goto(&mut self, target: Screen) {
        self.target_state = Some(target);
        self.restart_same_state = false;
        if self.phase == TransitionPhase::Idle {
            self.phase = TransitionPhase::FadingIn;
            self.timer = 0.0;
        }
    }

    pub fn restart(&mut self, target: Screen) {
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
    current_state: Res<State<Screen>>,
    mut next_state: ResMut<NextState<Screen>>,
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
