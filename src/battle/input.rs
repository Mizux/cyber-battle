use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::assets::GameAssets;
use crate::audio::PlaySfxEvent;
use crate::data::battle::{Direction, DragMode, Faction};

use super::BattleSystems;
use super::combat::activate_cell_trap;
use super::grid::{
    BattleGrid, GRID_PIXEL_HEIGHT, GRID_PIXEL_WIDTH, HALF_TILE, TILE_SCALE, TILE_SIZE, UnitId,
    board_local_to_cell, cell_to_board_local, world_to_board_local, world_to_cell_checked,
};
use super::logic::{find_chain_preview_endpoints, find_possible_chained_units};
use super::state::*;
use super::vfx::UnitVisualAnim;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, handle_battle_input.in_set(BattleSystems::Input));
}

/// Half-extent of a dragged 1x1 unit collider (`~82x82` inside a `128x128` tile => ~23 px margin per side).
pub const PLAYER_COLLIDER_HALF_PX: f32 = 32.0 * TILE_SCALE;
/// Half-extent of a 1x1 enemy collider (`~82x82` inside a `128x128` tile => ~23 px margin per side).
pub const ENEMY_1X1_COLLIDER_HALF_PX: f32 = 32.0 * TILE_SCALE;
/// Half-extent of a 2x2 enemy collider (`~205x205` inside a `256x256` area => ~25.6 px margin per side).
pub const ENEMY_2X2_COLLIDER_HALF_PX: f32 = 80.0 * TILE_SCALE;
/// Extra inset past an orthogonal tile edge before triggering a cell swap (0 px = swap on border crossing).
pub const CELL_ENTRY_MARGIN_PX: f32 = 0.0;
/// Corner chamfer inset (in px) applied to each `128x128` tile when diagonal movement is enabled.
/// Widens the diagonal slip corridor around grid intersections so diagonal drags swap directly
/// `(x, y) <-> (x±1, y±1)` without accidentally triggering orthogonal neighbors.
pub const DIAGONAL_CORNER_MARGIN_PX: f32 = 28.0 * TILE_SCALE;

/// Maximum board-local distance per collision sub-step during direct 1:1 touchscreen dragging.
/// Kept well below both the smallest enemy collider half-extent (~41 px) and tile size (128 px)
/// so fast swipes can never tunnel through enemies or skip cell swaps.
const TOUCH_SWEEP_STEP_PX: f32 = 8.0 * TILE_SCALE;
/// Upper bound on sub-steps per swept segment (sufficient to cross the full 770x1026 diagonal at ~10 px/step).
const TOUCH_SWEEP_MAX_STEPS: usize = 160;

struct DragStepCtx {
    unit: UnitId,
    start_cell: IVec2,
    has_exited_cell: bool,
    drag_timer_started: bool,
    velocity: Vec2,
    died: bool,
}

