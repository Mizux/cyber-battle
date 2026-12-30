use std::collections::{HashMap, VecDeque};

use bevy::prelude::*;
use rand::Rng;

use crate::assets::GameAssets;
use crate::audio::{MusicCommand, PlaySfxEvent};
use crate::data::battle::Faction;
use crate::data::chapters::{EnemyArchetype, get_battle_def};
use crate::data::skills::{SkillEffectKind, SkillId, SkillType, SummonEnemyKind, get_skill_def};
use crate::data::stats::calculate_damage;
use crate::data::status_effects::StatusEffectType;
use crate::localization::Localization;
use crate::save_data::{MIN_SQUAD_SIZE, SaveData};
use crate::screens::NavigationContext;

use super::BattleSystems;

use super::ai::{EnemyAiState, EnemyDecision, decide_enemy_action, decide_move_after_skill};
use super::dissolve::{
    PortraitDissolveSpawner, clamp_dissolve_duration, spawn_death_portrait_dissolve,
};
use super::grid::{
    BattleGrid, UnitId, board_local_to_world, cell_to_board_local, cell_to_world,
    unit_visual_offset_world,
};
use super::logic::{
    UnitData, apply_skill_to_unit, filter_cells, find_aoe_target_cells,
    find_chain_preview_endpoints, find_pincers, inflict_status_effect_type, populate_chains,
    push_unit_from_cell,
};
use super::render::{spawn_battle_board_visuals, spawn_unit_entity, weapon_hit_sfx};
use super::state::*;
use super::vfx::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        step_battle_state_machine.in_set(BattleSystems::Combat),
    );
}

/// Initializes a brand-new battle when entering `Screen::Gameplay` (or restarting via Try Again).
pub fn init_battle(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
    mut nav: ResMut<NavigationContext>,
    mut music_writer: MessageWriter<MusicCommand>,
) {
    init_battle_inner(
        &mut commands,
        &assets,
        &loc,
        &save_data,
        &mut nav,
        &mut music_writer,
    );
}

pub fn init_battle_inner(
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    save_data: &SaveData,
    nav: &mut NavigationContext,
    music_writer: &mut MessageWriter<MusicCommand>,
) {
    nav.battle_restart_requested = false;
    let chapter_id = nav.selected_chapter;
    let battle_def = get_battle_def(chapter_id);
    let total_waves = battle_def.phases.len();

    spawn_battle_board_visuals(commands, assets);

    let mut state = BattleState {
        chapter_id,
        battle_def: battle_def.clone(),
        grid: BattleGrid::new(),
        units: HashMap::new(),
        ai_states: HashMap::new(),
        player_unit_ids: Vec::new(),
        current_wave_enemy_ids: Vec::new(),
        next_unit_id: 1,
        current_wave: 0,
        total_waves,
        current_turn: TurnOwner::None,
        phase: BattlePhase::PlayerIdle,
        drag_mode: save_data.drag_mode,
        allow_diagonal_movement: save_data.allow_diagonal_movement,
        dissolve_animation_enabled: save_data.dissolve_animation_enabled,
        unit_dissolve_duration: clamp_dissolve_duration(save_data.unit_dissolve_duration),
        boss_dissolve_duration: clamp_dissolve_duration(save_data.boss_dissolve_duration),
        player_turn_count: 0,
        total_drag_time_seconds: 0.0,
        money_earned: 0,
        exp_earned: 0,
        chests_earned: 0,
        drag_bar_percent: 100.0,
        drag_bar_resetting: false,
        drag_bar_reset_elapsed: 0.0,
        drag_bar_reset_from: 100.0,
        pincer_queue: VecDeque::new(),
        active_pincer: None,
        complete_chains: Vec::new(),
        buff_skills: VecDeque::new(),
        attack_skills: VecDeque::new(),
        heal_skills: VecDeque::new(),
        enemy_queue: VecDeque::new(),
        completed_enemy_pincers: Vec::new(),
        possible_chained_units: Vec::new(),
        preview_lines: Vec::new(),
        trail_points: Vec::new(),
        trail_is_player: true,
        trail_fade_timer: 0.0,
        inspecting_unit: None,
        inspect_tab: 0,
        hovered_unit: None,
        last_click_unit: None,
        banner_text: String::new(),
        banner_alpha: 0.0,
        banner_target_alpha: 0.0,
        status_icon_timer: 0.0,
        status_icon_indices: HashMap::new(),
        delayed_highlights: HashMap::new(),
        tutorial_phase4_prompt_visible: false,
        is_battle_finished: false,
    };

    // Spawn player units (initially invisible alpha = 0 until wave 1 enemies finish appearing)
    let count = battle_def
        .player_units_count
        .min(save_data.active_units.len())
        .min(battle_def.player_spawn_cells.len());

    for i in 0..count {
        let char_idx = save_data.active_units[i];
        let Some(owned) = save_data.characters.get(char_idx) else {
            continue;
        };
        let level = if battle_def.fixed_player_units_level > 0 {
            battle_def.fixed_player_units_level
        } else {
            owned.level
        };
        let cell = battle_def.player_spawn_cells[i];
        let uid = state.alloc_unit_id();
        let mut unit = UnitData::new_player(uid, owned.character_id, level, cell);
        let entity = spawn_unit_entity(commands, assets, loc, &unit, 0.0, false);
        unit.entity = Some(entity);
        state.grid.set_unit(cell, Some(uid));
        state.units.insert(uid, unit);
        state.player_unit_ids.push(uid);
    }

    // Load Wave 1
    load_next_enemy_wave(&mut state, commands, assets, loc, true);

    commands.insert_resource(state);

    // Start battle theme (`Unlocated_Hell.mp3`, volume_db = 1.0)
    music_writer.write(MusicCommand::Play {
        source: assets.music_battle.clone(),
        volume_db: 1.0,
    });
}

fn load_next_enemy_wave(
    state: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    is_first_wave: bool,
) {
    let wave_idx = state.current_wave;
    if wave_idx >= state.total_waves {
        state.phase = BattlePhase::Victory;
        state.is_battle_finished = true;
        return;
    }

    let specs = state.battle_def.phases[wave_idx].clone();
    state.current_wave += 1;
    state.current_wave_enemy_ids.clear();

    let mut spawned_ids = Vec::new();
    for spec in specs {
        let uid = state.alloc_unit_id();
        let ai_spec = spec.archetype.ai_spec();
        let mut enemy = UnitData::new_enemy(
            uid,
            spec.archetype,
            spec.level,
            spec.cell,
            spec.turn_counter,
            &ai_spec,
        );

        // Push any existing unit out of target cell(s) (exact port of `Board._assign_unit_to_cell`)
        if enemy.is_2x2() {
            for area_c in BattleGrid::cells_in_2x2_area(spec.cell) {
                if state.grid.unit_at(area_c).is_some()
                    && let Some((pushed_id, dest)) =
                        push_unit_from_cell(&mut state.grid, &mut state.units, spec.cell, area_c)
                    && let Some(u) = state.units.get_mut(&pushed_id)
                {
                    u.board_pos = cell_to_board_local(dest);
                }
                state.grid.set_unit(area_c, Some(uid));
            }
        } else {
            if state.grid.unit_at(spec.cell).is_some()
                && let Some((pushed_id, dest)) =
                    push_unit_from_cell(&mut state.grid, &mut state.units, spec.cell, spec.cell)
                && let Some(u) = state.units.get_mut(&pushed_id)
            {
                u.board_pos = cell_to_board_local(dest);
            }
            state.grid.set_unit(spec.cell, Some(uid));
        }

        let entity = spawn_unit_entity(commands, assets, loc, &enemy, 0.0, false);
        enemy.entity = Some(entity);
        state.units.insert(uid, enemy);
        state.ai_states.insert(uid, EnemyAiState::new(ai_spec));
        state.current_wave_enemy_ids.push(uid);
        spawned_ids.push(uid);
    }

    state.banner_text = format!(
        "{} {}/{}",
        loc.tr("BATTLE"),
        state.current_wave,
        state.total_waves
    );
    state.banner_target_alpha = 1.0;

    // Reset tutorial lock flags when changing waves
    state.tutorial_phase4_prompt_visible = false;
    for &pid in &state.player_unit_ids {
        if let Some(u) = state.units.get_mut(&pid) {
            u.selection_disabled_by_tutorial = false;
        }
    }

    state.phase = BattlePhase::EnemyWaveAppear {
        stage: WaveAppearStage::InitialDelay,
        enemy_ids: spawned_ids,
        revealed_count: 0,
        timer: 0.5,
        is_first_wave,
    };
}

