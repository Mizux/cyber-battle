use bevy::prelude::*;

use crate::assets::GameAssets;
use crate::data::battle::Faction;
use crate::data::chapters::tutorial_guide_cells;
use crate::data::weapons::WeaponType;
use crate::localization::Localization;
use crate::screens::Screen;
use crate::theme::prelude::*;

use super::BattleSystems;

use super::grid::{
    GRID_PIXEL_HEIGHT, GRID_PIXEL_WIDTH, HALF_TILE, TILE_SCALE, TILE_SIZE, UnitId,
    board_local_to_world, cell_to_world, unit_visual_offset_world,
};
use super::logic::UnitData;
use super::state::{BattlePhase, BattleState};
use super::vfx::UnitVisualAnim;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (sync_unit_visuals, draw_battle_overlays)
            .chain()
            .in_set(BattleSystems::Render),
    );
}

#[derive(Component)]
pub struct UnitRoot {
    pub unit_id: UnitId,
}

#[derive(Component)]
pub struct UnitBodyVisual;

#[derive(Component)]
pub struct UnitGlowSprite;

#[derive(Component)]
pub struct UnitHpFill {
    pub unit_id: UnitId,
    pub max_width: f32,
    pub current_ratio: f32,
}

#[derive(Component)]
pub struct UnitTurnCounterText {
    pub unit_id: UnitId,
}

#[derive(Component)]
pub struct UnitNameOverlay {
    pub unit_id: UnitId,
}

#[derive(Component)]
pub struct UnitStatusIconSprite {
    pub unit_id: UnitId,
    pub fade_elapsed: f32,
    pub active: bool,
}

#[derive(Component)]
pub struct DynamicOverlaySprite;

/// Spawns the static battle backdrop (`bg_city.png` + plum tint + `board_grid.png`).
pub fn spawn_battle_board_visuals(commands: &mut Commands, assets: &GameAssets) {
    // Base plum backdrop
    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Sprite {
            color: ui_palette::SCREEN_BG,
            custom_size: Some(Vec2::new(
                ui_palette::WORLD_WIDTH,
                ui_palette::WORLD_HEIGHT,
            )),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));

    // City background image
    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Sprite {
            image: assets.city_bg.clone(),
            custom_size: Some(Vec2::new(
                ui_palette::WORLD_WIDTH,
                ui_palette::WORLD_HEIGHT,
            )),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 0.2),
    ));

    // 75% plum tint overlay
    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Sprite {
            color: ui_palette::BATTLE_BG_TINT,
            custom_size: Some(Vec2::new(
                ui_palette::WORLD_WIDTH,
                ui_palette::WORLD_HEIGHT,
            )),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 0.4),
    ));

    // 6x8 Grid sprite (`board_grid.png`, 770x1026 centered at board center)
    let grid_center =
        board_local_to_world(Vec2::new(GRID_PIXEL_WIDTH * 0.5, GRID_PIXEL_HEIGHT * 0.5));
    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Sprite {
            image: assets.grid_sprite.clone(),
            ..default()
        },
        Transform::from_translation(grid_center.extend(1.0)),
    ));
}

