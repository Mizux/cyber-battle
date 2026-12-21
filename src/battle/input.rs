use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::assets::GameAssets;
use crate::audio::PlaySfxEvent;
use crate::data::enums::{Direction, DragMode, Faction};

use super::combat::activate_cell_trap;
use super::grid::{
    board_local_to_cell, cell_to_board_local, world_to_board_local, world_to_cell_checked,
    BattleGrid, UnitId, GRID_PIXEL_HEIGHT, GRID_PIXEL_WIDTH,
};
use super::logic::{find_chain_preview_endpoints, find_possible_chained_units};
use super::state::*;
use super::vfx::UnitVisualAnim;

/// Handles player unit hover, selection, dragging (mouse Click/Hold & touchscreen), swapping, and unit inspection.
#[allow(clippy::too_many_arguments)]
pub fn handle_battle_input(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut battle: ResMut<BattleState>,
    mut anim_q: Query<&mut UnitVisualAnim>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
) {
    // Debug shortcut matching `board.gd:109` (Home key -> instant victory in debug builds)
    #[cfg(debug_assertions)]
    if keys.just_pressed(KeyCode::Home) && !battle.is_battle_finished {
        battle.phase = BattlePhase::Victory;
        battle.is_battle_finished = true;
        battle.tutorial_phase4_prompt_visible = false;
        return;
    }

    if battle.is_battle_finished || battle.inspecting_unit.is_some() {
        return;
    }

    let Ok((camera, cam_tf)) = camera_q.single() else {
        return;
    };

    let cursor_world = window_q
        .single()
        .ok()
        .and_then(|window| window.cursor_position())
        .and_then(|pos| camera.viewport_to_world_2d(cam_tf, pos).ok());

    let mouse_hovered_unit = cursor_world
        .and_then(world_to_cell_checked)
        .and_then(|c| battle.grid.unit_at(c));

    let pointer_world = cursor_world.or_else(|| {
        touches
            .first_pressed_position()
            .and_then(|pos| camera.viewport_to_world_2d(cam_tf, pos).ok())
    });

    let hovered_unit = pointer_world
        .and_then(world_to_cell_checked)
        .and_then(|c| battle.grid.unit_at(c));
    battle.hovered_unit = hovered_unit;

    // Right-click on any alive unit opens unit inspection cleanly as a bonus shortcut
    if mouse.just_pressed(MouseButton::Right)
        && matches!(battle.phase, BattlePhase::PlayerIdle)
        && let Some(uid) = mouse_hovered_unit
        && battle.units.get(&uid).is_some_and(|u| u.is_alive())
    {
        open_unit_inspect(&mut battle, &assets, &mut sfx_writer, uid);
        return;
    }

    let dt = time.delta_secs();
    let now = time.elapsed_secs_f64();

    match battle.phase.clone() {
        BattlePhase::PlayerIdle => {
            let touch_pickup = touches.iter_just_pressed().find_map(|touch| {
                let world = camera.viewport_to_world_2d(cam_tf, touch.position()).ok()?;
                let cell = world_to_cell_checked(world)?;
                let uid = battle.grid.unit_at(cell)?;
                battle
                    .units
                    .get(&uid)
                    .is_some_and(|u| u.is_alive())
                    .then_some((uid, Some(touch.id())))
            });

            let pickup_input = touch_pickup.or_else(|| {
                mouse
                    .just_pressed(MouseButton::Left)
                    .then_some(mouse_hovered_unit)
                    .flatten()
                    .map(|uid| (uid, None))
            });

            let Some((uid, active_touch)) = pickup_input else {
                return;
            };
            let Some(unit) = battle.units.get(&uid).cloned() else {
                return;
            };
            if !unit.is_alive() {
                return;
            }

            let is_touch = active_touch.is_some();

            // Double-click / double-tap detection (in Click mode or on touch opens ViewUnitMenu for both players & enemies!)
            if is_touch || battle.drag_mode == DragMode::Click {
                if let Some((prev_id, prev_t)) = battle.last_click_unit
                    && prev_id == uid
                    && (now - prev_t) <= DOUBLE_CLICK_SECONDS
                {
                    battle.last_click_unit = None;
                    open_unit_inspect(&mut battle, &assets, &mut sfx_writer, uid);
                    return;
                }
                battle.last_click_unit = Some((uid, now));
            }

            // Enemies cannot be dragged; in Hold mode clicking them can inspect via double-click too
            if unit.faction != Faction::Player {
                if !is_touch && battle.drag_mode == DragMode::Hold {
                    if let Some((prev_id, prev_t)) = battle.last_click_unit
                        && prev_id == uid
                        && (now - prev_t) <= DOUBLE_CLICK_SECONDS
                    {
                        battle.last_click_unit = None;
                        open_unit_inspect(&mut battle, &assets, &mut sfx_writer, uid);
                        return;
                    }
                    battle.last_click_unit = Some((uid, now));
                }
                return;
            }

            if !unit.can_act() || unit.selection_disabled_by_tutorial {
                return;
            }

            // If a touch started and already ended/canceled within the same frame, treat it as a tap only.
            if let Some(touch_id) = active_touch
                && touches.get_pressed(touch_id).is_none()
            {
                return;
            }

            // Pick up the player unit!
            battle.drag_bar_resetting = false;
            battle.drag_bar_percent = 100.0;
            battle.trail_points.clear();
            battle.trail_is_player = true;
            battle.trail_points.push(cell_to_board_local(unit.cell));

            update_drag_previews(&mut battle, uid, unit.cell);
            sfx_writer.write(PlaySfxEvent::with_db(
                assets.sfx_ceramic_drag_2.clone(),
                12.0,
            ));

            battle.phase = BattlePhase::PlayerDragging {
                unit: uid,
                start_cell: unit.cell,
                has_exited_cell: false,
                drag_timer_started: false,
                drag_time_left: DRAG_TIMER_SECONDS,
                long_press_timer: 0.0,
                velocity: Vec2::ZERO,
                active_touch,
            };
        }

        BattlePhase::PlayerDragging {
            unit,
            start_cell,
            mut has_exited_cell,
            mut drag_timer_started,
            mut drag_time_left,
            mut long_press_timer,
            mut velocity,
            active_touch,
        } => {
            let drag_target_world = match active_touch {
                Some(touch_id) => {
                    let Some(touch) = touches.get_pressed(touch_id) else {
                        release_dragged_unit(
                            &mut battle,
                            unit,
                            has_exited_cell,
                            drag_timer_started,
                            drag_time_left,
                        );
                        return;
                    };

                    // Long-press on touchscreen while still in starting cell inspects the unit
                    if !has_exited_cell {
                        long_press_timer += dt;
                        if long_press_timer >= LONG_PRESS_SECONDS {
                            release_dragged_unit(&mut battle, unit, false, false, drag_time_left);
                            open_unit_inspect(&mut battle, &assets, &mut sfx_writer, unit);
                            return;
                        }
                    }

                    camera.viewport_to_world_2d(cam_tf, touch.position()).ok()
                }
                None => {
                    // Check release conditions (mouse)
                    let click_release = battle.drag_mode == DragMode::Click
                        && (mouse.just_pressed(MouseButton::Left)
                            || keys.just_released_accept());
                    let hold_release =
                        battle.drag_mode == DragMode::Hold && !mouse.pressed(MouseButton::Left);

                    // Double-click in Click mode while picked up without moving inspects the unit
                    if battle.drag_mode == DragMode::Click
                        && mouse.just_pressed(MouseButton::Left)
                        && !has_exited_cell
                        && let Some((prev_id, prev_t)) = battle.last_click_unit
                        && prev_id == unit
                        && (now - prev_t) <= DOUBLE_CLICK_SECONDS
                    {
                        battle.last_click_unit = None;
                        release_dragged_unit(&mut battle, unit, false, false, drag_time_left);
                        open_unit_inspect(&mut battle, &assets, &mut sfx_writer, unit);
                        return;
                    }

                    // Long-press in Hold mode while still in starting cell inspects the unit
                    if battle.drag_mode == DragMode::Hold && !has_exited_cell {
                        long_press_timer += dt;
                        if long_press_timer >= LONG_PRESS_SECONDS {
                            release_dragged_unit(&mut battle, unit, false, false, drag_time_left);
                            open_unit_inspect(&mut battle, &assets, &mut sfx_writer, unit);
                            return;
                        }
                    }

                    if click_release || hold_release {
                        release_dragged_unit(
                            &mut battle,
                            unit,
                            has_exited_cell,
                            drag_timer_started,
                            drag_time_left,
                        );
                        return;
                    }

                    cursor_world
                }
            };

            // Advance 4-second drag timer once unit exits starting cell
            if drag_timer_started {
                drag_time_left = (drag_time_left - dt).max(0.0);
                battle.drag_bar_percent = (drag_time_left / DRAG_TIMER_SECONDS) * 100.0;
                if drag_time_left <= 0.0 {
                    release_dragged_unit(&mut battle, unit, has_exited_cell, true, 0.0);
                    return;
                }
            }

            // Move unit smoothly towards active pointer (mouse cursor or finger touch) with collision sliding
            if let Some(world_pointer) = drag_target_world {
                let target_local = world_to_board_local(world_pointer);
                let current_pos = battle
                    .units
                    .get(&unit)
                    .map(|u| u.board_pos)
                    .unwrap_or(target_local);
                let error = target_local - current_pos;
                velocity = (error * DRAG_KP * DRAG_VELOCITY).clamp_length_max(DRAG_MAX_VELOCITY);

                let new_pos = slide_unit_with_enemy_collisions(
                    current_pos,
                    velocity * dt,
                    &battle,
                    unit,
                );

                if let Some(u) = battle.units.get_mut(&unit) {
                    u.board_pos = new_pos;
                }

                // Check if unit crossed into a new cell
                let current_cell = battle
                    .units
                    .get(&unit)
                    .map(|u| u.cell)
                    .unwrap_or(start_cell);
                let candidate_cell = board_local_to_cell(new_pos);

                if candidate_cell != current_cell {
                    // Only enter cell if empty or occupied by a 1x1 ally (never an enemy)
                    let occupant = battle.grid.unit_at(candidate_cell);
                    let can_enter = match occupant {
                        None => true,
                        Some(occ_id) => battle
                            .units
                            .get(&occ_id)
                            .is_some_and(|o| o.faction == Faction::Player && !o.is_2x2()),
                    };

                    if can_enter {
                        // Prevent diagonal/multi-tile jumps cleanly by stepping orthogonally if needed
                        let step_cell = if BattleGrid::manhattan(current_cell, candidate_cell) > 1 {
                            choose_orthogonal_bridge(current_cell, candidate_cell, &battle)
                                .unwrap_or(candidate_cell)
                        } else {
                            candidate_cell
                        };

                        let step_occ = battle.grid.unit_at(step_cell);
                        let step_ok = step_occ.is_none_or(|occ_id| {
                            battle
                                .units
                                .get(&occ_id)
                                .is_some_and(|o| o.faction == Faction::Player && !o.is_2x2())
                        });

                        if step_ok && step_cell != current_cell {
                            has_exited_cell = true;
                            battle.last_click_unit = None;
                            if !drag_timer_started {
                                drag_timer_started = true;
                            }

                            // Swap grid cells
                            battle.grid.set_unit(step_cell, Some(unit));
                            battle.grid.set_unit(current_cell, step_occ);
                            if let Some(u) = battle.units.get_mut(&unit) {
                                u.cell = step_cell;
                            }
                            if let Some(occ_id) = step_occ {
                                let from = battle
                                    .units
                                    .get(&occ_id)
                                    .map(|o| o.board_pos)
                                    .unwrap_or_else(|| cell_to_board_local(step_cell));
                                let to = cell_to_board_local(current_cell);
                                if let Some(o) = battle.units.get_mut(&occ_id) {
                                    o.cell = current_cell;
                                }
                                if let Some(ent) =
                                    battle.units.get(&occ_id).and_then(|o| o.entity)
                                    && let Ok(mut anim) = anim_q.get_mut(ent)
                                {
                                    anim.start_move_tween(from, to, PLAYER_SWAP_VELOCITY, false);
                                }
                                sfx_writer.write(PlaySfxEvent::with_db(
                                    assets.sfx_ceramic_drag_1.clone(),
                                    12.0,
                                ));
                                activate_cell_trap(
                                    &mut battle,
                                    &mut commands,
                                    &assets,
                                    &mut sfx_writer,
                                    current_cell,
                                    occ_id,
                                );
                            }

                            // Activate trap on entered cell
                            activate_cell_trap(
                                &mut battle,
                                &mut commands,
                                &assets,
                                &mut sfx_writer,
                                step_cell,
                                unit,
                            );

                            // Check if any adjacent enemy flees (Fleer behavior)
                            trigger_fleer_if_fast(
                                &mut battle,
                                &mut commands,
                                &assets,
                                &mut anim_q,
                                &mut sfx_writer,
                                unit,
                                step_cell,
                                velocity,
                            );

                            // Update trail & chain previews
                            battle.trail_points.push(cell_to_board_local(step_cell));
                            if battle.trail_points.len() > 24 {
                                battle.trail_points.remove(0);
                            }
                            update_drag_previews(&mut battle, unit, step_cell);

                            // If trap killed the active unit, force release immediately
                            if battle.units.get(&unit).is_some_and(|u| u.is_dead()) {
                                release_dragged_unit(
                                    &mut battle,
                                    unit,
                                    has_exited_cell,
                                    drag_timer_started,
                                    drag_time_left,
                                );
                                return;
                            }
                        }
                    }
                }
            }

            battle.phase = BattlePhase::PlayerDragging {
                unit,
                start_cell,
                has_exited_cell,
                drag_timer_started,
                drag_time_left,
                long_press_timer,
                velocity,
                active_touch,
            };
        }

        _ => {}
    }
}

