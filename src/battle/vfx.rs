use bevy::prelude::*;
use rand::Rng;

use crate::assets::GameAssets;
use crate::data::battle::PincerOrientation;
use crate::data::skills::SkillEffectKind;
use crate::data::status_effects::StatusParticleKind;
use crate::screens::Screen;
use crate::theme::prelude::*;

use super::BattleSystems;

use super::grid::{HALF_TILE, TILE_SCALE, TILE_SIZE, UnitId, board_local_to_world, cell_to_world};
use super::state::BattleState;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (update_vfx_systems, emit_status_effect_particles)
            .chain()
            .in_set(BattleSystems::Vfx),
    );
}

/// Sprite sheet animation component (used for `hit_cross`, `chomp`, `gun`, `hit_simple`, `sweep`).
#[derive(Component)]
pub struct AnimatedVfx {
    pub frames: Vec<usize>,
    pub frame_index: usize,
    pub timer: f32,
    pub frame_duration: f32,
}

/// Floating damage or heal number (`units/ui/damage_numbers.tscn`).
#[derive(Component)]
pub struct FloatingDamageNumber {
    pub start_y: f32,
    pub elapsed: f32,
    pub duration: f32,
}

/// Pincer highlight sprite (`board/highlights/pincer_highlight.tscn`).
#[derive(Component)]
pub struct PincerHighlightVfx {
    pub elapsed: f32,
    pub base_color: Color,
}

/// Flying particle arc (`skills/effects/particle_arc.gd`).
#[derive(Component)]
pub struct ParticleArcVfx {
    pub start_world: Vec2,
    pub end_world: Vec2,
    pub arc_height: f32,
    pub elapsed: f32,
    pub duration: f32,
    pub color: Color,
    pub spawn_accum: f32,
    pub texture: Handle<Image>,
    pub scale: f32,
}

/// Simple CPU particle matching Godot `CPUParticles2D` (heal, antidote, death, status effects, victory).
#[derive(Component)]
pub struct SimpleParticle {
    pub velocity: Vec2,
    pub gravity: Vec2,
    pub damping: f32,
    pub elapsed: f32,
    pub lifetime: f32,
    pub start_color: Color,
    pub end_color: Color,
    pub start_scale: f32,
    pub peak_scale: f32,
    pub end_scale: f32,
    pub angular_vel: f32,
}

/// Skill activation popup banner over a unit (`units/ui/activated_skill_margin_container.tscn`).
#[derive(Component)]
pub struct SkillPopupVfx {
    pub elapsed: f32,
    pub duration: f32,
}

/// Unit visual animation state attached to every unit's root entity.
#[derive(Component)]
pub struct UnitVisualAnim {
    pub unit_id: UnitId,
    // Position tween (swap / push)
    pub tween_from: Vec2,
    pub tween_to: Vec2,
    pub tween_elapsed: f32,
    pub tween_duration: f32,
    pub tween_spin: bool,
    // Scale & shake
    pub shake_timer: f32,
    pub chain_pulse: bool,
    pub chain_pulse_time: f32,
    pub target_scale: f32,
    pub current_scale: f32,
    // Appear / death / disappear
    pub alpha: f32,
    pub appear_timer: Option<f32>,
    pub death_timer: Option<f32>,
    pub disappear_timer: Option<f32>,
    pub name_alpha: f32,
    pub name_hiding: bool,
    // Status effect particle emitter accumulator
    pub status_particle_accum: f32,
}

impl UnitVisualAnim {
    pub fn new(unit_id: UnitId, initial_alpha: f32) -> Self {
        Self {
            unit_id,
            tween_from: Vec2::ZERO,
            tween_to: Vec2::ZERO,
            tween_elapsed: 0.0,
            tween_duration: 0.0,
            tween_spin: false,
            shake_timer: 0.0,
            chain_pulse: false,
            chain_pulse_time: 0.0,
            target_scale: 1.0,
            current_scale: 1.0,
            alpha: initial_alpha,
            appear_timer: None,
            death_timer: None,
            disappear_timer: None,
            name_alpha: 0.0,
            name_hiding: false,
            status_particle_accum: 0.0,
        }
    }