/// Spawns a complete visual hierarchy for a player or enemy unit (1x1 or 2x2).
pub fn spawn_unit_entity(
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    unit: &UnitData,
    initial_alpha: f32,
    start_appearing: bool,
) -> Entity {
    let is_2x2 = unit.is_2x2();
    let is_player = unit.faction == Faction::Player;
    let world_pos = board_local_to_world(unit.board_pos);
    let body_offset = unit_visual_offset_world(is_2x2);

    let bg_img = if is_2x2 {
        assets.unit_square_bg_2x2.clone()
    } else if is_player {
        assets.unit_square_bg_player.clone()
    } else {
        assets.unit_square_bg_enemy.clone()
    };

    let border_img = if is_2x2 {
        assets.enemy_border_2x2.clone()
    } else if is_player {
        assets.unit_player_border.clone()
    } else {
        assets.enemy_border.clone()
    };

    let glow_color = if is_player {
        ui_palette::PLAYER_GLOW
    } else {
        ui_palette::ENEMY_GLOW
    };

    let portrait = assets.portrait(unit.character_id);
    let weapon_icon = assets.weapon_icon(unit.current_stats.weapon_type);
    let hp_fill_img = if is_player {
        assets.hp_bar_player.clone()
    } else {
        assets.hp_bar_enemy.clone()
    };

    let unit_frame_size = if is_2x2 {
        Vec2::splat(TILE_SIZE * 2.0 - 4.0)
    } else {
        Vec2::splat(TILE_SIZE - 2.0)
    };
    let hp_width = if is_2x2 {
        104.0 * TILE_SCALE
    } else {
        54.0 * TILE_SCALE
    };
    let hp_height = 7.0 * TILE_SCALE;
    let hp_pos = if is_2x2 {
        Vec2::new(20.0 * TILE_SCALE, -15.5 * TILE_SCALE)
    } else {
        Vec2::new(-13.0 * TILE_SCALE, -30.5 * TILE_SCALE)
    };
    let weapon_pos = if is_2x2 {
        Vec2::new(121.0 * TILE_SCALE, 120.0 * TILE_SCALE)
    } else {
        Vec2::new(38.0 * TILE_SCALE, 32.0 * TILE_SCALE)
    };
    let turn_counter_pos = if is_2x2 {
        Vec2::new(-30.0 * TILE_SCALE, 134.0 * TILE_SCALE)
    } else {
        Vec2::new(-30.0 * TILE_SCALE, 34.0 * TILE_SCALE)
    };
    let unit_name_text = loc.tr(&unit.name).to_string();

    let mut anim = UnitVisualAnim::new(unit.id, initial_alpha);
    if !is_player {
        anim.name_alpha = 0.0;
    }
    if start_appearing {
        anim.appear_timer = Some(0.0);
    }

    commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            UnitRoot { unit_id: unit.id },
            anim,
            Transform::from_translation(world_pos.extend(5.0)),
            Visibility::Visible,
        ))
        .with_children(|root| {
            // Main body container (scaled/shaken together)
            root.spawn((
                UnitBodyVisual,
                Transform::from_translation(body_offset.extend(0.0)),
                Visibility::Visible,
            ))
            .with_children(|body| {
                // Glow behind unit
                body.spawn((
                    UnitGlowSprite,
                    Sprite {
                        image: assets.unit_glow.clone(),
                        color: glow_color.with_alpha(initial_alpha),
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, -0.4).with_scale(Vec3::splat(if is_2x2 {
                        2.0
                    } else {
                        1.0
                    })),
                ));

                // Square BG
                body.spawn((
                    Sprite {
                        image: bg_img,
                        custom_size: Some(unit_frame_size),
                        color: Color::WHITE.with_alpha(initial_alpha),
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, 0.0),
                ));

                // Portrait icon
                body.spawn((
                    Sprite {
                        image: portrait,
                        custom_size: Some(unit_frame_size),
                        color: Color::WHITE.with_alpha(initial_alpha),
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, 0.1),
                ));

                // Border
                body.spawn((
                    Sprite {
                        image: border_img,
                        custom_size: Some(unit_frame_size),
                        color: Color::WHITE.with_alpha(initial_alpha),
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, 0.2),
                ));
            });

            // HP bar background + fill
            root.spawn((
                Sprite {
                    image: assets.hp_bar_bg.clone(),
                    custom_size: Some(Vec2::new(hp_width, hp_height)),
                    color: Color::WHITE.with_alpha(initial_alpha),
                    ..default()
                },
                Transform::from_translation(hp_pos.extend(0.6)),
            ));
            root.spawn((
                UnitHpFill {
                    unit_id: unit.id,
                    max_width: hp_width,
                    current_ratio: 1.0,
                },
                Sprite {
                    image: hp_fill_img,
                    custom_size: Some(Vec2::new(hp_width, hp_height)),
                    color: Color::WHITE.with_alpha(initial_alpha),
                    ..default()
                },
                Transform::from_translation(hp_pos.extend(0.65)),
            ));

            // Weapon icon (top-right)
            root.spawn((
                Sprite {
                    image: weapon_icon,
                    custom_size: Some(Vec2::splat(40.0 * TILE_SCALE)),
                    color: Color::WHITE.with_alpha(initial_alpha),
                    ..default()
                },
                Transform::from_translation(weapon_pos.extend(0.8)),
            ));

            // Enemy turn counter (top-left, Cinzel)
            if !is_player {
                root.spawn((
                    UnitTurnCounterText { unit_id: unit.id },
                    Text2d::new(unit.turn_counter.to_string()),
                    widget::text_font(assets.font_cinzel.clone(), 34.0 * TILE_SCALE),
                    TextColor(Color::WHITE.with_alpha(initial_alpha)),
                    Transform::from_translation(turn_counter_pos.extend(1.0)),
                ));

                // Unit name overlay with dark circle gradient backdrop (shown during wave appearance)
                root.spawn((
                    UnitNameOverlay { unit_id: unit.id },
                    Text2d::new(unit_name_text),
                    widget::text_font(assets.font_exo2.clone(), 16.0 * TILE_SCALE),
                    TextColor(Color::WHITE.with_alpha(0.0)),
                    TextLayout::justify(Justify::Center),
                    Transform::from_translation((body_offset + Vec2::new(0.0, 0.0)).extend(1.2)),
                ))
                .with_children(|n| {
                    n.spawn((
                        Sprite {
                            image: assets.unit_circle_gradient.clone(),
                            color: Color::WHITE.with_alpha(0.0),
                            ..default()
                        },
                        Transform::from_xyz(0.0, 0.0, -0.05),
                    ));
                });
            }

            // Status effect cycling icon
            root.spawn((
                UnitStatusIconSprite {
                    unit_id: unit.id,
                    fade_elapsed: 0.0,
                    active: false,
                },
                Sprite {
                    image: assets.letter_z_icon.clone(),
                    custom_size: Some(Vec2::splat(36.0 * TILE_SCALE)),
                    color: Color::WHITE.with_alpha(0.0),
                    ..default()
                },
                Transform::from_translation(
                    (body_offset + Vec2::new(26.0 * TILE_SCALE, -24.0 * TILE_SCALE)).extend(1.3),
                ),
            ));
        })
        .id()
}