trait AcceptKeyExt {
    fn just_released_accept(&self) -> bool;
}

impl AcceptKeyExt for ButtonInput<KeyCode> {
    fn just_released_accept(&self) -> bool {
        self.just_released(KeyCode::Space) || self.just_released(KeyCode::Enter)
    }
}

fn open_unit_inspect(
    battle: &mut BattleState,
    assets: &GameAssets,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    uid: UnitId,
) {
    battle.inspecting_unit = Some(uid);
    battle.inspect_tab = 0;
    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
}

pub fn release_dragged_unit(
    battle: &mut BattleState,
    unit: UnitId,
    has_exited_cell: bool,
    drag_timer_started: bool,
    drag_time_left: f32,
) {
    if drag_timer_started {
        battle.total_drag_time_seconds += (DRAG_TIMER_SECONDS - drag_time_left).max(0.0);
    }

    let Some(u) = battle.units.get(&unit) else {
        battle.phase = BattlePhase::PlayerIdle;
        return;
    };
    let start_pos = u.board_pos;
    let target_pos = cell_to_board_local(u.cell);
    let dist = start_pos.distance(target_pos);
    let duration = (dist / SNAP_VELOCITY).max(0.04);

    battle.phase = BattlePhase::PlayerSnapping {
        unit,
        has_exited_cell,
        start_pos,
        target_pos,
        elapsed: 0.0,
        duration,
    };
}