/// Drives the main battle turn & animation state machine.
pub fn step_battle_state_machine(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    mut battle: ResMut<BattleState>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut music_writer: MessageWriter<MusicCommand>,
    mut dissolve_spawner: PortraitDissolveSpawner,
    mut anim_q: Query<&mut UnitVisualAnim>,
) {
    let dt = time.delta_secs();

    // Update enemy phase banner fade (0.5s linear)
    let fade_rate = 1.0 / 0.5;
    if battle.banner_alpha < battle.banner_target_alpha {
        battle.banner_alpha =
            (battle.banner_alpha + dt * fade_rate).min(battle.banner_target_alpha);
    } else if battle.banner_alpha > battle.banner_target_alpha {
        battle.banner_alpha =
            (battle.banner_alpha - dt * fade_rate).max(battle.banner_target_alpha);
    }

    // Update drag bar smooth reset tween (0.5s linear)
    if battle.drag_bar_resetting {
        battle.drag_bar_reset_elapsed += dt;
        let t = (battle.drag_bar_reset_elapsed / 0.5).clamp(0.0, 1.0);
        battle.drag_bar_percent =
            battle.drag_bar_reset_from + (100.0 - battle.drag_bar_reset_from) * t;
        if t >= 1.0 {
            battle.drag_bar_resetting = false;
            battle.drag_bar_percent = 100.0;
        }
    }

    // Pause battle progression while inspecting a unit
    if battle.inspecting_unit.is_some() {
        return;
    }

    let phase = battle.phase.clone();
    let mut rng = rand::rng();

    match phase {
        BattlePhase::EnemyWaveAppear {
            stage,
            enemy_ids,
            revealed_count,
            mut timer,
            is_first_wave,
        } => {
            timer -= dt;
            if timer > 0.0 {
                battle.phase = BattlePhase::EnemyWaveAppear {
                    stage,
                    enemy_ids,
                    revealed_count,
                    timer,
                    is_first_wave,
                };
                return;
            }
            match stage {
                WaveAppearStage::InitialDelay => {
                    if enemy_ids.is_empty() {
                        battle.banner_target_alpha = 0.0;
                        if is_first_wave {
                            battle.phase = BattlePhase::PlayerAppear { timer: 0.0 };
                        } else {
                            battle.phase = BattlePhase::PlayerTurnStart { same_cell: false };
                        }
                    } else {
                        reveal_enemy(enemy_ids[0], &battle, &assets, &mut anim_q, &mut sfx_writer);
                        battle.phase = BattlePhase::EnemyWaveAppear {
                            stage: WaveAppearStage::StaggerReveal,
                            enemy_ids,
                            revealed_count: 1,
                            timer: 0.3,
                            is_first_wave,
                        };
                    }
                }
                WaveAppearStage::StaggerReveal => {
                    if revealed_count < enemy_ids.len() {
                        reveal_enemy(
                            enemy_ids[revealed_count],
                            &battle,
                            &assets,
                            &mut anim_q,
                            &mut sfx_writer,
                        );
                        battle.phase = BattlePhase::EnemyWaveAppear {
                            stage: WaveAppearStage::StaggerReveal,
                            enemy_ids,
                            revealed_count: revealed_count + 1,
                            timer: 0.3,
                            is_first_wave,
                        };
                    } else {
                        battle.phase = BattlePhase::EnemyWaveAppear {
                            stage: WaveAppearStage::PostRevealPause,
                            enemy_ids,
                            revealed_count,
                            timer: 0.5,
                            is_first_wave,
                        };
                    }
                }
                WaveAppearStage::PostRevealPause => {
                    for &eid in &enemy_ids {
                        if let Some(ent) = battle.units.get(&eid).and_then(|u| u.entity)
                            && let Ok(mut anim) = anim_q.get_mut(ent)
                        {
                            anim.name_hiding = true;
                        }
                    }
                    battle.banner_target_alpha = 0.0;
                    if is_first_wave {
                        battle.phase = BattlePhase::PlayerAppear { timer: 0.0 };
                    } else {
                        battle.phase = BattlePhase::PlayerTurnStart { same_cell: false };
                    }
                }
            }
        }

        BattlePhase::PlayerAppear { mut timer } => {
            timer += dt;
            let alpha = (timer / 0.5).clamp(0.0, 1.0);
            for &pid in &battle.player_unit_ids {
                if let Some(ent) = battle.units.get(&pid).and_then(|u| u.entity)
                    && let Ok(mut anim) = anim_q.get_mut(ent)
                {
                    anim.alpha = alpha;
                }
            }
            if timer >= 0.5 {
                // Start Turn 0 enemy turn (only enemies with turn_counter == 0 act)
                battle.current_turn = TurnOwner::Enemy;
                battle.enemy_queue.clear();
                battle.completed_enemy_pincers.clear();
                let wave_enemies = battle.current_wave_enemy_ids.clone();
                for eid in wave_enemies {
                    let BattleState {
                        units,
                        ai_states,
                        enemy_queue,
                        ..
                    } = &mut *battle;
                    if let Some(u) = units.get(&eid)
                        && u.is_alive()
                        && u.turn_counter == 0
                    {
                        if let Some(ai) = ai_states.get_mut(&eid) {
                            ai.pick_next_action(u, &mut rng);
                        }
                        enemy_queue.push_back(eid);
                    }
                }
                if battle.enemy_queue.is_empty() {
                    battle.phase = BattlePhase::PlayerTurnStart { same_cell: false };
                } else {
                    battle.phase = BattlePhase::EnemyTurnNext;
                }
            } else {
                battle.phase = BattlePhase::PlayerAppear { timer };
            }
        }

        BattlePhase::PlayerTurnStart { same_cell } => {
            battle.current_turn = TurnOwner::Player;
            battle.pincer_queue.clear();
            battle.active_pincer = None;

            let alive_players = battle.alive_units_of(Faction::Player);
            let alive_enemies = battle.alive_units_of(Faction::Enemy);

            if alive_players.len() < MIN_SQUAD_SIZE {
                battle.phase = BattlePhase::Defeat;
                battle.is_battle_finished = true;
                battle.tutorial_phase4_prompt_visible = false;
                music_writer.write(MusicCommand::Stop);
                return;
            }

            if alive_enemies.is_empty() {
                if battle.current_wave < battle.total_waves {
                    load_next_enemy_wave(&mut battle, &mut commands, &assets, &loc, false);
                } else {
                    battle.phase = BattlePhase::Victory;
                    battle.is_battle_finished = true;
                    battle.tutorial_phase4_prompt_visible = false;
                }
                return;
            }

            // Reset enemy turn counters that reached 0
            let wave_enemies = battle.current_wave_enemy_ids.clone();
            for eid in wave_enemies {
                if let Some(u) = battle.units.get_mut(&eid) {
                    u.reset_turn_counter(&mut rng);
                }
            }

            // Reset drag timer bar smoothly
            battle.drag_bar_resetting = true;
            battle.drag_bar_reset_elapsed = 0.0;
            battle.drag_bar_reset_from = battle.drag_bar_percent;

            let any_can_act = alive_players
                .iter()
                .any(|id| battle.units.get(id).is_some_and(|u| u.can_act()));

            if !same_cell {
                battle.player_turn_count += 1;
            }

            // Tutorial Phase 4 special rule: disable all player units except index 0 and show swap prompt
            if battle.battle_def.is_tutorial && battle.current_wave == 4 {
                battle.tutorial_phase4_prompt_visible = true;
                let pids = battle.player_unit_ids.clone();
                for (idx, pid) in pids.into_iter().enumerate() {
                    if let Some(u) = battle.units.get_mut(&pid) {
                        u.selection_disabled_by_tutorial = idx >= 1;
                    }
                }
            } else {
                battle.tutorial_phase4_prompt_visible = false;
                let pids = battle.player_unit_ids.clone();
                for pid in pids {
                    if let Some(u) = battle.units.get_mut(&pid) {
                        u.selection_disabled_by_tutorial = false;
                    }
                }
            }

            if any_can_act {
                battle.phase = BattlePhase::PlayerIdle;
            } else {
                battle.phase = BattlePhase::PlayerSkipWait { timer: 1.0 };
            }
        }

        BattlePhase::PlayerSkipWait { mut timer } => {
            timer -= dt;
            if timer <= 0.0 {
                battle.phase = BattlePhase::EnemyTurnStart;
            } else {
                battle.phase = BattlePhase::PlayerSkipWait { timer };
            }
        }

        BattlePhase::PlayerIdle | BattlePhase::PlayerDragging { .. } => {
            // Handled in `battle::input`
        }

        BattlePhase::PlayerSnapping {
            unit,
            has_exited_cell,
            start_pos,
            target_pos,
            mut elapsed,
            duration,
        } => {
            elapsed += dt;
            let t = if duration <= 0.001 {
                1.0
            } else {
                (elapsed / duration).clamp(0.0, 1.0)
            };
            let eased = 0.5 - 0.5 * (t * std::f32::consts::PI).cos();
            let pos = start_pos.lerp(target_pos, eased);
            if let Some(u) = battle.units.get_mut(&unit) {
                u.board_pos = pos;
            }
            if t >= 1.0 {
                sfx_writer.write(PlaySfxEvent::with_db(assets.sfx_ceramic_place.clone(), 6.0));
                battle.preview_lines.clear();
                battle.possible_chained_units.clear();

                let next = if has_exited_cell {
                    PostDeadNext::FindPincers { active_unit: unit }
                } else {
                    PostDeadNext::StartPlayerTurn { same_cell: true }
                };
                start_dead_check(&mut battle, next);
            } else {
                battle.phase = BattlePhase::PlayerSnapping {
                    unit,
                    has_exited_cell,
                    start_pos,
                    target_pos,
                    elapsed,
                    duration,
                };
            }
        }

        BattlePhase::DeadCheck {
            mut queue,
            mut stagger_timer,
            mut wait_finish_timer,
            next,
        } => {
            if !queue.is_empty() {
                wait_finish_timer = (wait_finish_timer - dt).max(0.0);
                stagger_timer -= dt;
                if stagger_timer <= 0.0 {
                    if let Some(dead_id) = queue.pop_front() {
                        let death_wait = trigger_unit_death(
                            dead_id,
                            &mut battle,
                            &mut commands,
                            &assets,
                            &mut dissolve_spawner,
                            &mut anim_q,
                            &mut sfx_writer,
                        );
                        wait_finish_timer = wait_finish_timer.max(death_wait);
                    }
                    stagger_timer = 0.5;
                }
                battle.phase = BattlePhase::DeadCheck {
                    queue,
                    stagger_timer,
                    wait_finish_timer,
                    next,
                };
            } else if wait_finish_timer > 0.0 {
                wait_finish_timer -= dt;
                if wait_finish_timer <= 0.0 {
                    // Despawn finished dead unit entities
                    let to_despawn: Vec<(UnitId, Entity)> = battle
                        .units
                        .iter()
                        .filter_map(|(&id, u)| {
                            if u.death_animation_started && !u.removed_from_play {
                                u.entity.map(|e| (id, e))
                            } else {
                                None
                            }
                        })
                        .collect();
                    for (uid, ent) in to_despawn {
                        commands.entity(ent).despawn();
                        if let Some(u) = battle.units.get_mut(&uid) {
                            u.removed_from_play = true;
                            u.entity = None;
                        }
                    }
                    advance_after_dead_check(&mut battle, *next, &mut rng);
                } else {
                    battle.phase = BattlePhase::DeadCheck {
                        queue,
                        stagger_timer,
                        wait_finish_timer,
                        next,
                    };
                }
            } else {
                advance_after_dead_check(&mut battle, *next, &mut rng);
            }
        }

        BattlePhase::PincerNext => {
            while let Some(mut pincer) = battle.pincer_queue.pop_front() {
                populate_chains(&battle.grid, &battle.units, &mut pincer);
                if !pincer.is_valid(&battle.units) {
                    continue;
                }

                // Enemy turn: sync partner enemy turn counter & remove partner from enemy queue
                if battle.current_turn == TurnOwner::Enemy {
                    for &pu in &pincer.pincering_units {
                        let has_pincer = battle
                            .ai_states
                            .get(&pu)
                            .is_some_and(|ai| ai.has_pincer_action());
                        if has_pincer {
                            if let Some(u) = battle.units.get_mut(&pu)
                                && u.turn_counter != 0
                            {
                                u.turn_counter = 0;
                            }
                            battle.enemy_queue.retain(|&q| q != pu);
                        }
                    }
                }

                // Spawn pincer highlight & chain preview lines
                let is_player = battle
                    .units
                    .get(&pincer.pincering_units[0])
                    .is_some_and(|u| u.is_player());
                let psize = pincer.size(&battle.units);
                spawn_pincer_highlight(
                    &mut commands,
                    &assets,
                    pincer.orientation,
                    psize,
                    pincer.start_cell,
                    pincer.end_cell,
                    is_player,
                );

                battle.preview_lines.clear();
                if is_player {
                    let mut lines = Vec::new();
                    for &pu in &pincer.pincering_units {
                        if let Some(u) = battle.units.get(&pu) {
                            let ends = find_chain_preview_endpoints(
                                &battle.grid,
                                &battle.units,
                                pu,
                                u.cell,
                            );
                            for end in ends {
                                lines.push((u.cell, end));
                            }
                        }
                    }
                    battle.preview_lines = lines;
                }

                battle.complete_chains = pincer.complete_chains();
                battle.active_pincer = Some(pincer);
                battle.buff_skills.clear();
                battle.attack_skills.clear();
                battle.heal_skills.clear();
                battle.phase = BattlePhase::PincerHighlightWait { timer: 0.3 };
                return;
            }

            // No more pincers in queue
            battle.active_pincer = None;
            battle.preview_lines.clear();
            battle.possible_chained_units.clear();
            if battle.current_turn == TurnOwner::Player {
                battle.phase = BattlePhase::EnemyTurnStart;
            } else {
                battle.phase = BattlePhase::EnemyTurnNext;
            }
        }

        BattlePhase::PincerHighlightWait { mut timer } => {
            timer -= dt;
            if timer > 0.0 {
                battle.phase = BattlePhase::PincerHighlightWait { timer };
                return;
            }

            if battle.current_turn == TurnOwner::Player {
                let unit_queue: VecDeque<UnitId> = battle
                    .active_pincer
                    .as_ref()
                    .map(|p| p.queued_skill_units().into_iter().collect())
                    .unwrap_or_default();
                battle.phase = BattlePhase::SkillActivation {
                    unit_queue,
                    timer: 0.0,
                    waiting_end: false,
                    any_activated: false,
                    z_counter: 0,
                };
            } else {
                battle.phase = BattlePhase::SkillQueue {
                    kind: SkillPhaseKind::Buff,
                };
            }
        }

        BattlePhase::SkillActivation {
            mut unit_queue,
            mut timer,
            waiting_end,
            mut any_activated,
            mut z_counter,
        } => {
            timer -= dt;
            if timer > 0.0 {
                battle.phase = BattlePhase::SkillActivation {
                    unit_queue,
                    timer,
                    waiting_end,
                    any_activated,
                    z_counter,
                };
                return;
            }

            if waiting_end {
                battle.phase = BattlePhase::SkillQueue {
                    kind: SkillPhaseKind::Buff,
                };
                return;
            }

            // Activate next unit that actually rolls >= 1 skill
            loop {
                let Some(uid) = unit_queue.pop_front() else {
                    let end_wait = if any_activated { 1.0 } else { 0.3 };
                    battle.phase = BattlePhase::SkillActivation {
                        unit_queue,
                        timer: end_wait,
                        waiting_end: true,
                        any_activated,
                        z_counter,
                    };
                    return;
                };

                let Some(unit) = battle.units.get(&uid).cloned() else {
                    continue;
                };
                let activated = unit.activate_skills(&mut rng);
                if activated.is_empty() {
                    continue;
                }

                any_activated = true;
                let mut lines = Vec::new();
                for skill_id in &activated {
                    let sk = get_skill_def(*skill_id);
                    lines.push(sk.format_label(&loc, false, false));
                    match sk.skill_type {
                        SkillType::Attack | SkillType::Debuff => {
                            battle.attack_skills.push_back((uid, *skill_id));
                        }
                        SkillType::Heal | SkillType::CureAilment => {
                            battle.heal_skills.push_back((uid, *skill_id));
                        }
                        SkillType::Buff => {
                            battle.buff_skills.push_back((uid, *skill_id));
                        }
                        SkillType::Counter => {}
                    }
                }

                let world_pos = cell_to_world(unit.cell) + unit_visual_offset_world(unit.is_2x2());
                spawn_skill_popup(
                    &mut commands,
                    &assets,
                    world_pos,
                    lines,
                    unit.is_player(),
                    z_counter as f32,
                );
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_casino_place10.clone()));
                if !battle.possible_chained_units.contains(&uid) {
                    battle.possible_chained_units.push(uid);
                }
                z_counter += 1;

                battle.phase = BattlePhase::SkillActivation {
                    unit_queue,
                    timer: 0.25,
                    waiting_end: false,
                    any_activated,
                    z_counter,
                };
                return;
            }
        }

        BattlePhase::SkillQueue { kind } => {
            let next_entry = match kind {
                SkillPhaseKind::Buff => battle.buff_skills.pop_front(),
                SkillPhaseKind::Attack => battle.attack_skills.pop_front(),
                SkillPhaseKind::Heal => battle.heal_skills.pop_front(),
            };

            if let Some((caster_id, skill_id)) = next_entry {
                battle.possible_chained_units.retain(|&u| u != caster_id);
                let Some(caster) = battle.units.get(&caster_id).cloned() else {
                    battle.phase = BattlePhase::SkillQueue { kind };
                    return;
                };
                let skill = get_skill_def(skill_id);
                let pincered = battle
                    .active_pincer
                    .as_ref()
                    .map(|p| p.pincered_units.clone())
                    .unwrap_or_default();
                let chain = battle.find_chain_for(caster_id);
                let allies = battle.alive_units_of(caster.faction);
                let enemies = battle.alive_units_of(if caster.faction == Faction::Player {
                    Faction::Enemy
                } else {
                    Faction::Player
                });

                let target_cells = find_aoe_target_cells(
                    &caster,
                    caster.cell,
                    skill,
                    &battle.grid,
                    &battle.units,
                    &pincered,
                    &chain,
                    &allies,
                    &enemies,
                    true,
                    &mut rng,
                );

                begin_skill_execution(
                    &mut battle,
                    &mut commands,
                    &assets,
                    &mut sfx_writer,
                    PendingSkillUse {
                        caster: caster_id,
                        skill_id,
                        target_cells,
                        from_pincer: true,
                    },
                    SkillExecNext::ContinueQueue(kind),
                );
            } else {
                match kind {
                    SkillPhaseKind::Buff => {
                        let queue = build_basic_attack_queue(&battle);
                        battle.phase = BattlePhase::BasicAttackPhase { queue, timer: 0.0 };
                    }
                    SkillPhaseKind::Attack => {
                        let next = if battle.current_turn == TurnOwner::Player {
                            PostDeadNext::StartHealPhase
                        } else {
                            PostDeadNext::PincerNext
                        };
                        start_dead_check(&mut battle, next);
                    }
                    SkillPhaseKind::Heal => {
                        battle.phase = BattlePhase::PincerNext;
                    }
                }
            }
        }

        BattlePhase::BasicAttackPhase {
            mut queue,
            mut timer,
        } => {
            timer -= dt;
            if timer > 0.0 {
                battle.phase = BattlePhase::BasicAttackPhase { queue, timer };
                return;
            }

            if let Some(attack) = queue.pop_front() {
                if let Some(attacker) = battle.units.get(&attack.pincering_unit).cloned() {
                    let (sfx, db) = weapon_hit_sfx(&assets, attacker.current_stats.weapon_type);
                    sfx_writer.write(PlaySfxEvent::with_db(sfx, db));

                    for tid in attack.targeted_units {
                        let Some(target_snapshot) = battle.units.get(&tid).cloned() else {
                            continue;
                        };
                        if target_snapshot.is_dead() {
                            continue;
                        }
                        let base_dmg = calculate_damage(
                            &attacker.current_stats,
                            &target_snapshot.current_stats,
                            1.0,
                            attacker.current_stats.weapon_type,
                            attacker.current_stats.attribute,
                        );
                        let dmg = (base_dmg as f32 * rng.random_range(0.9..=1.1)) as i32;

                        let world = cell_to_world(target_snapshot.cell)
                            + unit_visual_offset_world(target_snapshot.is_2x2());
                        spawn_attack_hit_vfx(&mut commands, &assets, world);
                        spawn_damage_number(&mut commands, &assets, world, dmg);

                        if let Some(t_mut) = battle.units.get_mut(&tid) {
                            t_mut.apply_damage(dmg);
                            t_mut.on_attacked();
                            if dmg > 0
                                && let Some(ent) = t_mut.entity
                                && let Ok(mut anim) = anim_q.get_mut(ent)
                            {
                                anim.shake_timer = 0.3;
                            }
                        }
                    }
                }
                battle.phase = BattlePhase::BasicAttackPhase { queue, timer: 0.25 };
            } else {
                battle.phase = BattlePhase::SkillQueue {
                    kind: SkillPhaseKind::Attack,
                };
            }
        }

        BattlePhase::SkillExecuting {
            pending,
            stage,
            next,
        } => {
            step_skill_execution(
                &mut battle,
                &mut commands,
                &assets,
                &loc,
                &mut anim_q,
                &mut sfx_writer,
                &mut rng,
                dt,
                pending,
                stage,
                next,
            );
        }

        BattlePhase::EnemyTurnStart => {
            battle.current_turn = TurnOwner::Enemy;
            battle.enemy_queue.clear();
            battle.completed_enemy_pincers.clear();
            battle.preview_lines.clear();
            battle.possible_chained_units.clear();

            let alive_enemies = battle.alive_units_of(Faction::Enemy);
            if alive_enemies.is_empty() {
                battle.phase = BattlePhase::PlayerTurnStart { same_cell: false };
                return;
            }

            for eid in alive_enemies {
                let BattleState {
                    units,
                    ai_states,
                    enemy_queue,
                    ..
                } = &mut *battle;
                if let Some(u) = units.get(&eid)
                    && let Some(ai) = ai_states.get_mut(&eid)
                {
                    ai.pick_next_action(u, &mut rng);
                }
                enemy_queue.push_back(eid);
            }
            battle.phase = BattlePhase::EnemyTurnNext;
        }

        BattlePhase::EnemyTurnNext => {
            let Some(enemy_id) = battle.enemy_queue.pop_front() else {
                battle.phase = BattlePhase::StatusEffectPhase {
                    type_index: 0,
                    checking_players: false,
                    wait_timer: 0.0,
                };
                return;
            };

            let Some(enemy_snapshot) = battle.units.get(&enemy_id).cloned() else {
                return;
            };
            if !enemy_snapshot.can_act() {
                return;
            }

            // Decrement turn counter
            let new_tc = if enemy_snapshot.turn_counter > 0 {
                let tc = enemy_snapshot.turn_counter - 1;
                if let Some(u) = battle.units.get_mut(&enemy_id) {
                    u.turn_counter = tc;
                }
                tc
            } else {
                0
            };

            if new_tc > 0 {
                // Can't act yet this turn
                return;
            }

            let allies_alive = battle.alive_units_of(Faction::Enemy);
            let enemies_alive = battle.alive_units_of(Faction::Player);
            let allies_queue: Vec<UnitId> = battle.enemy_queue.iter().copied().collect();

            let decision = {
                let BattleState {
                    grid,
                    units,
                    ai_states,
                    ..
                } = &mut *battle;
                decide_enemy_action(
                    enemy_id,
                    grid,
                    units,
                    ai_states,
                    &allies_alive,
                    &enemies_alive,
                    &allies_queue,
                    &mut rng,
                )
            };

            match decision {
                EnemyDecision::Wait => {
                    start_dead_check(
                        &mut battle,
                        PostDeadNext::EnemyActionDone {
                            enemy: enemy_id,
                            used_skill: false,
                        },
                    );
                }
                EnemyDecision::Move { path, coordinate } => {
                    if let Some((ally_id, start_c, end_c, pincered_cells)) = coordinate {
                        let is_2x2 = battle.units.get(&ally_id).is_some_and(|u| u.is_2x2());
                        if let Some(ai) = battle.ai_states.get_mut(&ally_id) {
                            ai.set_coordinated_pincer(start_c, end_c, pincered_cells, is_2x2);
                        }
                    }
                    start_enemy_movement(
                        &mut battle,
                        &assets,
                        &mut sfx_writer,
                        enemy_id,
                        path,
                        EnemyMoveAfter::ActionDone,
                    );
                }
                EnemyDecision::UseSkill {
                    skill,
                    target_cells,
                    path,
                    move_after,
                } => {
                    if path.len() > 1 {
                        start_enemy_movement(
                            &mut battle,
                            &assets,
                            &mut sfx_writer,
                            enemy_id,
                            path,
                            EnemyMoveAfter::CastSkill {
                                skill,
                                target_cells,
                                move_after,
                            },
                        );
                    } else {
                        trigger_enemy_skill_or_delay(
                            &mut battle,
                            &mut commands,
                            &assets,
                            &loc,
                            &mut sfx_writer,
                            enemy_id,
                            skill,
                            target_cells,
                            move_after,
                        );
                    }
                }
                EnemyDecision::TriggerDelayedSkill {
                    skill,
                    target_cells,
                } => {
                    if let Some(u) = battle.units.get_mut(&enemy_id) {
                        u.has_active_delayed_skill = false;
                        u.delayed_skill = None;
                    }
                    battle.delayed_highlights.remove(&enemy_id);
                    trigger_enemy_skill_or_delay(
                        &mut battle,
                        &mut commands,
                        &assets,
                        &loc,
                        &mut sfx_writer,
                        enemy_id,
                        skill,
                        target_cells,
                        false,
                    );
                }
            }
        }

        BattlePhase::EnemyMoving {
            enemy,
            mut path,
            from_pos,
            to_pos,
            mut elapsed,
            duration,
            after,
        } => {
            elapsed += dt;
            let t = if duration <= 0.001 {
                1.0
            } else {
                (elapsed / duration).clamp(0.0, 1.0)
            };
            let pos = from_pos.lerp(to_pos, t);
            if let Some(u) = battle.units.get_mut(&enemy) {
                u.board_pos = pos;
            }
            if t < 1.0 {
                battle.phase = BattlePhase::EnemyMoving {
                    enemy,
                    path,
                    from_pos,
                    to_pos,
                    elapsed,
                    duration,
                    after,
                };
                return;
            }

            // Reached waypoint; advance to next cell in path
            if let Some(next_cell) = path.pop_front() {
                move_unit_step_on_grid(
                    &mut battle,
                    &assets,
                    &mut anim_q,
                    &mut sfx_writer,
                    enemy,
                    next_cell,
                );
                let next_pos = cell_to_board_local(next_cell);
                battle.trail_points.push(next_pos);
                if battle.trail_points.len() > 24 {
                    battle.trail_points.remove(0);
                }
                let seg_dur = (to_pos.distance(next_pos) / ENEMY_MOVE_VELOCITY).max(0.05);
                battle.phase = BattlePhase::EnemyMoving {
                    enemy,
                    path,
                    from_pos: to_pos,
                    to_pos: next_pos,
                    elapsed: 0.0,
                    duration: seg_dur,
                    after,
                };
            } else {
                sfx_writer.write(PlaySfxEvent::with_db(assets.sfx_ceramic_place.clone(), 6.0));
                match after {
                    EnemyMoveAfter::ActionDone => {
                        start_dead_check(
                            &mut battle,
                            PostDeadNext::EnemyActionDone {
                                enemy,
                                used_skill: false,
                            },
                        );
                    }
                    EnemyMoveAfter::CastSkill {
                        skill,
                        target_cells,
                        move_after,
                    } => {
                        trigger_enemy_skill_or_delay(
                            &mut battle,
                            &mut commands,
                            &assets,
                            &loc,
                            &mut sfx_writer,
                            enemy,
                            skill,
                            target_cells,
                            move_after,
                        );
                    }
                    EnemyMoveAfter::MoveAfterSkillDone => {
                        start_dead_check(
                            &mut battle,
                            PostDeadNext::EnemyActionDone {
                                enemy,
                                used_skill: true,
                            },
                        );
                    }
                }
            }
        }

        BattlePhase::EnemySkillBannerWait {
            enemy,
            skill,
            target_cells,
            move_after,
            is_delayed_charge,
            mut timer,
        } => {
            timer -= dt;
            if timer > 0.0 {
                battle.phase = BattlePhase::EnemySkillBannerWait {
                    enemy,
                    skill,
                    target_cells,
                    move_after,
                    is_delayed_charge,
                    timer,
                };
                return;
            }

            if is_delayed_charge {
                battle.phase = BattlePhase::EnemyTurnNext;
            } else {
                let caster_faction = battle
                    .units
                    .get(&enemy)
                    .map(|u| u.faction)
                    .unwrap_or(Faction::Enemy);
                let filtered = filter_cells(
                    caster_faction,
                    get_skill_def(skill),
                    &target_cells,
                    &battle.grid,
                    &battle.units,
                );
                begin_skill_execution(
                    &mut battle,
                    &mut commands,
                    &assets,
                    &mut sfx_writer,
                    PendingSkillUse {
                        caster: enemy,
                        skill_id: skill,
                        target_cells: filtered,
                        from_pincer: false,
                    },
                    SkillExecNext::EnemySkillDone { enemy, move_after },
                );
            }
        }

        BattlePhase::StatusEffectPhase {
            type_index,
            checking_players,
            mut wait_timer,
        } => {
            if wait_timer > 0.0 {
                wait_timer -= dt;
                battle.phase = BattlePhase::StatusEffectPhase {
                    type_index,
                    checking_players,
                    wait_timer,
                };
                return;
            }

            let order = status_effect_types_order();
            if type_index >= order.len() {
                start_dead_check(
                    &mut battle,
                    PostDeadNext::StartPlayerTurn { same_cell: false },
                );
                return;
            }

            let eff_type = order[type_index];
            let target_ids = if checking_players {
                battle.alive_units_of(Faction::Player)
            } else {
                battle.alive_units_of(Faction::Enemy)
            };

            let affected: Vec<UnitId> = target_ids
                .into_iter()
                .filter(|id| {
                    battle
                        .units
                        .get(id)
                        .is_some_and(|u| u.has_status_effect(eff_type))
                })
                .collect();

            let mut delay = 0.0;
            if !affected.is_empty() {
                for uid in affected {
                    let Some(u_mut) = battle.units.get_mut(&uid) else {
                        continue;
                    };
                    let (dmg, _) = inflict_status_effect_type(u_mut, eff_type, &mut rng);
                    if dmg != 0 {
                        let world =
                            cell_to_world(u_mut.cell) + unit_visual_offset_world(u_mut.is_2x2());
                        spawn_damage_number(&mut commands, &assets, world, dmg);
                        if dmg > 0
                            && let Some(ent) = u_mut.entity
                            && let Ok(mut anim) = anim_q.get_mut(ent)
                        {
                            anim.shake_timer = 0.3;
                        }
                    }
                }
                match eff_type {
                    StatusEffectType::Poison | StatusEffectType::Burn => {
                        sfx_writer.write(PlaySfxEvent::new(assets.sfx_spell_1.clone()));
                    }
                    StatusEffectType::Regenerate => {
                        sfx_writer.write(PlaySfxEvent::new(assets.sfx_bells.clone()));
                    }
                    _ => {}
                }
                if eff_type.has_turn_delay() {
                    delay = 1.0;
                }
            }

            let (next_idx, next_players) = if !checking_players {
                (type_index, true)
            } else {
                (type_index + 1, false)
            };

            battle.phase = BattlePhase::StatusEffectPhase {
                type_index: next_idx,
                checking_players: next_players,
                wait_timer: delay,
            };
        }

        BattlePhase::Victory | BattlePhase::Defeat => {}
    }
}