/// Handles player unit hover, selection, dragging (mouse Click/Hold & touchscreen), swapping, and unit inspection.
pub fn handle_battle_input(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut touch_events: MessageReader<TouchInput>,
    keys: Res<ButtonInput<KeyCode>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut battle: ResMut<BattleState>,
    mut anim_q: Query<&mut UnitVisualAnim>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
) {
    // Always drain raw touch events every frame so stale events are never replayed later.
    let frame_touch_events: Vec<TouchInput> = touch_events.read().copied().collect();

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

            let mut ctx = DragStepCtx {
                unit: uid,
                start_cell: unit.cell,
                has_exited_cell: false,
                drag_timer_started: false,
                velocity: Vec2::ZERO,
                died: false,
            };

            // If a touch started and already moved within the same frame, sweep immediately
            // to eliminate an extra frame of startup drag latency.
            if let Some(touch_id) = active_touch {
                let moved_targets: Vec<Vec2> = frame_touch_events
                    .iter()
                    .filter(|ev| ev.id == touch_id && ev.phase == TouchPhase::Moved)
                    .filter_map(|ev| camera.viewport_to_world_2d(cam_tf, ev.position).ok())
                    .map(world_to_board_local)
                    .collect();
                if !moved_targets.is_empty() {
                    sweep_touch_targets(
                        &mut battle,
                        &mut commands,
                        &assets,
                        &mut anim_q,
                        &mut sfx_writer,
                        &mut ctx,
                        &moved_targets,
                        dt,
                    );
                    if ctx.died {
                        release_dragged_unit(
                            &mut battle,
                            uid,
                            ctx.has_exited_cell,
                            ctx.drag_timer_started,
                            DRAG_TIMER_SECONDS,
                        );
                        return;
                    }
                }
            }

            battle.phase = BattlePhase::PlayerDragging {
                unit: uid,
                start_cell: unit.cell,
                has_exited_cell: ctx.has_exited_cell,
                drag_timer_started: ctx.drag_timer_started,
                drag_time_left: DRAG_TIMER_SECONDS,
                long_press_timer: 0.0,
                velocity: ctx.velocity,
                active_touch,
            };
        }

        BattlePhase::PlayerDragging {
            unit,
            start_cell,
            has_exited_cell,
            drag_timer_started,
            mut drag_time_left,
            mut long_press_timer,
            velocity,
            active_touch,
        } => {
            let mut ctx = DragStepCtx {
                unit,
                start_cell,
                has_exited_cell,
                drag_timer_started,
                velocity,
                died: false,
            };

            match active_touch {
                Some(touch_id) => {
                    // Collect all coalesced touch positions for this finger in chronological order.
                    let mut was_canceled = false;
                    let mut touch_targets: Vec<Vec2> = Vec::new();
                    for ev in &frame_touch_events {
                        if ev.id != touch_id {
                            continue;
                        }
                        match ev.phase {
                            TouchPhase::Canceled => {
                                was_canceled = true;
                            }
                            TouchPhase::Moved | TouchPhase::Ended => {
                                if let Ok(world) = camera.viewport_to_world_2d(cam_tf, ev.position)
                                {
                                    touch_targets.push(world_to_board_local(world));
                                }
                            }
                            TouchPhase::Started => {}
                        }
                    }

                    let Some(touch) = touches.get_pressed(touch_id) else {
                        // Touch ended or was canceled this frame. If it ended cleanly after
                        // moving in the same frame, sweep the final positions before releasing.
                        if !was_canceled && !touch_targets.is_empty() {
                            sweep_touch_targets(
                                &mut battle,
                                &mut commands,
                                &assets,
                                &mut anim_q,
                                &mut sfx_writer,
                                &mut ctx,
                                &touch_targets,
                                dt,
                            );
                        }
                        release_dragged_unit(
                            &mut battle,
                            unit,
                            ctx.has_exited_cell,
                            ctx.drag_timer_started,
                            drag_time_left,
                        );
                        return;
                    };

                    // Advance 4-second drag timer once unit exits starting cell
                    if ctx.drag_timer_started {
                        drag_time_left = (drag_time_left - dt).max(0.0);
                        battle.drag_bar_percent = (drag_time_left / DRAG_TIMER_SECONDS) * 100.0;
                        if drag_time_left <= 0.0 {
                            release_dragged_unit(&mut battle, unit, ctx.has_exited_cell, true, 0.0);
                            return;
                        }
                    }

                    // If no Moved events arrived this frame (stationary finger or sliding around
                    // an obstacle toward the held finger), still track the active touch position.
                    if touch_targets.is_empty()
                        && let Ok(world) = camera.viewport_to_world_2d(cam_tf, touch.position())
                    {
                        touch_targets.push(world_to_board_local(world));
                    }

                    // Direct 1:1 swept dragging along finger trajectory with enemy collision sliding
                    sweep_touch_targets(
                        &mut battle,
                        &mut commands,
                        &assets,
                        &mut anim_q,
                        &mut sfx_writer,
                        &mut ctx,
                        &touch_targets,
                        dt,
                    );

                    if ctx.died {
                        release_dragged_unit(
                            &mut battle,
                            unit,
                            ctx.has_exited_cell,
                            ctx.drag_timer_started,
                            drag_time_left,
                        );
                        return;
                    }

                    // Long-press on touchscreen while still in starting cell inspects the unit
                    if !ctx.has_exited_cell {
                        long_press_timer += dt;
                        if long_press_timer >= LONG_PRESS_SECONDS {
                            release_dragged_unit(&mut battle, unit, false, false, drag_time_left);
                            open_unit_inspect(&mut battle, &assets, &mut sfx_writer, unit);
                            return;
                        }
                    }
                }
                None => {
                    // Check release conditions (mouse)
                    let click_release = battle.drag_mode == DragMode::Click
                        && (mouse.just_pressed(MouseButton::Left) || keys.just_released_accept());
                    let hold_release =
                        battle.drag_mode == DragMode::Hold && !mouse.pressed(MouseButton::Left);

                    // Double-click in Click mode while picked up without moving inspects the unit
                    if battle.drag_mode == DragMode::Click
                        && mouse.just_pressed(MouseButton::Left)
                        && !ctx.has_exited_cell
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
                    if battle.drag_mode == DragMode::Hold && !ctx.has_exited_cell {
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
                            ctx.has_exited_cell,
                            ctx.drag_timer_started,
                            drag_time_left,
                        );
                        return;
                    }

                    // Advance 4-second drag timer once unit exits starting cell
                    if ctx.drag_timer_started {
                        drag_time_left = (drag_time_left - dt).max(0.0);
                        battle.drag_bar_percent = (drag_time_left / DRAG_TIMER_SECONDS) * 100.0;
                        if drag_time_left <= 0.0 {
                            release_dragged_unit(&mut battle, unit, ctx.has_exited_cell, true, 0.0);
                            return;
                        }
                    }

                    // Move unit smoothly towards mouse cursor with collision sliding
                    if let Some(world_pointer) = cursor_world {
                        let target_local = world_to_board_local(world_pointer);
                        let current_pos = battle
                            .units
                            .get(&unit)
                            .map(|u| u.board_pos)
                            .unwrap_or(target_local);
                        let error = target_local - current_pos;
                        ctx.velocity =
                            (error * DRAG_KP * DRAG_VELOCITY).clamp_length_max(DRAG_MAX_VELOCITY);

                        let new_pos = slide_unit_with_enemy_collisions(
                            current_pos,
                            ctx.velocity * dt,
                            &battle,
                            unit,
                        );

                        if let Some(u) = battle.units.get_mut(&unit) {
                            u.board_pos = new_pos;
                        }

                        let current_cell = battle
                            .units
                            .get(&unit)
                            .map(|u| u.cell)
                            .unwrap_or(start_cell);
                        if let Some(candidate_cell) = resolve_candidate_cell(
                            new_pos,
                            current_cell,
                            battle.allow_diagonal_movement,
                        ) {
                            try_step_into_cell(
                                &mut battle,
                                &mut commands,
                                &assets,
                                &mut anim_q,
                                &mut sfx_writer,
                                &mut ctx,
                                candidate_cell,
                            );
                        }

                        if ctx.died {
                            release_dragged_unit(
                                &mut battle,
                                unit,
                                ctx.has_exited_cell,
                                ctx.drag_timer_started,
                                drag_time_left,
                            );
                            return;
                        }
                    }
                }
            }

            battle.phase = BattlePhase::PlayerDragging {
                unit,
                start_cell,
                has_exited_cell: ctx.has_exited_cell,
                drag_timer_started: ctx.drag_timer_started,
                drag_time_left,
                long_press_timer,
                velocity: ctx.velocity,
                active_touch,
            };
        }

        _ => {}
    }
}

