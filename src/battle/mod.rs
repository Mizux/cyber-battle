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

use crate::assets::GameAssets;
use crate::audio::MusicCommand;
use crate::localization::Localization;
use crate::save_data::SaveData;
use crate::state::{AppState, NavigationContext};

pub struct BattlePlugin;

impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(dissolve::PortraitDissolvePlugin)
            .add_systems(
                OnEnter(AppState::Battle),
                (combat::init_battle, hud::spawn_battle_hud),
            )
            .add_systems(OnExit(AppState::Battle), cleanup_battle_resources)
            .add_systems(
                Update,
                (
                    handle_battle_restart,
                    input::handle_battle_input,
                    combat::step_battle_state_machine,
                    render::sync_unit_visuals,
                    render::draw_battle_overlays,
                    dissolve::update_portrait_dissolve_vfx,
                    vfx::update_vfx_systems,
                    vfx::emit_status_effect_particles,
                    hud::handle_battle_hud_actions,
                    hud::update_battle_hud_display,
                    hud::update_battle_reward_counters,
                )
                    .chain()
                    .run_if(in_state(AppState::Battle)),
            );
    }
}

fn cleanup_battle_resources(mut commands: Commands) {
    commands.remove_resource::<state::BattleState>();
    commands.remove_resource::<hud::HudInspectTracker>();
}

/// Supports "Try Again" while staying in `AppState::Battle` by despawning battle entities and re-running init.
#[allow(clippy::too_many_arguments)]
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