fn update_drag_previews(battle: &mut BattleState, unit: UnitId, cell: IVec2) {
    battle.possible_chained_units =
        find_possible_chained_units(&battle.grid, &battle.units, unit, cell);
    let endpoints = find_chain_preview_endpoints(&battle.grid, &battle.units, unit, cell);
    battle.preview_lines = endpoints.into_iter().map(|e| (cell, e)).collect();
}

/// Slides dragged 1x1 unit (`64x64` collider) against board bounds and enemy colliders cleanly.
fn slide_unit_with_enemy_collisions(
    start: Vec2,
    delta: Vec2,
    battle: &BattleState,
    moving_unit: UnitId,
) -> Vec2 {
    let half = 32.0;
    let min_x = half;
    let max_x = GRID_PIXEL_WIDTH - half;
    let min_y = half;
    let max_y = GRID_PIXEL_HEIGHT - half;

    // Collect enemy AABBs (board-local)
    let mut obstacles: Vec<(Vec2, Vec2)> = Vec::new();
    for (&uid, u) in &battle.units {
        if uid == moving_unit || u.faction == Faction::Player || !u.is_alive() {
            continue;
        }
        let center = if u.is_2x2() {
            cell_to_board_local(u.cell) + Vec2::new(50.0, 50.0)
        } else {
            cell_to_board_local(u.cell)
        };
        let ext = if u.is_2x2() {
            Vec2::splat(80.0)
        } else {
            Vec2::splat(32.0)
        };
        obstacles.push((center, ext));
    }

    let steps = ((delta.length() / 12.0).ceil() as usize).clamp(1, 16);
    let step_delta = delta / steps as f32;
    let mut pos = start;

    for _ in 0..steps {
        // Resolve X axis
        let cand_x = Vec2::new((pos.x + step_delta.x).clamp(min_x, max_x), pos.y);
        if !overlaps_any(cand_x, half, &obstacles) {
            pos.x = cand_x.x;
        }
        // Resolve Y axis
        let cand_y = Vec2::new(pos.x, (pos.y + step_delta.y).clamp(min_y, max_y));
        if !overlaps_any(cand_y, half, &obstacles) {
            pos.y = cand_y.y;
        }
    }

    pos
}