    pub fn start_move_tween(&mut self, from: Vec2, to: Vec2, speed: f32, spin: bool) {
        let dist = from.distance(to);
        if dist < 0.5 {
            self.tween_duration = 0.0;
            return;
        }
        self.tween_from = from;
        self.tween_to = to;
        self.tween_elapsed = 0.0;
        self.tween_duration = (dist / speed.max(1.0)).max(0.05);
        self.tween_spin = spin;
    }
}

pub fn spawn_attack_hit_vfx(commands: &mut Commands, assets: &GameAssets, world_pos: Vec2) {
    let mut rng = rand::rng();
    let angle = rng.random_range(0.0..std::f32::consts::TAU);
    let flip_x = rng.random::<bool>();
    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Sprite {
            image: assets.vfx_hit_cross.clone(),
            texture_atlas: Some(TextureAtlas {
                layout: assets.vfx_hit_cross_layout.clone(),
                index: 0,
            }),
            color: Color::srgba(0.0196078, 0.862745, 1.0, 1.0),
            flip_x,
            ..default()
        },
        Transform {
            translation: world_pos.extend(15.0),
            rotation: Quat::from_rotation_z(angle),
            scale: Vec3::splat(0.175 * TILE_SCALE),
        },
        AnimatedVfx {
            frames: vec![0, 1, 2, 3, 4, 5, 6],
            frame_index: 0,
            timer: 0.0,
            frame_duration: 1.0 / 16.0,
        },
    ));
}

pub fn spawn_static_skill_vfx(
    commands: &mut Commands,
    assets: &GameAssets,
    kind: SkillEffectKind,
    world_pos: Vec2,
) {
    let (image, layout, frames, fps, scale, color) = match kind {
        SkillEffectKind::Chomp => (
            assets.vfx_chomp.clone(),
            assets.vfx_chomp_layout.clone(),
            vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13],
            16.0,
            0.4 * TILE_SCALE,
            Color::srgba(0.780392, 0.968627, 0.94902, 1.0),
        ),
        SkillEffectKind::Shooting => (
            assets.vfx_gun.clone(),
            assets.vfx_gun_layout.clone(),
            vec![0, 1, 2, 3, 4, 5],
            12.0,
            0.5 * TILE_SCALE,
            Color::srgba(1.0, 0.976471, 0.443137, 1.0),
        ),
        SkillEffectKind::SimpleHit | SkillEffectKind::SimpleSpear => (
            assets.vfx_hit_simple.clone(),
            assets.vfx_hit_simple_layout.clone(),
            vec![0, 1, 2, 3, 4, 5],
            12.0,
            0.25 * TILE_SCALE,
            Color::srgba(0.498039, 0.827451, 0.901961, 1.0),
        ),
        SkillEffectKind::Sweep => (
            assets.vfx_sweep.clone(),
            assets.vfx_sweep_layout.clone(),
            vec![0, 1, 2, 3, 4, 5, 6, 7],
            16.0,
            0.5 * TILE_SCALE,
            Color::srgba(0.780392, 0.968627, 0.94902, 1.0),
        ),
        _ => return,
    };

    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Sprite {
            image,
            texture_atlas: Some(TextureAtlas {
                layout,
                index: frames[0],
            }),
            color,
            ..default()
        },
        Transform {
            translation: world_pos.extend(16.0),
            scale: Vec3::splat(scale),
            ..default()
        },
        AnimatedVfx {
            frames,
            frame_index: 0,
            timer: 0.0,
            frame_duration: 1.0 / fps,
        },
    ));
}

pub fn spawn_particle_arc(
    commands: &mut Commands,
    assets: &GameAssets,
    start_world: Vec2,
    end_world: Vec2,
    is_antidote: bool,
) {
    let (texture, color, scale) = if is_antidote {
        (
            assets.vfx_circle_01.clone(),
            Color::srgba(0.498039, 0.827451, 0.901961, 1.0),
            0.13 * TILE_SCALE,
        )
    } else {
        (
            assets.vfx_spotlight.clone(),
            Color::srgba(0.607843, 0.835294, 0.278431, 1.0),
            0.45 * TILE_SCALE,
        )
    };

    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Transform::from_translation(start_world.extend(17.0)),
        ParticleArcVfx {
            start_world,
            end_world,
            arc_height: TILE_SIZE,
            elapsed: 0.0,
            duration: 0.2,
            color,
            spawn_accum: 0.0,
            texture,
            scale,
        },
    ));
}