fn reveal_enemy(
    eid: UnitId,
    battle: &BattleState,
    assets: &GameAssets,
    anim_q: &mut Query<&mut UnitVisualAnim>,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
) {
    if let Some(ent) = battle.units.get(&eid).and_then(|u| u.entity)
        && let Ok(mut anim) = anim_q.get_mut(ent)
    {
        anim.appear_timer = Some(0.0);
    }
    sfx_writer.write(PlaySfxEvent::with_db(
        assets.sfx_ceramic_drag_3.clone(),
        8.0,
    ));
}

pub fn start_dead_check(battle: &mut BattleState, next: PostDeadNext) {
    let mut dead_queue = VecDeque::new();
    for &id in battle
        .player_unit_ids
        .iter()
        .chain(battle.current_wave_enemy_ids.iter())
    {
        if let Some(u) = battle.units.get(&id)
            && (u.is_dead() || u.is_escaped)
            && !u.removed_from_play
            && !u.death_animation_started
        {
            dead_queue.push_back(id);
        }
    }
    battle.phase = BattlePhase::DeadCheck {
        queue: dead_queue,
        stagger_timer: 0.0,
        wait_finish_timer: 0.0,
        next: Box::new(next),
    };
}

fn trigger_unit_death(
    uid: UnitId,
    battle: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    dissolve_spawner: &mut PortraitDissolveSpawner,
    anim_q: &mut Query<&mut UnitVisualAnim>,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
) -> f32 {
    battle.grid.clear_unit_everywhere(uid);
    battle.delayed_highlights.remove(&uid);

    let dissolve_enabled = battle.dissolve_animation_enabled;
    let unit_dissolve_dur = battle.unit_dissolve_duration;
    let boss_dissolve_dur = battle.boss_dissolve_duration;

    let Some(u) = battle.units.get_mut(&uid) else {
        return 0.0;
    };
    u.death_animation_started = true;
    let is_2x2 = u.is_2x2();
    let world = cell_to_world(u.cell) + unit_visual_offset_world(is_2x2);
    let character_id = u.character_id;
    let is_player = u.is_player();
    let is_escaped = u.is_escaped;
    let ent = u.entity;

    if is_escaped {
        if let Some(e) = ent
            && let Ok(mut anim) = anim_q.get_mut(e)
        {
            anim.disappear_timer = Some(0.0);
        }
        1.2
    } else {
        if let Some(e) = ent
            && let Ok(mut anim) = anim_q.get_mut(e)
        {
            anim.death_timer = Some(0.0);
        }
        spawn_death_burst(commands, assets, world);
        let sfx = if is_player {
            assets.sfx_youkai_death.clone()
        } else {
            assets.sfx_pot_break_2.clone()
        };
        sfx_writer.write(PlaySfxEvent::with_db(sfx, 3.0));

        if dissolve_enabled {
            let duration = clamp_dissolve_duration(if is_2x2 {
                boss_dissolve_dur
            } else {
                unit_dissolve_dur
            });
            spawn_death_portrait_dissolve(
                commands,
                assets,
                dissolve_spawner,
                character_id,
                world,
                is_player,
                is_2x2,
                duration,
            );
            duration
        } else {
            1.2
        }
    }
}