fn overlaps_any(pos: Vec2, half: f32, obstacles: &[(Vec2, Vec2)]) -> bool {
    for &(center, ext) in obstacles {
        let sum_x = half + ext.x;
        let sum_y = half + ext.y;
        if (pos.x - center.x).abs() < sum_x && (pos.y - center.y).abs() < sum_y {
            return true;
        }
    }
    false
}

fn choose_orthogonal_bridge(from: IVec2, to: IVec2, battle: &BattleState) -> Option<IVec2> {
    let dx = (to.x - from.x).signum();
    let dy = (to.y - from.y).signum();
    let c1 = IVec2::new(from.x + dx, from.y);
    let c2 = IVec2::new(from.x, from.y + dy);
    for c in [c1, c2] {
        if c != from
            && BattleGrid::in_bounds(c)
            && battle
                .grid
                .unit_at(c)
                .is_none_or(|id| battle.units.get(&id).is_some_and(|u| u.is_player()))
        {
            return Some(c);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn trigger_fleer_if_fast(
    battle: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    anim_q: &mut Query<&mut UnitVisualAnim>,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    active_unit: UnitId,
    entered_cell: IVec2,
    velocity: Vec2,
) {
    if velocity.length_squared() < 5000.0 {
        return;
    }
    let Some(mover) = battle.units.get(&active_unit).cloned() else {
        return;
    };

    for neighbor_cell in BattleGrid::neighbors(entered_cell) {
        let Some(nid) = battle.grid.unit_at(neighbor_cell) else {
            continue;
        };
        let Some(nu) = battle.units.get(&nid).cloned() else {
            continue;
        };
        if nu.is_2x2() || nu.faction.is_ally(mover.faction) || !nu.can_flee_when_enemy_enters_nearby_cell {
            continue;
        }
        let delta = nu.board_pos - mover.board_pos;
        let initial_dir = Direction::from_grid_delta(delta.x, delta.y);
        let mut dir = initial_dir;
        let mut dest = BattleGrid::neighbor(neighbor_cell, dir)
            .filter(|&c| battle.grid.unit_at(c).is_none());
        while dest.is_none() {
            dir = dir.next_clockwise();
            if dir == initial_dir {
                break;
            }
            dest = BattleGrid::neighbor(neighbor_cell, dir)
                .filter(|&c| battle.grid.unit_at(c).is_none());
        }
        let Some(target_c) = dest else {
            continue;
        };

        battle.grid.set_unit(neighbor_cell, None);
        battle.grid.set_unit(target_c, Some(nid));
        let from = nu.board_pos;
        let to = cell_to_board_local(target_c);
        if let Some(u_mut) = battle.units.get_mut(&nid) {
            u_mut.cell = target_c;
        }
        if let Some(ent) = nu.entity
            && let Ok(mut anim) = anim_q.get_mut(ent)
        {
            anim.start_move_tween(from, to, ENEMY_MOVE_VELOCITY, false);
        }
        sfx_writer.write(PlaySfxEvent::new(assets.sfx_casino_shove1.clone()));
        activate_cell_trap(battle, commands, assets, sfx_writer, target_c, nid);
    }
}