pub fn spawn_heal_burst(
    commands: &mut Commands,
    assets: &GameAssets,
    world_pos: Vec2,
    is_antidote: bool,
) {
    let mut rng = rand::rng();
    for _ in 0..12 {
        let offset = if is_antidote {
            let a = rng.random_range(0.0..std::f32::consts::TAU);
            let r = rng.random_range(0.0..16.0);
            Vec2::new(a.cos() * r, a.sin() * r)
        } else {
            Vec2::new(rng.random_range(-50.0..50.0), rng.random_range(-50.0..50.0))
        };
        let velocity = if is_antidote {
            let a = rng.random_range(0.0..std::f32::consts::TAU);
            Vec2::new(a.cos(), a.sin()) * rng.random_range(60.0..110.0)
        } else {
            Vec2::new(rng.random_range(-15.0..15.0), rng.random_range(20.0..50.0))
        };
        let gravity = if is_antidote {
            Vec2::ZERO
        } else {
            Vec2::new(0.0, 98.0) // Bevy +Y is up (Godot gravity (0,-98))
        };
        let texture = if is_antidote {
            assets.vfx_circle_01.clone()
        } else {
            assets.vfx_spotlight.clone()
        };
        let peak_scale = if is_antidote { 0.13 } else { 0.5 };
        commands.spawn((
            DespawnOnExit(Screen::Gameplay),
            Sprite {
                image: texture,
                color: Color::srgba(0.498039, 0.827451, 0.901961, 0.95),
                ..default()
            },
            Transform::from_translation((world_pos + offset).extend(18.0))
                .with_scale(Vec3::splat(peak_scale * 0.2)),
            SimpleParticle {
                velocity,
                gravity,
                damping: 0.0,
                elapsed: 0.0,
                lifetime: rng.random_range(0.85..1.05),
                start_color: Color::srgba(0.498039, 0.827451, 0.901961, 1.0),
                end_color: Color::srgba(0.607843, 0.835294, 0.278431, 0.0),
                start_scale: peak_scale * 0.2,
                peak_scale,
                end_scale: 0.0,
                angular_vel: 0.0,
            },
        ));
    }
}

pub fn spawn_death_burst(commands: &mut Commands, assets: &GameAssets, world_pos: Vec2) {
    let mut rng = rand::rng();
    for _ in 0..48 {
        let a = rng.random_range(0.0..std::f32::consts::TAU);
        let r = rng.random_range(0.0..48.0);
        let speed = rng.random_range(160.0..420.0);
        commands.spawn((
            DespawnOnExit(Screen::Gameplay),
            Sprite {
                image: assets.vfx_star_02.clone(),
                color: Color::srgba(0.961426, 0.221579, 0.221579, 1.0),
                ..default()
            },
            Transform::from_translation(
                (world_pos + Vec2::new(a.cos() * r, a.sin() * r)).extend(18.0),
            )
            .with_scale(Vec3::splat(0.125)),
            SimpleParticle {
                velocity: Vec2::new(a.cos(), a.sin()) * speed,
                gravity: Vec2::new(0.0, 260.0),
                damping: 350.0,
                elapsed: 0.0,
                lifetime: rng.random_range(0.8..1.45),
                start_color: Color::srgba(0.961426, 0.221579, 0.221579, 1.0),
                end_color: Color::srgba(0.92627, 0.539029, 0.0470371, 0.0),
                start_scale: 0.14,
                peak_scale: 0.14,
                end_scale: 0.0,
                angular_vel: rng.random_range(-4.0..4.0),
            },
        ));
    }
}

pub fn spawn_damage_number(
    commands: &mut Commands,
    assets: &GameAssets,
    world_pos: Vec2,
    value: i32,
) {
    if value == 0 {
        return;
    }
    let color = if value < 0 {
        ui_palette::HEAL_NUMBER
    } else {
        Color::WHITE
    };
    let start_y = world_pos.y + 32.0 * TILE_SCALE;
    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Text2d::new(value.abs().to_string()),
        widget::text_font(assets.font_cinzel.clone(), 44.0 * TILE_SCALE),
        TextColor(color),
        Transform::from_translation(Vec3::new(world_pos.x, start_y, 25.0))
            .with_scale(Vec3::splat(0.3)),
        FloatingDamageNumber {
            start_y,
            elapsed: 0.0,
            duration: 1.0,
        },
    ));
}