/// Syncs unit transforms, animations (swap/push tweens, shake, chain pulse, appear/death/disappear, HP bars, turn counters, status icons).
pub fn sync_unit_visuals(
    time: Res<Time>,
    assets: Res<GameAssets>,
    mut battle: ResMut<BattleState>,
    mut root_q: Query<(&UnitRoot, &mut UnitVisualAnim, &mut Transform, &Children)>,
    mut body_q: Query<
        (&mut Transform, &Children),
        (
            With<UnitBodyVisual>,
            Without<UnitRoot>,
            Without<UnitHpFill>,
            Without<UnitStatusIconSprite>,
        ),
    >,
    mut sprite_q: Query<
        &mut Sprite,
        (
            Without<UnitHpFill>,
            Without<UnitStatusIconSprite>,
            Without<UnitGlowSprite>,
        ),
    >,
    mut glow_q: Query<
        &mut Sprite,
        (
            With<UnitGlowSprite>,
            Without<UnitHpFill>,
            Without<UnitStatusIconSprite>,
        ),
    >,
    mut hp_q: Query<
        (&mut UnitHpFill, &mut Sprite, &mut Transform),
        (
            Without<UnitRoot>,
            Without<UnitBodyVisual>,
            Without<UnitStatusIconSprite>,
        ),
    >,
    mut tc_q: Query<(&UnitTurnCounterText, &mut Text2d, &mut TextColor), Without<UnitNameOverlay>>,
    mut name_q: Query<
        (&UnitNameOverlay, &mut TextColor, Option<&Children>),
        Without<UnitTurnCounterText>,
    >,
    mut status_icon_q: Query<
        (&mut UnitStatusIconSprite, &mut Sprite, &mut Transform),
        (
            Without<UnitRoot>,
            Without<UnitBodyVisual>,
            Without<UnitHpFill>,
        ),
    >,
) {
    let dt = time.delta_secs();
    let dragging_unit = match &battle.phase {
        BattlePhase::PlayerDragging { unit, .. } => Some(*unit),
        BattlePhase::PlayerSnapping { unit, .. } => Some(*unit),
        BattlePhase::EnemyMoving { enemy, .. } => Some(*enemy),
        _ => None,
    };

    // Update status icon cycle timer (1.0s)
    let mut trigger_status_cycle = false;
    battle.status_icon_timer += dt;
    if battle.status_icon_timer >= 1.0 {
        battle.status_icon_timer -= 1.0;
        trigger_status_cycle = true;
    }

    for (root, mut anim, mut tf, children) in &mut root_q {
        let Some(unit) = battle.units.get(&root.unit_id).cloned() else {
            continue;
        };

        // 1. Update position tween if active
        if anim.tween_duration > 0.0 {
            anim.tween_elapsed += dt;
            let t = (anim.tween_elapsed / anim.tween_duration).clamp(0.0, 1.0);
            // Smooth sine ease
            let eased = 0.5 - 0.5 * (t * std::f32::consts::PI).cos();
            let pos = anim.tween_from.lerp(anim.tween_to, eased);
            if let Some(u_mut) = battle.units.get_mut(&root.unit_id) {
                u_mut.board_pos = pos;
            }
            let world = board_local_to_world(pos);
            tf.translation.x = world.x;
            tf.translation.y = world.y;
            if anim.tween_elapsed >= anim.tween_duration {
                anim.tween_duration = 0.0;
                anim.tween_spin = false;
            }
        } else {
            let world = board_local_to_world(unit.board_pos);
            tf.translation.x = world.x;
            tf.translation.y = world.y;
        }

        // Z ordering: active dragged/moving unit on top
        tf.translation.z = if dragging_unit == Some(root.unit_id) {
            10.0
        } else {
            5.0
        };

        // 2. Appear / Death / Disappear timers
        let mut tint_red = 0.0_f32;
        if let Some(mut t) = anim.appear_timer {
            t += dt;
            anim.alpha = (t / 0.5).clamp(0.0, 1.0);
            anim.name_alpha = anim.alpha;
            if t >= 2.0 {
                anim.appear_timer = None;
                anim.alpha = 1.0;
                anim.name_hiding = true;
            } else {
                anim.appear_timer = Some(t);
            }
        }
        if anim.name_hiding {
            anim.name_alpha = (anim.name_alpha - dt * 2.0).max(0.0);
            if anim.name_alpha <= 0.0 {
                anim.name_hiding = false;
            }
        }
        if let Some(mut t) = anim.death_timer {
            t += dt;
            if t < 0.2 {
                tint_red = (t / 0.2).clamp(0.0, 1.0);
                anim.alpha = 1.0;
            } else {
                tint_red = 1.0;
                anim.alpha = (1.0 - ((t - 0.2) / 0.8)).clamp(0.0, 1.0);
            }
            anim.death_timer = Some(t);
        }
        if let Some(mut t) = anim.disappear_timer {
            t += dt;
            anim.alpha = (1.0 - t).clamp(0.0, 1.0);
            anim.disappear_timer = Some(t);
        }

        // 3. Scale & Shake
        let is_dragged_player = matches!(
            battle.phase,
            BattlePhase::PlayerDragging { unit: u, .. } if u == root.unit_id
        );
        let is_hovered = battle.hovered_unit == Some(root.unit_id)
            && matches!(battle.phase, BattlePhase::PlayerIdle)
            && unit.is_player()
            && unit.can_act()
            && !unit.selection_disabled_by_tutorial;
        let in_chain = battle.possible_chained_units.contains(&root.unit_id);
        anim.chain_pulse = in_chain;

        anim.target_scale = if is_dragged_player {
            1.2
        } else if is_hovered {
            1.1
        } else {
            1.0
        };
        let scale_speed = 6.0;
        anim.current_scale +=
            (anim.target_scale - anim.current_scale) * (dt * scale_speed).min(1.0);

        let mut final_scale = anim.current_scale;
        if anim.chain_pulse {
            anim.chain_pulse_time += dt;
            let wave = (anim.chain_pulse_time * std::f32::consts::TAU / 0.6).sin() * 0.5 + 0.5;
            final_scale = 1.0 + wave * 0.1;
        } else {
            anim.chain_pulse_time = 0.0;
        }

        let mut rot_z = 0.0;
        if anim.shake_timer > 0.0 {
            anim.shake_timer = (anim.shake_timer - dt).max(0.0);
            let p = 1.0 - anim.shake_timer / 0.3;
            rot_z = (p * std::f32::consts::TAU).sin() * (5.0_f32).to_radians();
        } else if anim.tween_spin && anim.tween_duration > 0.0 {
            let t = (anim.tween_elapsed / anim.tween_duration).clamp(0.0, 1.0);
            rot_z = -t * std::f32::consts::TAU;
        }

        let body_color = Color::srgba(
            1.0 - tint_red * 0.2,
            1.0 - tint_red * 0.65,
            1.0 - tint_red * 0.65,
            if unit.selection_disabled_by_tutorial {
                anim.alpha * 0.55
            } else {
                anim.alpha
            },
        );
        let glow_base = if unit.is_player() {
            ui_palette::PLAYER_GLOW
        } else {
            ui_palette::ENEMY_GLOW
        };

        for child in children.iter() {
            if let Ok((mut body_tf, body_children)) = body_q.get_mut(child) {
                body_tf.scale = Vec3::splat(final_scale);
                body_tf.rotation = Quat::from_rotation_z(rot_z);
                for bchild in body_children.iter() {
                    if let Ok(mut sp) = sprite_q.get_mut(bchild) {
                        sp.color = body_color;
                    }
                    if let Ok(mut gsp) = glow_q.get_mut(bchild) {
                        gsp.color = glow_base.with_alpha(anim.alpha);
                    }
                }
            } else if let Ok(mut sp) = sprite_q.get_mut(child) {
                sp.color = Color::WHITE.with_alpha(anim.alpha);
            }
        }
    }

    // 4. Update HP bars smoothly
    for (mut hp, mut sprite, mut tf) in &mut hp_q {
        if let Some(unit) = battle.units.get(&hp.unit_id) {
            let target_ratio = (unit.current_stats.health as f32 / unit.max_health().max(1) as f32)
                .clamp(0.0, 1.0);
            hp.current_ratio += (target_ratio - hp.current_ratio) * (dt * 8.0).min(1.0);
            let width = (hp.max_width * hp.current_ratio).max(0.0);
            sprite.custom_size = Some(Vec2::new(width, 7.0 * TILE_SCALE));
            // Align left edge with HP bar bg
            let bg_x = if unit.is_2x2() {
                20.0 * TILE_SCALE
            } else {
                -13.0 * TILE_SCALE
            };
            tf.translation.x = bg_x - (hp.max_width - width) * 0.5;
            if let Some((_, anim, _, _)) =
                root_q.iter().find(|(r, _, _, _)| r.unit_id == hp.unit_id)
            {
                sprite.color = Color::WHITE.with_alpha(anim.alpha);
            }
        }
    }

    // 5. Update enemy turn counter & name overlays
    for (tc, mut text, mut color) in &mut tc_q {
        if let Some(unit) = battle.units.get(&tc.unit_id) {
            let s = unit.turn_counter.to_string();
            if text.0 != s {
                text.0 = s;
            }
            if let Some((_, anim, _, _)) =
                root_q.iter().find(|(r, _, _, _)| r.unit_id == tc.unit_id)
            {
                color.0 = Color::WHITE.with_alpha(anim.alpha);
            }
        }
    }
    for (nm, mut color, children) in &mut name_q {
        if let Some((_, anim, _, _)) = root_q.iter().find(|(r, _, _, _)| r.unit_id == nm.unit_id) {
            color.0 = Color::WHITE.with_alpha(anim.name_alpha);
            if let Some(ch) = children {
                for c in ch.iter() {
                    if let Ok(mut sp) = sprite_q.get_mut(c) {
                        sp.color = Color::WHITE.with_alpha(anim.name_alpha * 0.753);
                    }
                }
            }
        }
    }

    // 6. Status effect cycling icon animation
    let BattleState {
        units,
        status_icon_indices,
        ..
    } = &mut *battle;
    for (mut icon, mut sprite, mut tf) in &mut status_icon_q {
        let Some(unit) = units.get(&icon.unit_id) else {
            continue;
        };
        if trigger_status_cycle && unit.is_alive() && !unit.status_effects.is_empty() {
            let idx = status_icon_indices.entry(icon.unit_id).or_insert(0);
            if *idx >= unit.status_effects.len() {
                *idx = 0;
            }
            let se_id = unit.status_effects[*idx].id;
            *idx = (*idx + 1) % unit.status_effects.len();

            if let Some(image) = assets.status_effect_icon(se_id) {
                sprite.image = image;
                icon.active = true;
                icon.fade_elapsed = 0.0;
            }
        }

        if icon.active {
            icon.fade_elapsed += dt;
            let base_y = unit_visual_offset_world(unit.is_2x2()).y - 24.0 * TILE_SCALE;
            let (alpha, dy) = if icon.fade_elapsed < 0.1 {
                (icon.fade_elapsed / 0.1, 0.0)
            } else if icon.fade_elapsed < 0.5 {
                (1.0, 0.0)
            } else if icon.fade_elapsed < 1.0 {
                let p = (icon.fade_elapsed - 0.5) / 0.5;
                (1.0 - p, p * 40.0 * TILE_SCALE)
            } else {
                icon.active = false;
                (0.0, 0.0)
            };
            sprite.color = Color::WHITE.with_alpha(alpha);
            tf.translation.y = base_y + dy;
        }
    }
}