fn advance_after_dead_check(battle: &mut BattleState, next: PostDeadNext, rng: &mut impl Rng) {
    match next {
        PostDeadNext::StartPlayerTurn { same_cell } => {
            battle.phase = BattlePhase::PlayerTurnStart { same_cell };
        }
        PostDeadNext::FindPincers { active_unit } => {
            let mut pincers = find_pincers(&battle.grid, &battle.units, active_unit);
            if battle.current_turn == TurnOwner::Enemy {
                let tc_zero = battle
                    .units
                    .get(&active_unit)
                    .is_some_and(|u| u.turn_counter == 0);
                pincers.retain(|p| {
                    tc_zero
                        && p.pincering_units.contains(&active_unit)
                        && !battle
                            .completed_enemy_pincers
                            .iter()
                            .any(|prev| prev.has_same_pincering_pair(p))
                });
                battle
                    .completed_enemy_pincers
                    .extend(pincers.iter().cloned());
            }
            battle.pincer_queue = pincers.into_iter().collect();
            battle.phase = BattlePhase::PincerNext;
        }
        PostDeadNext::StartHealPhase => {
            battle.phase = BattlePhase::SkillQueue {
                kind: SkillPhaseKind::Heal,
            };
        }
        PostDeadNext::PincerNext => {
            battle.phase = BattlePhase::PincerNext;
        }
        PostDeadNext::EnemyAfterSkill { enemy, move_after } => {
            if move_after && battle.units.get(&enemy).is_some_and(|u| u.is_alive()) {
                let enemies_alive = battle.alive_units_of(Faction::Player);
                let path = decide_move_after_skill(
                    enemy,
                    &battle.grid,
                    &battle.units,
                    &battle.ai_states,
                    &enemies_alive,
                    rng,
                );
                if path.len() > 1 {
                    let mut p = VecDeque::from(path);
                    let start_c = p.pop_front().unwrap();
                    let next_c = p.pop_front().unwrap();
                    let from_pos = cell_to_board_local(start_c);
                    let to_pos = cell_to_board_local(next_c);
                    // Wait: defer grid step until arriving? Actually move step immediately on depart
                    let dur = (from_pos.distance(to_pos) / ENEMY_MOVE_VELOCITY).max(0.05);
                    p.push_front(next_c);
                    battle.phase = BattlePhase::EnemyMoving {
                        enemy,
                        path: p,
                        from_pos,
                        to_pos: from_pos,
                        elapsed: dur,
                        duration: dur,
                        after: EnemyMoveAfter::MoveAfterSkillDone,
                    };
                    return;
                }
            }
            battle.phase = BattlePhase::EnemyTurnNext;
        }
        PostDeadNext::EnemyActionDone { enemy, used_skill } => {
            if !used_skill && battle.units.get(&enemy).is_some_and(|u| u.is_alive()) {
                advance_after_dead_check(
                    battle,
                    PostDeadNext::FindPincers { active_unit: enemy },
                    rng,
                );
            } else {
                battle.phase = BattlePhase::EnemyTurnNext;
            }
        }
    }
}