/// Directly sweeps a touch-dragged unit along all coalesced target positions in the current frame,
/// sliding cleanly around enemy colliders and triggering every cell swap / trap / fleer along the path.
fn sweep_touch_targets(
    battle: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    anim_q: &mut Query<&mut UnitVisualAnim>,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    ctx: &mut DragStepCtx,
    targets: &[Vec2],
    dt: f32,
) {
    if targets.is_empty() {
        return;
    }

    let Some(mut pos) = battle.units.get(&ctx.unit).map(|u| u.board_pos) else {
        return;
    };

    let half = PLAYER_COLLIDER_HALF_PX;
    let min_x = half;
    let max_x = GRID_PIXEL_WIDTH - half;
    let min_y = half;
    let max_y = GRID_PIXEL_HEIGHT - half;

    let clamp_to_board = |p: Vec2| Vec2::new(p.x.clamp(min_x, max_x), p.y.clamp(min_y, max_y));

    let mut total_path_len = 0.0_f32;
    let mut prev_pt = pos;
    for &raw_target in targets {
        let clamped = clamp_to_board(raw_target);
        total_path_len += prev_pt.distance(clamped);
        prev_pt = clamped;
    }

    let prev_vel = ctx.velocity;
    let vel_alpha = (dt * 20.0).min(1.0);
    if total_path_len < 1e-4 {
        if dt > 1e-5 {
            ctx.velocity = prev_vel.lerp(Vec2::ZERO, vel_alpha);
        }
        return;
    }

    let allow_diagonal = battle.allow_diagonal_movement;
    let mut obstacles = collect_enemy_obstacles(battle, ctx.unit);
    let mut last_step_vel = Vec2::ZERO;

    for &raw_target in targets {
        let target = clamp_to_board(raw_target);
        let seg_delta = target - pos;
        let seg_len = seg_delta.length();
        if seg_len < 1e-4 {
            continue;
        }

        let steps =
            ((seg_len / TOUCH_SWEEP_STEP_PX).ceil() as usize).clamp(1, TOUCH_SWEEP_MAX_STEPS);
        let step_delta = seg_delta / steps as f32;
        let step_delta_len = step_delta.length();

        for _ in 0..steps {
            let old_pos = pos;
            pos = advance_pos_substep(pos, step_delta, &obstacles, allow_diagonal);

            let step_moved = pos - old_pos;
            if step_moved.length_squared() < 1e-8 {
                last_step_vel = Vec2::ZERO;
                break;
            }

            if dt > 1e-5 && step_delta_len > 1e-6 {
                let fraction_moved = step_moved.length() / step_delta_len;
                last_step_vel =
                    step_moved.normalize_or_zero() * (fraction_moved * total_path_len / dt);
                ctx.velocity = prev_vel.lerp(last_step_vel, vel_alpha);
            }

            if let Some(u) = battle.units.get_mut(&ctx.unit) {
                u.board_pos = pos;
            }

            // Up to 2 steps so crossing a cell corner orthogonally completes both steps in order.
            for _ in 0..2 {
                let current_cell = battle
                    .units
                    .get(&ctx.unit)
                    .map(|u| u.cell)
                    .unwrap_or(ctx.start_cell);
                let Some(candidate_cell) =
                    resolve_candidate_cell(pos, current_cell, allow_diagonal)
                else {
                    break;
                };
                if try_step_into_cell(
                    battle,
                    commands,
                    assets,
                    anim_q,
                    sfx_writer,
                    ctx,
                    candidate_cell,
                ) {
                    if ctx.died {
                        return;
                    }
                    // Refresh enemy colliders in case an adjacent Fleer enemy just fled.
                    obstacles = collect_enemy_obstacles(battle, ctx.unit);
                } else {
                    break;
                }
            }
        }
    }

    if dt > 1e-5 {
        ctx.velocity = prev_vel.lerp(last_step_vel, vel_alpha);
    }
}