/// Renders dynamic overlays (chain preview lines, movement trails, delayed skill highlights, tutorial guides) via gizmos/sprites.
pub fn draw_battle_overlays(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    mut battle: ResMut<BattleState>,
    mut gizmos: Gizmos,
    existing_overlays: Query<Entity, With<DynamicOverlaySprite>>,
) {
    // Decay trail points smoothly when not dragging/moving
    let is_moving = matches!(
        battle.phase,
        BattlePhase::PlayerDragging { .. } | BattlePhase::EnemyMoving { .. }
    );
    if !is_moving && !battle.trail_points.is_empty() {
        battle.trail_fade_timer += time.delta_secs();
        if battle.trail_fade_timer >= 0.03 {
            battle.trail_fade_timer = 0.0;
            battle.trail_points.remove(0);
        }
    }

    // Clear and respawn lightweight dynamic overlay sprites (chain lines, delayed highlights, tutorial guides)
    for e in &existing_overlays {
        commands.entity(e).despawn();
    }

    // 1. Tutorial guide markers (`board_guide.png`)
    if battle.battle_def.is_tutorial {
        let pulse = 1.0 + (time.elapsed_secs() * 3.5).sin() * 0.04;
        for &c in tutorial_guide_cells(battle.current_wave) {
            let world = cell_to_world(c);
            commands.spawn((
                DespawnOnExit(Screen::Gameplay),
                DynamicOverlaySprite,
                Pickable::IGNORE,
                Sprite {
                    image: assets.guide_sprite.clone(),
                    ..default()
                },
                Transform::from_translation(world.extend(2.0)).with_scale(Vec3::splat(pulse)),
            ));
        }
    }

    // 2. Chain preview lines (wide translucent crimson bars matching `chain_previewer_line2d.tscn` width 60px)
    for &(from, to) in &battle.preview_lines {
        let a = cell_to_world(from);
        let b = cell_to_world(to);
        let diff = b - a;
        let len = diff.length();
        if len > 1.0 {
            let mid = (a + b) * 0.5;
            let angle = diff.y.atan2(diff.x);
            commands.spawn((
                DespawnOnExit(Screen::Gameplay),
                DynamicOverlaySprite,
                Pickable::IGNORE,
                Sprite {
                    color: ui_palette::CHAIN_PREVIEW,
                    custom_size: Some(Vec2::new(len + HALF_TILE * 0.4, 56.0 * TILE_SCALE)),
                    ..default()
                },
                Transform {
                    translation: mid.extend(2.5),
                    rotation: Quat::from_rotation_z(angle),
                    scale: Vec3::ONE,
                },
            ));
        }
    }

    // 3. Delayed skill highlights (`board_cell_highlight.png`, pulsing bounce every 1.0s)
    let cycle = time.elapsed_secs() % 1.0;
    let bounce_scale = if cycle < 0.7 {
        1.0
    } else if cycle < 0.8 {
        1.0 + (cycle - 0.7) / 0.1 * 0.1
    } else if cycle < 0.9 {
        1.1 - (cycle - 0.8) / 0.1 * 0.1
    } else {
        1.0
    };
    for cells in battle.delayed_highlights.values() {
        for &c in cells {
            let world = cell_to_world(c);
            commands.spawn((
                DespawnOnExit(Screen::Gameplay),
                DynamicOverlaySprite,
                Pickable::IGNORE,
                Sprite {
                    image: assets.cell_highlight.clone(),
                    color: ui_palette::DELAYED_SKILL_HIGHLIGHT,
                    ..default()
                },
                Transform::from_translation(world.extend(3.0))
                    .with_scale(Vec3::splat(bounce_scale)),
            ));
        }
    }

    // 4. Movement trail (`Trail2D`) rendered with smooth gizmo segments + circles
    if battle.trail_points.len() >= 2 {
        let base_color = if battle.trail_is_player {
            ui_palette::PLAYER_GLOW
        } else {
            ui_palette::ENEMY_GLOW
        };
        let n = battle.trail_points.len();
        for i in 0..(n - 1) {
            let t = (i + 1) as f32 / n as f32;
            let col = base_color.with_alpha(t * 0.75);
            let p0 = board_local_to_world(battle.trail_points[i]);
            let p1 = board_local_to_world(battle.trail_points[i + 1]);
            gizmos.line_2d(p0, p1, col);
            let perp = (p1 - p0).perp().normalize_or_zero();
            for offset in [-5.0, -2.5, 2.5, 5.0] {
                gizmos.line_2d(p0 + perp * offset, p1 + perp * offset, col);
            }
        }
    }
}

pub fn weapon_hit_sfx(assets: &GameAssets, weapon: WeaponType) -> (Handle<AudioSource>, f32) {
    let sfx = match weapon {
        WeaponType::Sword => assets.sfx_sword_hit.clone(),
        WeaponType::Gun => assets.sfx_gun_hit.clone(),
        WeaponType::Spear => assets.sfx_spear_hit.clone(),
        WeaponType::Staff => assets.sfx_staff_hit.clone(),
    };
    (sfx, weapon.hit_sfx_volume_db())
}