/// Total outer glow overhang added to `N * TILE_SIZE` on straight pincer highlights
/// (`18 px` on each side of the `164×164` 9-slice source texture).
const PINCER_HIGHLIGHT_OVERHANG: f32 = 36.0;
/// Corner inset for 9-slicing `pincer_highlight.png` (covers the `18 px` glow + rounded corner).
const PINCER_HIGHLIGHT_SLICE_BORDER: f32 = 48.0;

pub fn spawn_pincer_highlight(
    commands: &mut Commands,
    assets: &GameAssets,
    orientation: PincerOrientation,
    pincer_size: usize,
    start_cell: IVec2,
    end_cell: IVec2,
    is_player: bool,
) {
    let base_color = if is_player {
        ui_palette::PLAYER_PINCER
    } else {
        ui_palette::ENEMY_PINCER
    };

    let start_local = super::grid::cell_to_board_local(start_cell);
    let end_local = super::grid::cell_to_board_local(end_cell);

    let (sprite, world_pos, rotation_z) = match orientation {
        PincerOrientation::Horizontal | PincerOrientation::Vertical => {
            let mid = board_local_to_world((start_local + end_local) * 0.5);
            let span = pincer_size.max(1) as f32 * TILE_SIZE + PINCER_HIGHLIGHT_OVERHANG;
            let thickness = TILE_SIZE + PINCER_HIGHLIGHT_OVERHANG;
            let size = if orientation == PincerOrientation::Vertical {
                Vec2::new(thickness, span)
            } else {
                Vec2::new(span, thickness)
            };
            let sprite = Sprite {
                image: assets.pincer_highlight.clone(),
                image_mode: SpriteImageMode::Sliced(TextureSlicer {
                    border: BorderRect {
                        min_inset: Vec2::splat(PINCER_HIGHLIGHT_SLICE_BORDER),
                        max_inset: Vec2::splat(PINCER_HIGHLIGHT_SLICE_BORDER),
                    },
                    center_scale_mode: SliceScaleMode::Stretch,
                    sides_scale_mode: SliceScaleMode::Stretch,
                    max_corner_scale: 1.0,
                }),
                custom_size: Some(size),
                color: base_color.with_alpha(0.0),
                ..default()
            };
            (sprite, mid, 0.0)
        }
        PincerOrientation::TopLeftCorner => {
            let corner_local = Vec2::new(
                start_local.x.min(end_local.x),
                start_local.y.max(end_local.y),
            );
            let pos = board_local_to_world(corner_local + Vec2::new(HALF_TILE, -HALF_TILE));
            let sprite = Sprite {
                image: assets.pincer_highlight_corner.clone(),
                color: base_color.with_alpha(0.0),
                ..default()
            };
            (sprite, pos, 0.0)
        }
        PincerOrientation::TopRightCorner => {
            let corner_local = Vec2::new(
                start_local.x.max(end_local.x),
                start_local.y.max(end_local.y),
            );
            let pos = board_local_to_world(corner_local + Vec2::new(-HALF_TILE, -HALF_TILE));
            // Godot +90 deg CW -> Bevy -90 deg CCW
            let sprite = Sprite {
                image: assets.pincer_highlight_corner.clone(),
                color: base_color.with_alpha(0.0),
                ..default()
            };
            (sprite, pos, -std::f32::consts::FRAC_PI_2)
        }
        PincerOrientation::BottomRightCorner => {
            let corner_local = Vec2::new(
                start_local.x.max(end_local.x),
                start_local.y.min(end_local.y),
            );
            let pos = board_local_to_world(corner_local + Vec2::new(-HALF_TILE, HALF_TILE));
            let sprite = Sprite {
                image: assets.pincer_highlight_corner.clone(),
                color: base_color.with_alpha(0.0),
                ..default()
            };
            (sprite, pos, std::f32::consts::PI)
        }
        PincerOrientation::BottomLeftCorner => {
            let corner_local = Vec2::new(
                start_local.x.min(end_local.x),
                start_local.y.min(end_local.y),
            );
            let pos = board_local_to_world(corner_local + Vec2::new(HALF_TILE, HALF_TILE));
            // Godot -90 deg CCW -> Bevy +90 deg CCW
            let sprite = Sprite {
                image: assets.pincer_highlight_corner.clone(),
                color: base_color.with_alpha(0.0),
                ..default()
            };
            (sprite, pos, std::f32::consts::FRAC_PI_2)
        }
    };

    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        sprite,
        Transform {
            translation: world_pos.extend(14.0),
            rotation: Quat::from_rotation_z(rotation_z),
            scale: Vec3::ONE,
        },
        PincerHighlightVfx {
            elapsed: 0.0,
            base_color,
        },
    ));
}