fn build_basic_attack_queue(battle: &BattleState) -> VecDeque<QueuedBasicAttack> {
    let mut queue = VecDeque::new();
    let Some(pincer) = &battle.active_pincer else {
        return queue;
    };
    let alive_targets: Vec<UnitId> = pincer
        .pincered_units
        .iter()
        .copied()
        .filter(|id| battle.units.get(id).is_some_and(|u| u.is_alive()))
        .collect();

    for &pu in &pincer.pincering_units {
        queue.push_back(QueuedBasicAttack {
            pincering_unit: pu,
            targeted_units: alive_targets.clone(),
        });
        if battle.units.get(&pu).is_some_and(|u| u.is_player())
            && let Some(levels) = pincer.chain_families.get(&pu)
        {
            for level in levels {
                for &_chained in level {
                    queue.push_back(QueuedBasicAttack {
                        pincering_unit: pu,
                        targeted_units: alive_targets.clone(),
                    });
                }
            }
        }
    }
    queue
}

fn begin_skill_execution(
    battle: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    pending: PendingSkillUse,
    next: SkillExecNext,
) {
    if pending.target_cells.is_empty() {
        finish_skill_execution(battle, next);
        return;
    }

    let skill = get_skill_def(pending.skill_id);
    let Some(caster) = battle.units.get(&pending.caster).cloned() else {
        finish_skill_execution(battle, next);
        return;
    };

    // Play SkillSound
    let (sfx, db) = match skill.effect_kind {
        SkillEffectKind::Chomp => (Some(assets.sfx_chomp.clone()), -4.0),
        SkillEffectKind::Shooting => (Some(assets.sfx_gun_hit.clone()), 6.0),
        SkillEffectKind::SimpleHit => (Some(assets.sfx_sword_hit.clone()), 0.0),
        SkillEffectKind::SimpleSpear => (Some(assets.sfx_spear_hit.clone()), -2.0),
        SkillEffectKind::Sweep => (Some(assets.sfx_wind_whoosh.clone()), 12.0),
        SkillEffectKind::HealMissile | SkillEffectKind::AntidoteMissile => {
            (Some(assets.sfx_magic_heal.clone()), 0.0)
        }
        SkillEffectKind::EmptyStatic | SkillEffectKind::None => (None, 0.0),
    };
    if let Some(s) = sfx {
        sfx_writer.write(PlaySfxEvent::with_db(s, db));
    }

    let caster_world = cell_to_world(caster.cell) + unit_visual_offset_world(caster.is_2x2());

    let (is_missile, hit_trigger_time, total_duration) = match skill.effect_kind {
        SkillEffectKind::Chomp => {
            for &tc in &pending.target_cells {
                let world = skill_target_world_pos(battle, skill.is_targeted_individually(), tc);
                spawn_static_skill_vfx(commands, assets, SkillEffectKind::Chomp, world);
            }
            (false, 5.0 / 16.0, 13.0 / 16.0)
        }
        SkillEffectKind::Shooting => {
            for &tc in &pending.target_cells {
                let world = skill_target_world_pos(battle, skill.is_targeted_individually(), tc);
                spawn_static_skill_vfx(commands, assets, SkillEffectKind::Shooting, world);
            }
            (false, 0.0, 6.0 / 12.0)
        }
        SkillEffectKind::SimpleHit | SkillEffectKind::SimpleSpear => {
            for &tc in &pending.target_cells {
                let world = skill_target_world_pos(battle, skill.is_targeted_individually(), tc);
                spawn_static_skill_vfx(commands, assets, skill.effect_kind, world);
            }
            (false, 0.0, 6.0 / 12.0)
        }
        SkillEffectKind::Sweep => {
            for &tc in &pending.target_cells {
                let world = skill_target_world_pos(battle, skill.is_targeted_individually(), tc);
                spawn_static_skill_vfx(commands, assets, SkillEffectKind::Sweep, world);
            }
            (false, 0.0, 8.0 / 16.0)
        }
        SkillEffectKind::HealMissile | SkillEffectKind::AntidoteMissile => {
            let is_antidote = skill.effect_kind == SkillEffectKind::AntidoteMissile;
            for &tc in &pending.target_cells {
                let target_is_self = battle.grid.unit_at(tc) == Some(pending.caster);
                if !target_is_self {
                    let target_world =
                        skill_target_world_pos(battle, skill.is_targeted_individually(), tc);
                    spawn_particle_arc(commands, assets, caster_world, target_world, is_antidote);
                }
            }
            (true, 0.2, 0.22)
        }
        SkillEffectKind::EmptyStatic | SkillEffectKind::None => (false, 0.0, 0.05),
    };

    battle.phase = BattlePhase::SkillExecuting {
        pending,
        stage: SkillExecStage::WaitingHitOrArc {
            timer: 0.0,
            hit_applied: false,
            hit_trigger_time,
            total_duration,
            absorbed_damage: 0,
            is_missile,
        },
        next,
    };
}

