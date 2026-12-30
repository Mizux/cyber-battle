//! Battle gameplay domain (board, combat state machine, AI, VFX, dissolve shader, and HUD).

pub mod ai;
pub mod combat;
pub mod dissolve;
pub mod grid;
pub mod hud;
pub mod input;
pub mod logic;
pub mod render;
pub mod state;
pub mod vfx;

use bevy::prelude::*;

use crate::{
    AppSystems, PausableSystems,
    assets::GameAssets,
    audio::MusicCommand,
    localization::Localization,
    save_data::SaveData,
    state::{AppState, NavigationContext},
};

/// Ordered battle update phases executed inside [`AppSystems::Update`] & [`PausableSystems`].
#[derive(SystemSet, Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub(super) enum BattleSystems {
    Restart,
    Input,
    Combat,
    Render,
    Dissolve,
    Vfx,
    Hud,
}

pub(super) fn plugin(app: &mut App) {
    app.configure_sets(
        Update,
        (
            BattleSystems::Restart,
            BattleSystems::Input,
            BattleSystems::Combat,
            BattleSystems::Render,
            BattleSystems::Dissolve,
            BattleSystems::Vfx,
            BattleSystems::Hud,
        )
            .chain()
            .in_set(AppSystems::Update)
            .in_set(PausableSystems)
            .run_if(in_state(AppState::Battle)),
    );

    app.add_systems(
        OnEnter(AppState::Battle),
        (combat::init_battle, hud::spawn_battle_hud),
    )
    .add_systems(OnExit(AppState::Battle), cleanup_battle_resources)
    .add_systems(Update, handle_battle_restart.in_set(BattleSystems::Restart));

    app.add_plugins((
        combat::plugin,
        dissolve::plugin,
        hud::plugin,
        input::plugin,
        render::plugin,
        vfx::plugin,
    ));
}

fn cleanup_battle_resources(mut commands: Commands) {
    commands.remove_resource::<state::BattleState>();
    commands.remove_resource::<hud::HudInspectTracker>();
}

/// Supports "Try Again" while staying in `AppState::Battle` by despawning battle entities and re-running init.
fn handle_battle_restart(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
    mut nav: ResMut<NavigationContext>,
    mut music_writer: MessageWriter<MusicCommand>,
    scoped_q: Query<Entity, With<DespawnOnExit<AppState>>>,
) {
    if !nav.battle_restart_requested {
        return;
    }
    nav.battle_restart_requested = false;
    for entity in &scoped_q {
        commands.entity(entity).despawn();
    }
    combat::init_battle_inner(
        &mut commands,
        &assets,
        &loc,
        &save_data,
        &mut nav,
        &mut music_writer,
    );
    hud::spawn_battle_hud_inner(&mut commands, &assets, &loc, &save_data);
}