pub fn spawn_skill_popup(
    commands: &mut Commands,
    assets: &GameAssets,
    world_pos: Vec2,
    lines: Vec<String>,
    is_player: bool,
    z_order: f32,
) {
    if lines.is_empty() {
        return;
    }
    let text = lines.join("\n");
    let border_color = if is_player {
        ui_palette::BUTTON_BORDER
    } else {
        ui_palette::ENEMY_GLOW
    };
    let panel_width = ((lines.iter().map(|l| l.len()).max().unwrap_or(10) as f32 * 11.5 + 32.0)
        .clamp(160.0, 320.0))
        * TILE_SCALE;
    let panel_height = (lines.len() as f32 * 28.0 + 18.0) * TILE_SCALE;

    // Keep popup inside viewport horizontally & vertically
    let half_w = ui_palette::WORLD_WIDTH * 0.5 - 20.0 * TILE_SCALE;
    let x = world_pos
        .x
        .clamp(-half_w + panel_width * 0.5, half_w - panel_width * 0.5);
    let y = (world_pos.y + 52.0 * TILE_SCALE).clamp(-420.0 * TILE_SCALE, 320.0 * TILE_SCALE);

    commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            Sprite {
                color: Color::srgba(0.047, 0.031, 0.165, 0.88),
                custom_size: Some(Vec2::new(panel_width, panel_height)),
                ..default()
            },
            Transform::from_translation(Vec3::new(x, y, 22.0 + z_order * 0.1)),
            SkillPopupVfx {
                elapsed: 0.0,
                duration: 1.5,
            },
        ))
        .with_children(|parent| {
            // Top/bottom accent bars
            parent.spawn((
                Sprite {
                    color: border_color,
                    custom_size: Some(Vec2::new(panel_width, 3.0)),
                    ..default()
                },
                Transform::from_xyz(0.0, panel_height * 0.5 - 1.5, 0.05),
            ));
            parent.spawn((
                Sprite {
                    color: border_color,
                    custom_size: Some(Vec2::new(panel_width, 3.0)),
                    ..default()
                },
                Transform::from_xyz(0.0, -panel_height * 0.5 + 1.5, 0.05),
            ));
            parent.spawn((
                Text2d::new(text),
                widget::text_font(assets.font_exo2.clone(), 18.0 * TILE_SCALE),
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Center),
                Transform::from_xyz(0.0, 0.0, 0.1),
            ));
        });
}