fn skill_target_world_pos(battle: &BattleState, individual: bool, cell: IVec2) -> Vec2 {
    if individual
        && let Some(uid) = battle.grid.unit_at(cell)
        && let Some(u) = battle.units.get(&uid)
    {
        return cell_to_world(u.cell) + unit_visual_offset_world(u.is_2x2());
    }
    cell_to_world(cell)
}

fn step_skill_execution(
    battle: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    anim_q: &mut Query<&mut UnitVisualAnim>,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    rng: &mut impl Rng,
    dt: f32,
    pending: PendingSkillUse,
    stage: SkillExecStage,
    next: SkillExecNext,
) {
    let skill = get_skill_def(pending.skill_id);
    match stage {
        SkillExecStage::WaitingHitOrArc {
            mut timer,
            mut hit_applied,
            hit_trigger_time,
            total_duration,
            mut absorbed_damage,
            is_missile,
        } => {
            timer += dt;
            if !hit_applied && timer >= hit_trigger_time {
                hit_applied = true;
                let Some(caster_snapshot) = battle.units.get(&pending.caster).cloned() else {
                    finish_skill_execution(battle, next);
                    return;
                };
                let mut affected_units = Vec::new();
                let is_antidote = skill.effect_kind == SkillEffectKind::AntidoteMissile;

                for &tc in &pending.target_cells {
                    let target_world =
                        skill_target_world_pos(battle, skill.is_targeted_individually(), tc);
                    if is_missile {
                        spawn_heal_burst(commands, assets, target_world, is_antidote);
                    }

                    if let Some(target_id) = battle.grid.unit_at(tc)
                        && !affected_units.contains(&target_id)
                    {
                        affected_units.push(target_id);
                        if let Some(target_mut) = battle.units.get_mut(&target_id) {
                            let res = apply_skill_to_unit(
                                &caster_snapshot.current_stats,
                                target_mut,
                                skill,
                                rng,
                            );
                            absorbed_damage += res.absorbed_damage;
                            if res.damage_dealt != 0 {
                                let w = cell_to_world(target_mut.cell)
                                    + unit_visual_offset_world(target_mut.is_2x2());
                                spawn_damage_number(commands, assets, w, res.damage_dealt);
                                if res.damage_dealt > 0
                                    && let Some(ent) = target_mut.entity
                                    && let Ok(mut anim) = anim_q.get_mut(ent)
                                {
                                    anim.shake_timer = 0.3;
                                }
                            }
                            if skill.is_healing() {
                                let w = cell_to_world(target_mut.cell)
                                    + unit_visual_offset_world(target_mut.is_2x2());
                                spawn_heal_burst(commands, assets, w, false);
                                sfx_writer.write(PlaySfxEvent::new(assets.sfx_magic_heal.clone()));
                            }
                        }

                        if skill.is_pusher
                            && let Some((pushed_id, dest)) = push_unit_from_cell(
                                &mut battle.grid,
                                &mut battle.units,
                                caster_snapshot.cell,
                                tc,
                            )
                        {
                            let from = battle
                                .units
                                .get(&pushed_id)
                                .map(|u| u.board_pos)
                                .unwrap_or_else(|| cell_to_board_local(tc));
                            let to = cell_to_board_local(dest);
                            if let Some(ent) = battle.units.get(&pushed_id).and_then(|u| u.entity)
                                && let Ok(mut anim) = anim_q.get_mut(ent)
                            {
                                anim.start_move_tween(from, to, PLAYER_SWAP_VELOCITY, true);
                            }
                            activate_cell_trap(
                                battle, commands, assets, sfx_writer, dest, pushed_id,
                            );
                        }
                    }

                    // Summon enemy if skill has summon
                    if let Some(SummonEnemyKind::HaniwaOrbling) = skill.summon_enemy {
                        if let Some((pushed_id, dest)) = push_unit_from_cell(
                            &mut battle.grid,
                            &mut battle.units,
                            caster_snapshot.cell,
                            tc,
                        ) {
                            let from = cell_to_board_local(tc);
                            let to = cell_to_board_local(dest);
                            if let Some(ent) = battle.units.get(&pushed_id).and_then(|u| u.entity)
                                && let Ok(mut anim) = anim_q.get_mut(ent)
                            {
                                anim.start_move_tween(from, to, PLAYER_SWAP_VELOCITY, true);
                            }
                        }
                        if battle.grid.unit_at(tc).is_none() {
                            let new_id = battle.alloc_unit_id();
                            let ai_spec = EnemyArchetype::HaniwaOrbling.ai_spec();
                            let mut summoned = UnitData::new_enemy(
                                new_id,
                                EnemyArchetype::HaniwaOrbling,
                                10,
                                tc,
                                1,
                                &ai_spec,
                            );
                            let ent =
                                spawn_unit_entity(commands, assets, loc, &summoned, 0.0, true);
                            summoned.entity = Some(ent);
                            battle.grid.set_unit(tc, Some(new_id));
                            battle.units.insert(new_id, summoned);
                            battle.ai_states.insert(new_id, EnemyAiState::new(ai_spec));
                            battle.current_wave_enemy_ids.push(new_id);
                        }
                    }

                    // Escape skill
                    if skill.is_escape
                        && let Some(tid) = battle.grid.unit_at(tc)
                        && let Some(u) = battle.units.get_mut(&tid)
                    {
                        u.current_stats.health = 0;
                        u.is_escaped = true;
                    }
                }
            }

            if timer >= total_duration {
                if absorbed_damage > 0 {
                    battle.phase = BattlePhase::SkillExecuting {
                        pending,
                        stage: SkillExecStage::AbsorbDelay {
                            timer: 0.5,
                            absorbed_damage,
                        },
                        next,
                    };
                } else {
                    battle.phase = BattlePhase::SkillExecuting {
                        pending,
                        stage: SkillExecStage::PostDelay { timer: 0.2 },
                        next,
                    };
                }
            } else {
                battle.phase = BattlePhase::SkillExecuting {
                    pending,
                    stage: SkillExecStage::WaitingHitOrArc {
                        timer,
                        hit_applied,
                        hit_trigger_time,
                        total_duration,
                        absorbed_damage,
                        is_missile,
                    },
                    next,
                };
            }
        }
        SkillExecStage::AbsorbDelay {
            mut timer,
            absorbed_damage,
        } => {
            timer -= dt;
            if timer <= 0.0 {
                let heal = absorbed_damage.min(skill.max_heal);
                if heal > 0
                    && let Some(caster) = battle.units.get_mut(&pending.caster)
                {
                    caster.apply_damage(-heal);
                    let w = cell_to_world(caster.cell) + unit_visual_offset_world(caster.is_2x2());
                    spawn_damage_number(commands, assets, w, -heal);
                    spawn_heal_burst(commands, assets, w, false);
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_magic_heal.clone()));
                }
                battle.phase = BattlePhase::SkillExecuting {
                    pending,
                    stage: SkillExecStage::PostDelay { timer: 0.5 },
                    next,
                };
            } else {
                battle.phase = BattlePhase::SkillExecuting {
                    pending,
                    stage: SkillExecStage::AbsorbDelay {
                        timer,
                        absorbed_damage,
                    },
                    next,
                };
            }
        }
        SkillExecStage::PostDelay { mut timer } => {
            timer -= dt;
            if timer <= 0.0 {
                finish_skill_execution(battle, next);
            } else {
                battle.phase = BattlePhase::SkillExecuting {
                    pending,
                    stage: SkillExecStage::PostDelay { timer },
                    next,
                };
            }
        }
    }
}

