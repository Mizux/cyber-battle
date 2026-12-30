//! The screen state for main battle gameplay and pause toggling.

use bevy::{input::common_conditions::input_just_pressed, prelude::*};

use crate::{
    AppSystems, Pause,
    battle::{self, state::BattleState},
    menus::Menu,
    screens::{Screen, transition::SceneTransition},
    theme::palette,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        OnEnter(Screen::Gameplay),
        (battle::combat::init_battle, battle::hud::spawn_battle_hud),
    );
    app.add_systems(
        OnExit(Screen::Gameplay),
        (battle::cleanup_battle_resources, close_menu, unpause),
    );

    // Toggle pause on key press (matching `bevy_new_2d/src/screens/gameplay.rs`).
    app.add_systems(
        Update,
        (
            handle_gameplay_pause_key
                .in_set(AppSystems::RecordInput)
                .run_if(
                    in_state(Screen::Gameplay)
                        .and_then(in_state(Menu::None))
                        .and_then(
                            input_just_pressed(KeyCode::KeyP)
                                .or_else(input_just_pressed(KeyCode::Escape)),
                        ),
                ),
            close_menu.in_set(AppSystems::RecordInput).run_if(
                in_state(Screen::Gameplay)
                    .and_then(not(in_state(Menu::None)))
                    .and_then(input_just_pressed(KeyCode::KeyP)),
            ),
        ),
    );

    app.add_systems(
        OnEnter(Menu::None),
        unpause.run_if(in_state(Screen::Gameplay)),
    );
}

#[derive(Component)]
pub(crate) struct PauseOverlay;

fn handle_gameplay_pause_key(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    transition: Res<SceneTransition>,
    mut battle: Option<ResMut<BattleState>>,
    mut next_pause: ResMut<NextState<Pause>>,
    mut next_menu: ResMut<NextState<Menu>>,
) {
    if transition.is_busy() {
        return;
    }
    if let Some(battle) = battle.as_deref_mut() {
        if battle.is_battle_finished {
            return;
        }
        if battle.inspecting_unit.is_some() && keys.just_pressed(KeyCode::Escape) {
            battle.inspecting_unit = None;
            return;
        }
    }

    next_pause.set(Pause(true));
    commands.spawn((
        PauseOverlay,
        Name::new("PauseOverlay"),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        GlobalZIndex(100),
        BackgroundColor(palette::DIM_OVERLAY),
        DespawnOnExit(Pause(true)),
    ));
    next_menu.set(Menu::Pause);
}

fn unpause(mut next_pause: ResMut<NextState<Pause>>) {
    next_pause.set(Pause(false));
}

fn close_menu(mut next_menu: ResMut<NextState<Menu>>) {
    next_menu.set(Menu::None);
}