pub fn update_vfx_systems(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    mut anim_q: Query<(Entity, &mut AnimatedVfx, &mut Sprite)>,
    mut dmg_q: Query<(
        Entity,
        &mut FloatingDamageNumber,
        &mut Transform,
        &mut TextColor,
    )>,
    mut pincer_q: Query<
        (Entity, &mut PincerHighlightVfx, &mut Transform, &mut Sprite),
        (Without<AnimatedVfx>, Without<FloatingDamageNumber>),
    >,
    mut arc_q: Query<(Entity, &mut ParticleArcVfx)>,
    mut part_q: Query<
        (Entity, &mut SimpleParticle, &mut Transform, &mut Sprite),
        (
            Without<AnimatedVfx>,
            Without<FloatingDamageNumber>,
            Without<PincerHighlightVfx>,
        ),
    >,
    mut popup_q: Query<
        (Entity, &mut SkillPopupVfx, &mut Sprite),
        (
            Without<AnimatedVfx>,
            Without<PincerHighlightVfx>,
            Without<SimpleParticle>,
        ),
    >,
) {
    let dt = time.delta_secs();

    for (entity, mut anim, mut sprite) in &mut anim_q {
        anim.timer += dt;
        while anim.timer >= anim.frame_duration {
            anim.timer -= anim.frame_duration;
            anim.frame_index += 1;
            if anim.frame_index >= anim.frames.len() {
                commands.entity(entity).despawn();
                break;
            } else if let Some(atlas) = sprite.texture_atlas.as_mut() {
                atlas.index = anim.frames[anim.frame_index];
            }
        }
    }

    for (entity, mut dmg, mut tf, mut color) in &mut dmg_q {
        dmg.elapsed += dt;
        let t = (dmg.elapsed / dmg.duration).clamp(0.0, 1.0);
        let scale = if dmg.elapsed < 0.2 {
            0.3 + (dmg.elapsed / 0.2) * 0.8
        } else if dmg.elapsed < 0.4 {
            1.1 - ((dmg.elapsed - 0.2) / 0.2) * 0.1
        } else {
            1.0
        };
        tf.scale = Vec3::splat(scale);
        tf.translation.y = dmg.start_y + t * 140.0 * TILE_SCALE;
        let alpha = if dmg.elapsed > 0.8 {
            1.0 - ((dmg.elapsed - 0.8) / 0.2).clamp(0.0, 1.0)
        } else {
            1.0
        };
        color.0 = color.0.with_alpha(alpha);
        if dmg.elapsed >= dmg.duration {
            commands.entity(entity).despawn();
        }
    }

    for (entity, mut ph, mut tf, mut sprite) in &mut pincer_q {
        ph.elapsed += dt;
        let alpha = if ph.elapsed < 0.3 {
            (ph.elapsed / 0.3) * 0.753
        } else if ph.elapsed < 1.0 {
            0.753
        } else {
            (1.0 - ((ph.elapsed - 1.0) / 0.3).clamp(0.0, 1.0)) * 0.753
        };
        let scale = if ph.elapsed < 1.0 {
            1.0
        } else {
            1.0 + ((ph.elapsed - 1.0) / 0.3).clamp(0.0, 1.0) * 0.1
        };
        sprite.color = ph.base_color.with_alpha(alpha);
        tf.scale = Vec3::splat(scale);
        if ph.elapsed >= 1.3 {
            commands.entity(entity).despawn();
        }
    }

    let mut rng = rand::rng();
    for (entity, mut arc) in &mut arc_q {
        arc.elapsed += dt;
        let t = (arc.elapsed / arc.duration).clamp(0.0, 1.0);
        let linear = arc.start_world.lerp(arc.end_world, t);
        let dir = (arc.end_world - arc.start_world).normalize_or_zero();
        let perp = Vec2::new(-dir.y, dir.x);
        let height = (t * std::f32::consts::PI).sin() * arc.arc_height;
        let pos = linear + perp * height;

        arc.spawn_accum += dt;
        while arc.spawn_accum >= 0.008 {
            arc.spawn_accum -= 0.008;
            let jitter = Vec2::new(rng.random_range(-10.0..10.0), rng.random_range(-10.0..10.0));
            commands.spawn((
                DespawnOnExit(Screen::Gameplay),
                Sprite {
                    image: arc.texture.clone(),
                    color: arc.color,
                    ..default()
                },
                Transform::from_translation((pos + jitter).extend(17.5))
                    .with_scale(Vec3::splat(arc.scale)),
                SimpleParticle {
                    velocity: Vec2::new(
                        rng.random_range(-20.0..20.0),
                        rng.random_range(10.0..40.0),
                    ),
                    gravity: Vec2::new(0.0, 49.0),
                    damping: 0.0,
                    elapsed: 0.0,
                    lifetime: 0.35,
                    start_color: arc.color,
                    end_color: arc.color.with_alpha(0.0),
                    start_scale: arc.scale * 0.5,
                    peak_scale: arc.scale,
                    end_scale: 0.0,
                    angular_vel: 0.0,
                },
            ));
        }

        if arc.elapsed >= arc.duration {
            commands.entity(entity).despawn();
        }
    }

    for (entity, mut p, mut tf, mut sprite) in &mut part_q {
        p.elapsed += dt;
        if p.elapsed >= p.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let grav = p.gravity;
        p.velocity += grav * dt;
        if p.damping > 0.0 {
            let speed = p.velocity.length();
            let new_speed = (speed - p.damping * dt).max(0.0);
            if speed > 0.001 {
                p.velocity = p.velocity / speed * new_speed;
            }
        }
        tf.translation.x += p.velocity.x * dt;
        tf.translation.y += p.velocity.y * dt;
        if p.angular_vel != 0.0 {
            tf.rotate_z(p.angular_vel * dt);
        }

        let t = (p.elapsed / p.lifetime).clamp(0.0, 1.0);
        let scale = if t < 0.25 {
            p.start_scale + (p.peak_scale - p.start_scale) * (t / 0.25)
        } else {
            p.peak_scale + (p.end_scale - p.peak_scale) * ((t - 0.25) / 0.75)
        };
        tf.scale = Vec3::splat(scale.max(0.001));

        let c0 = p.start_color.to_srgba();
        let c1 = p.end_color.to_srgba();
        sprite.color = Color::srgba(
            c0.red + (c1.red - c0.red) * t,
            c0.green + (c1.green - c0.green) * t,
            c0.blue + (c1.blue - c0.blue) * t,
            c0.alpha + (c1.alpha - c0.alpha) * t,
        );
    }

    for (entity, mut popup, mut sprite) in &mut popup_q {
        popup.elapsed += dt;
        let alpha = if popup.elapsed < 0.2 {
            (popup.elapsed / 0.2) * 0.88
        } else if popup.elapsed < 1.0 {
            0.88
        } else {
            (1.0 - ((popup.elapsed - 1.0) / 0.4).clamp(0.0, 1.0)) * 0.88
        };
        sprite.color = sprite.color.with_alpha(alpha);
        if popup.elapsed >= popup.duration {
            commands.entity(entity).despawn();
        }
    }

    let _ = assets;
}