fn finish_skill_execution(battle: &mut BattleState, next: SkillExecNext) {
    match next {
        SkillExecNext::ContinueQueue(kind) => {
            battle.phase = BattlePhase::SkillQueue { kind };
        }
        SkillExecNext::EnemySkillDone { enemy, move_after } => {
            start_dead_check(battle, PostDeadNext::EnemyAfterSkill { enemy, move_after });
        }
    }
}

fn start_enemy_movement(
    battle: &mut BattleState,
    assets: &GameAssets,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    enemy_id: UnitId,
    path: Vec<IVec2>,
    after: EnemyMoveAfter,
) {
    if path.len() <= 1 {
        match after {
            EnemyMoveAfter::ActionDone => {
                start_dead_check(
                    battle,
                    PostDeadNext::EnemyActionDone {
                        enemy: enemy_id,
                        used_skill: false,
                    },
                );
            }
            EnemyMoveAfter::MoveAfterSkillDone => {
                battle.phase = BattlePhase::EnemyTurnNext;
            }
            EnemyMoveAfter::CastSkill { .. } => {
                battle.phase = BattlePhase::EnemyTurnNext;
            }
        }
        return;
    }

    let mut q: VecDeque<IVec2> = path.into_iter().collect();
    let start_c = q.pop_front().unwrap();
    let start_pos = cell_to_board_local(start_c);
    battle.trail_points.clear();
    battle.trail_is_player = false;
    battle.trail_points.push(start_pos);
    sfx_writer.write(PlaySfxEvent::with_db(
        assets.sfx_ceramic_drag_3.clone(),
        12.0,
    ));

    battle.phase = BattlePhase::EnemyMoving {
        enemy: enemy_id,
        path: q,
        from_pos: start_pos,
        to_pos: start_pos,
        elapsed: 0.0,
        duration: 0.0,
        after,
    };
}