/// Attempts to move the dragged unit into `candidate_cell` (bridging orthogonally if needed),
/// swapping with any 1x1 ally, activating traps, triggering Fleer enemies, and updating previews.
fn try_step_into_cell(
    battle: &mut BattleState,
    commands: &mut Commands,
    assets: &GameAssets,
    anim_q: &mut Query<&mut UnitVisualAnim>,
    sfx_writer: &mut MessageWriter<PlaySfxEvent>,
    ctx: &mut DragStepCtx,
    candidate_cell: IVec2,
) -> bool {
    let current_cell = battle
        .units
        .get(&ctx.unit)
        .map(|u| u.cell)
        .unwrap_or(ctx.start_cell);
    if candidate_cell == current_cell {
        return false;
    }

    // Only enter cell if empty or occupied by a 1x1 ally (never an enemy)
    let occupant = battle.grid.unit_at(candidate_cell);
    let can_enter = match occupant {
        None => true,
        Some(occ_id) => battle
            .units
            .get(&occ_id)
            .is_some_and(|o| o.faction == Faction::Player && !o.is_2x2()),
    };
    if !can_enter {
        return false;
    }

    let delta = candidate_cell - current_cell;
    let chebyshev = delta.x.abs().max(delta.y.abs());

    // When diagonal movement is enabled, allow direct 1-tile diagonal swaps `(x, y) <-> (x±1, y±1)`.
    // When disabled, require a strictly orthogonal step (bridging through an open/ally neighbor,
    // and refusing to jump diagonally if both orthogonal neighbors are blocked).
    let step_cell = if battle.allow_diagonal_movement {
        if chebyshev > 1 {
            IVec2::new(
                current_cell.x + delta.x.signum(),
                current_cell.y + delta.y.signum(),
            )
        } else {
            candidate_cell
        }
    } else if BattleGrid::manhattan(current_cell, candidate_cell) > 1 {
        let Some(bridge) = choose_orthogonal_bridge(current_cell, candidate_cell, battle) else {
            return false;
        };
        bridge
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
    if !step_ok || step_cell == current_cell {
        return false;
    }

    ctx.has_exited_cell = true;
    battle.last_click_unit = None;
    if !ctx.drag_timer_started {
        ctx.drag_timer_started = true;
    }

    // Swap grid cells
    battle.grid.set_unit(step_cell, Some(ctx.unit));
    battle.grid.set_unit(current_cell, step_occ);
    if let Some(u) = battle.units.get_mut(&ctx.unit) {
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
        if let Some(ent) = battle.units.get(&occ_id).and_then(|o| o.entity)
            && let Ok(mut anim) = anim_q.get_mut(ent)
        {
            anim.start_move_tween(from, to, PLAYER_SWAP_VELOCITY, false);
        }
        sfx_writer.write(PlaySfxEvent::with_db(
            assets.sfx_ceramic_drag_1.clone(),
            12.0,
        ));
        activate_cell_trap(battle, commands, assets, sfx_writer, current_cell, occ_id);
    }

    // Activate trap on entered cell
    activate_cell_trap(battle, commands, assets, sfx_writer, step_cell, ctx.unit);

    // Check if any adjacent enemy flees (Fleer behavior)
    trigger_fleer_if_fast(
        battle,
        commands,
        assets,
        anim_q,
        sfx_writer,
        ctx.unit,
        step_cell,
        ctx.velocity,
    );

    // Update trail & chain previews
    battle.trail_points.push(cell_to_board_local(step_cell));
    if battle.trail_points.len() > 24 {
        battle.trail_points.remove(0);
    }
    update_drag_previews(battle, ctx.unit, step_cell);

    if battle.units.get(&ctx.unit).is_some_and(|u| u.is_dead()) {
        ctx.died = true;
    }
    true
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

#[derive(Clone, Copy)]
struct EnemyObstacle {
    center: Vec2,
    half_ext: f32,
    is_2x2: bool,
}

/// Returns `Some(cell)` if `pos` has entered a different cell past the active cell-entry margin.
fn resolve_candidate_cell(pos: Vec2, current_cell: IVec2, allow_diagonal: bool) -> Option<IVec2> {
    let cell = board_local_to_cell(pos);
    if cell == current_cell {
        return None;
    }
    let center = cell_to_board_local(cell);
    let dx = (pos.x - center.x).abs();
    let dy = (pos.y - center.y).abs();
    let edge_limit = HALF_TILE - CELL_ENTRY_MARGIN_PX;
    if dx > edge_limit || dy > edge_limit {
        return None;
    }
    if allow_diagonal && (dx + dy) > (TILE_SIZE - DIAGONAL_CORNER_MARGIN_PX) {
        return None;
    }
    Some(cell)
}

/// Collects board-local obstacle colliders for all alive enemy units.
fn collect_enemy_obstacles(battle: &BattleState, moving_unit: UnitId) -> Vec<EnemyObstacle> {
    let mut obstacles: Vec<EnemyObstacle> = Vec::new();
    for (&uid, u) in &battle.units {
        if uid == moving_unit || u.faction == Faction::Player || !u.is_alive() {
            continue;
        }
        let is_2x2 = u.is_2x2();
        let center = if is_2x2 {
            cell_to_board_local(u.cell) + Vec2::new(HALF_TILE, HALF_TILE)
        } else {
            cell_to_board_local(u.cell)
        };
        let half_ext = if is_2x2 {
            ENEMY_2X2_COLLIDER_HALF_PX
        } else {
            ENEMY_1X1_COLLIDER_HALF_PX
        };
        obstacles.push(EnemyObstacle {
            center,
            half_ext,
            is_2x2,
        });
    }
    obstacles
}

/// Advances a dragged unit by one small sub-step, sliding cleanly against board bounds and enemies.
fn advance_pos_substep(
    pos: Vec2,
    step_delta: Vec2,
    obstacles: &[EnemyObstacle],
    allow_diagonal: bool,
) -> Vec2 {
    let half = PLAYER_COLLIDER_HALF_PX;
    let min_x = half;
    let max_x = GRID_PIXEL_WIDTH - half;
    let min_y = half;
    let max_y = GRID_PIXEL_HEIGHT - half;

    if allow_diagonal {
        let cand_both = Vec2::new(
            (pos.x + step_delta.x).clamp(min_x, max_x),
            (pos.y + step_delta.y).clamp(min_y, max_y),
        );
        if !overlaps_any(cand_both, half, obstacles, true) {
            return cand_both;
        }
    }

    let mut next = pos;
    let cand_x = Vec2::new((next.x + step_delta.x).clamp(min_x, max_x), next.y);
    if !overlaps_any(cand_x, half, obstacles, allow_diagonal) {
        next.x = cand_x.x;
    }
    let cand_y = Vec2::new(next.x, (next.y + step_delta.y).clamp(min_y, max_y));
    if !overlaps_any(cand_y, half, obstacles, allow_diagonal) {
        next.y = cand_y.y;
    }
    next
}

/// Slides dragged 1x1 unit (`64x64` collider) against board bounds and enemy colliders cleanly.
fn slide_unit_with_enemy_collisions(
    start: Vec2,
    delta: Vec2,
    battle: &BattleState,
    moving_unit: UnitId,
) -> Vec2 {
    let obstacles = collect_enemy_obstacles(battle, moving_unit);
    let allow_diagonal = battle.allow_diagonal_movement;

    let steps = ((delta.length() / (12.0 * TILE_SCALE)).ceil() as usize).clamp(1, 16);
    let step_delta = delta / steps as f32;
    let mut pos = start;

    for _ in 0..steps {
        pos = advance_pos_substep(pos, step_delta, &obstacles, allow_diagonal);
    }

    pos
}

fn overlaps_any(pos: Vec2, half: f32, obstacles: &[EnemyObstacle], allow_diagonal: bool) -> bool {
    for obs in obstacles {
        let dx = (pos.x - obs.center.x).abs();
        let dy = (pos.y - obs.center.y).abs();
        if allow_diagonal {
            // Rounded collider: keeps exact orthogonal clearance (`half + half_ext`) while
            // allowing diagonal slips between diagonally adjacent enemies.
            let core_half = if obs.is_2x2 { HALF_TILE } else { 0.0 };
            let radius = (obs.half_ext - core_half) + half;
            let cx = (dx - core_half).max(0.0);
            let cy = (dy - core_half).max(0.0);
            if cx * cx + cy * cy < radius * radius {
                return true;
            }
        } else {
            let sum = half + obs.half_ext;
            if dx < sum && dy < sum {
                return true;
            }
        }
    }
    false
}

fn choose_orthogonal_bridge(from: IVec2, to: IVec2, battle: &BattleState) -> Option<IVec2> {
    let dx = (to.x - from.x).signum();
    let dy = (to.y - from.y).signum();
    let c1 = IVec2::new(from.x + dx, from.y);
    let c2 = IVec2::new(from.x, from.y + dy);
    [c1, c2].into_iter().find(|&c| {
        c != from
            && BattleGrid::in_bounds(c)
            && battle
                .grid
                .unit_at(c)
                .is_none_or(|id| battle.units.get(&id).is_some_and(|u| u.is_player()))
    })
}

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
    if velocity.length_squared() < 5000.0 * TILE_SCALE * TILE_SCALE {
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
        if nu.is_2x2()
            || nu.faction.is_ally(mover.faction)
            || !nu.can_flee_when_enemy_enters_nearby_cell
        {
            continue;
        }
        let delta = nu.board_pos - mover.board_pos;
        let initial_dir = Direction::from_grid_delta(delta.x, delta.y);
        let mut dir = initial_dir;
        let mut dest =
            BattleGrid::neighbor(neighbor_cell, dir).filter(|&c| battle.grid.unit_at(c).is_none());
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