/// Emits ongoing status effect particles on alive units (Burn, Poison, Sleep, Paralyze, Regenerate).
pub fn emit_status_effect_particles(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    battle: Res<BattleState>,
    mut anim_q: Query<&mut UnitVisualAnim>,
) {
    let dt = time.delta_secs();
    let mut rng = rand::rng();

    for mut anim in &mut anim_q {
        let Some(unit) = battle.units.get(&anim.unit_id) else {
            continue;
        };
        if !unit.is_alive() || unit.status_effects.is_empty() {
            continue;
        }
        anim.status_particle_accum += dt;
        if anim.status_particle_accum < 0.45 {
            continue;
        }
        anim.status_particle_accum = 0.0;

        let world_pos =
            cell_to_world(unit.cell) + super::grid::unit_visual_offset_world(unit.is_2x2());

        let mut spawned_kinds = Vec::new();
        for effect in &unit.status_effects {
            let kind = effect.def().particles;
            if kind == StatusParticleKind::None || spawned_kinds.contains(&kind) {
                continue;
            }
            spawned_kinds.push(kind);
            match kind {
                StatusParticleKind::Burn => {
                    let off =
                        Vec2::new(rng.random_range(-24.0..24.0), rng.random_range(-20.0..12.0));
                    commands.spawn((
                        DespawnOnExit(Screen::Gameplay),
                        Sprite {
                            image: assets.vfx_spotlight.clone(),
                            color: Color::srgba(1.0, 0.42, 0.08, 0.95),
                            ..default()
                        },
                        Transform::from_translation((world_pos + off).extend(12.0))
                            .with_scale(Vec3::splat(0.18)),
                        SimpleParticle {
                            velocity: Vec2::new(
                                rng.random_range(-14.0..14.0),
                                rng.random_range(26.0..52.0),
                            ),
                            gravity: Vec2::new(0.0, 70.0),
                            damping: 0.0,
                            elapsed: 0.0,
                            lifetime: 0.85,
                            start_color: Color::srgba(1.0, 0.42, 0.08, 0.95),
                            end_color: Color::srgba(1.0, 0.82, 0.15, 0.0),
                            start_scale: 0.16,
                            peak_scale: 0.42,
                            end_scale: 0.0,
                            angular_vel: 0.0,
                        },
                    ));
                }
                StatusParticleKind::Poison => {
                    let off =
                        Vec2::new(rng.random_range(-16.0..16.0), rng.random_range(-12.0..12.0));
                    commands.spawn((
                        DespawnOnExit(Screen::Gameplay),
                        Sprite {
                            image: assets.vfx_circle_01.clone(),
                            color: Color::srgba(0.18, 0.50, 0.40, 1.0),
                            ..default()
                        },
                        Transform::from_translation((world_pos + off).extend(12.0))
                            .with_scale(Vec3::splat(0.05)),
                        SimpleParticle {
                            velocity: Vec2::new(rng.random_range(-6.0..6.0), 12.0),
                            gravity: Vec2::new(0.0, 20.0),
                            damping: 0.0,
                            elapsed: 0.0,
                            lifetime: 1.6,
                            start_color: Color::srgba(0.18, 0.50, 0.40, 0.9),
                            end_color: Color::srgba(0.32, 0.70, 0.25, 0.0),
                            start_scale: 0.03,
                            peak_scale: 0.13,
                            end_scale: 0.0,
                            angular_vel: 0.0,
                        },
                    ));
                }
                StatusParticleKind::Regenerate => {
                    let off =
                        Vec2::new(rng.random_range(-35.0..35.0), rng.random_range(-35.0..35.0));
                    commands.spawn((
                        DespawnOnExit(Screen::Gameplay),
                        Sprite {
                            image: assets.vfx_spotlight.clone(),
                            color: Color::srgba(0.50, 0.83, 0.90, 0.9),
                            ..default()
                        },
                        Transform::from_translation((world_pos + off).extend(12.0))
                            .with_scale(Vec3::splat(0.15)),
                        SimpleParticle {
                            velocity: Vec2::new(0.0, 20.0),
                            gravity: Vec2::new(0.0, 60.0),
                            damping: 0.0,
                            elapsed: 0.0,
                            lifetime: 0.9,
                            start_color: Color::srgba(0.50, 0.83, 0.90, 0.9),
                            end_color: Color::srgba(0.61, 0.84, 0.28, 0.0),
                            start_scale: 0.1,
                            peak_scale: 0.35,
                            end_scale: 0.0,
                            angular_vel: 0.0,
                        },
                    ));
                }
                StatusParticleKind::Sleep => {
                    commands.spawn((
                        DespawnOnExit(Screen::Gameplay),
                        Sprite {
                            image: assets.letter_z_icon.clone(),
                            color: Color::WHITE,
                            ..default()
                        },
                        Transform::from_translation(
                            (world_pos + Vec2::new(28.0, 28.0)).extend(12.0),
                        )
                        .with_scale(Vec3::splat(0.2)),
                        SimpleParticle {
                            velocity: Vec2::new(12.0, 18.0),
                            gravity: Vec2::new(8.0, 12.0),
                            damping: 0.0,
                            elapsed: 0.0,
                            lifetime: 1.8,
                            start_color: Color::WHITE,
                            end_color: Color::srgba(1.0, 1.0, 1.0, 0.0),
                            start_scale: 0.15,
                            peak_scale: 0.5,
                            end_scale: 0.35,
                            angular_vel: 0.35,
                        },
                    ));
                }
                StatusParticleKind::Paralyze => {
                    let idx = rng.random_range(0..4);
                    commands.spawn((
                        DespawnOnExit(Screen::Gameplay),
                        Sprite {
                            image: assets.vfx_spark_all.clone(),
                            texture_atlas: Some(TextureAtlas {
                                layout: assets.vfx_spark_layout.clone(),
                                index: idx,
                            }),
                            color: Color::srgba(1.0, 0.976, 0.443, 0.6),
                            ..default()
                        },
                        Transform::from_translation(world_pos.extend(12.0))
                            .with_scale(Vec3::splat(0.45)),
                        SimpleParticle {
                            velocity: Vec2::ZERO,
                            gravity: Vec2::ZERO,
                            damping: 0.0,
                            elapsed: 0.0,
                            lifetime: 0.45,
                            start_color: Color::srgba(1.0, 0.976, 0.443, 0.7),
                            end_color: Color::srgba(1.0, 0.976, 0.443, 0.0),
                            start_scale: 0.45,
                            peak_scale: 0.5,
                            end_scale: 0.4,
                            angular_vel: 2.0,
                        },
                    ));
                }
                StatusParticleKind::None => {}
            }
        }
    }
}