fn move_unit_step_on_grid(
    battle: &mut BattleState,
    assets: &GameAssets,
    anim_q: &mut Query<&mut UnitVisualAnim>,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    mover_id: UnitId,
    next_cell: IVec2,
) {
    let Some(mover) = battle.units.get(&mover_id).cloned() else {
        return;
    };
    let prev_cell = mover.cell;
    if prev_cell == next_cell {
        return;
    }

    if mover.is_2x2() {
        battle.grid.clear_unit_everywhere(mover_id);
        for area_c in BattleGrid::cells_in_2x2_area(next_cell) {
            if let Some(other_id) = battle.grid.unit_at(area_c)
                && other_id != mover_id
                && let Some((pushed_id, dest)) =
                    push_unit_from_cell(&mut battle.grid, &mut battle.units, next_cell, area_c)
            {
                let from = cell_to_board_local(area_c);
                let to = cell_to_board_local(dest);
                if let Some(ent) = battle.units.get(&pushed_id).and_then(|u| u.entity)
                    && let Ok(mut anim) = anim_q.get_mut(ent)
                {
                    anim.start_move_tween(from, to, PLAYER_SWAP_VELOCITY, true);
                }
            }
            battle.grid.set_unit(area_c, Some(mover_id));
        }
        if let Some(u) = battle.units.get_mut(&mover_id) {
            u.cell = next_cell;
        }
    } else {
        let occupant = battle.grid.unit_at(next_cell);
        if let Some(occ_id) = occupant
            && occ_id != mover_id
        {
            let can_swap = battle
                .units
                .get(&occ_id)
                .is_some_and(|o| o.faction.is_ally(mover.faction) && !o.is_2x2());
            if !can_swap {
                return;
            }
            battle.grid.set_unit(prev_cell, Some(occ_id));
            battle.grid.set_unit(next_cell, Some(mover_id));
            if let Some(occ) = battle.units.get_mut(&occ_id) {
                let from = occ.board_pos;
                let to = cell_to_board_local(prev_cell);
                occ.cell = prev_cell;
                if let Some(ent) = occ.entity
                    && let Ok(mut anim) = anim_q.get_mut(ent)
                {
                    anim.start_move_tween(from, to, PLAYER_SWAP_VELOCITY, false);
                }
                sfx_writer.write(PlaySfxEvent::with_db(
                    assets.sfx_ceramic_drag_1.clone(),
                    12.0,
                ));
            }
            if let Some(u) = battle.units.get_mut(&mover_id) {
                u.cell = next_cell;
            }
        } else {
            battle.grid.set_unit(prev_cell, None);
            battle.grid.set_unit(next_cell, Some(mover_id));
            if let Some(u) = battle.units.get_mut(&mover_id) {
                u.cell = next_cell;
            }
        }
    }
}

fn trigger_enemy_skill_or_delay(
    battle: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    enemy_id: UnitId,
    skill_id: SkillId,
    target_cells: Vec<IVec2>,
    move_after: bool,
) {
    let Some(enemy) = battle.units.get(&enemy_id).cloned() else {
        battle.phase = BattlePhase::EnemyTurnNext;
        return;
    };
    let skill = get_skill_def(skill_id);

    let world = cell_to_world(enemy.cell) + unit_visual_offset_world(enemy.is_2x2());
    spawn_skill_popup(
        commands,
        assets,
        world,
        vec![skill.format_label(loc, false, false)],
        false,
        2.0,
    );
    sfx_writer.write(PlaySfxEvent::new(assets.sfx_casino_place10.clone()));

    if skill.is_delayed && !enemy.has_active_delayed_skill {
        if let Some(u) = battle.units.get_mut(&enemy_id) {
            u.has_active_delayed_skill = true;
            u.delayed_skill = Some((skill_id, target_cells.clone()));
        }
        battle
            .delayed_highlights
            .insert(enemy_id, target_cells.clone());
        battle.phase = BattlePhase::EnemySkillBannerWait {
            enemy: enemy_id,
            skill: skill_id,
            target_cells,
            move_after,
            is_delayed_charge: true,
            timer: 1.0,
        };
    } else {
        battle.delayed_highlights.remove(&enemy_id);
        battle.phase = BattlePhase::EnemySkillBannerWait {
            enemy: enemy_id,
            skill: skill_id,
            target_cells,
            move_after,
            is_delayed_charge: false,
            timer: 1.0,
        };
    }
}

pub fn activate_cell_trap(
    battle: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    cell: IVec2,
    unit_id: UnitId,
) {
    let Some(trap) = battle.grid.get(cell).and_then(|c| c.trap) else {
        return;
    };
    if let Some(u) = battle.units.get_mut(&unit_id) {
        let dmg = trap.calculate_damage(u.max_health());
        u.apply_damage(dmg);
        let world = board_local_to_world(u.board_pos) + unit_visual_offset_world(u.is_2x2());
        spawn_attack_hit_vfx(commands, assets, world);
        spawn_damage_number(commands, assets, world, dmg);
        sfx_writer.write(PlaySfxEvent::new(assets.sfx_trap.clone()));
    }
}
