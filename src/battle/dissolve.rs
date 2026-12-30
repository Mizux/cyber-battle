use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin, MeshMaterial2d};
use rand::Rng;

use crate::assets::GameAssets;
use crate::data::characters::CharacterId;
use crate::screens::Screen;

use super::BattleSystems;
use super::grid::TILE_SCALE;
use super::state::BattleState;
use super::vfx::SimpleParticle;

pub const PORTRAIT_DISSOLVE_SHADER_PATH: &str = "shaders/portrait_dissolve.wesl";

/// Minimum configurable portrait dissolve duration (seconds).
pub const MIN_DISSOLVE_DURATION: f32 = 1.0;

/// Maximum configurable portrait dissolve duration (seconds).
pub const MAX_DISSOLVE_DURATION: f32 = 5.0;

/// Step increment for portrait dissolve duration controls (seconds).
pub const DISSOLVE_DURATION_STEP: f32 = 0.25;

/// Default full-portrait death dissolve lifetime (seconds) for standard 1x1 units.
pub const DEFAULT_UNIT_DISSOLVE_DURATION: f32 = 1.5;

/// Default full-portrait death dissolve lifetime (seconds) for 2x2 boss units.
pub const DEFAULT_BOSS_DISSOLVE_DURATION: f32 = 2.0;

/// Base Z layer for full-portrait death dissolves (above board VFX & damage numbers, below UI HUD).
const PORTRAIT_DISSOLVE_BASE_Z: f32 = 30.0;

/// Clamps a dissolve duration into `[MIN_DISSOLVE_DURATION, MAX_DISSOLVE_DURATION]`.
pub fn clamp_dissolve_duration(seconds: f32) -> f32 {
    if !seconds.is_finite() {
        return DEFAULT_UNIT_DISSOLVE_DURATION;
    }
    seconds.clamp(MIN_DISSOLVE_DURATION, MAX_DISSOLVE_DURATION)
}

/// Steps a dissolve duration by `delta_steps * 0.25s`, snapped cleanly to the step grid.
pub fn step_dissolve_duration(current: f32, delta_steps: i32) -> f32 {
    let stepped = current + delta_steps as f32 * DISSOLVE_DURATION_STEP;
    let snapped = (stepped / DISSOLVE_DURATION_STEP).round() * DISSOLVE_DURATION_STEP;
    snapped.clamp(MIN_DISSOLVE_DURATION, MAX_DISSOLVE_DURATION)
}

/// Computes the initial pop-in hold duration as 1/8 of the active dissolve duration.
pub fn pop_in_hold_seconds(duration: f32) -> f32 {
    duration / 8.0
}

/// GPU uniform buffer for `assets/shaders/portrait_dissolve.wesl` (five `vec4<f32>` = 80 bytes,
/// strictly 16-byte aligned for WebGL2, WebGPU, Metal, Vulkan, and DX12).
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct PortraitDissolveUniform {
    /// x: dissolve progress (`0.0..=1.0`)
    /// y: glowing burn-edge width
    /// z: fatal impact flash (`0.0..=1.0`)
    /// w: master alpha (`0.0..=1.0`)
    pub params: Vec4,
    /// x: texture aspect ratio (`width / height`)
    /// y: per-kill random seed
    /// z: FBM noise frequency scale
    /// w: bottom-to-top directional sweep weight
    pub noise_params: Vec4,
    pub edge_color_outer: Vec4,
    pub edge_color_inner: Vec4,
    pub flash_color: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PortraitDissolveMaterial {
    #[uniform(0)]
    pub uniform: PortraitDissolveUniform,
    #[texture(1)]
    #[sampler(2)]
    pub portrait_texture: Handle<Image>,
}

impl Material2d for PortraitDissolveMaterial {
    fn fragment_shader() -> ShaderRef {
        PORTRAIT_DISSOLVE_SHADER_PATH.into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Shared unit-square quad mesh reused by all portrait dissolve effects.
#[derive(Resource)]
pub struct PortraitDissolveResources {
    pub unit_quad: Handle<Mesh>,
}

impl FromWorld for PortraitDissolveResources {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let unit_quad = meshes.add(Rectangle::new(1.0, 1.0));
        Self { unit_quad }
    }
}

/// Registers the 2D dissolve material pipeline, shared quad mesh, and dissolve update system.
pub(super) fn plugin(app: &mut App) {
    app.add_plugins(Material2dPlugin::<PortraitDissolveMaterial>::default())
        .init_resource::<PortraitDissolveResources>()
        .add_systems(
            Update,
            update_portrait_dissolve_vfx.in_set(BattleSystems::Dissolve),
        );
}

/// Root component driving a Terra Battle-style full-portrait death dissolve over the battle board.
#[derive(Component)]
pub struct PortraitDissolveVfx {
    #[allow(dead_code)]
    pub character_id: CharacterId,
    pub is_player: bool,
    pub is_2x2: bool,
    pub base_pos: Vec2,
    pub base_z: f32,
    pub elapsed: f32,
    pub duration: f32,
    pub portrait_image: Handle<Image>,
    pub material: Handle<PortraitDissolveMaterial>,
    pub mesh_entity: Entity,
    pub backdrop_entity: Entity,
    pub display_size: Vec2,
    pub size_synced: bool,
    pub dissolve_burst_emitted: bool,
    pub particle_accum: f32,
    pub shake_sign: f32,
}

#[derive(Component)]
pub struct PortraitDissolveMesh;

#[derive(Component)]
pub struct PortraitDissolveBackdrop;

/// Computes the portrait display size fitted inside the target bounding box while preserving aspect ratio.
pub fn fit_portrait_size(image: Option<&Image>, is_2x2: bool) -> (Vec2, f32, bool) {
    let (max_w, max_h) = if is_2x2 {
        (480.0 * TILE_SCALE, 520.0 * TILE_SCALE)
    } else {
        (430.0 * TILE_SCALE, 470.0 * TILE_SCALE)
    };

    if let Some(img) = image {
        let sz = img.size_f32();
        if sz.x > 1.0 && sz.y > 1.0 {
            let scale = (max_w / sz.x).min(max_h / sz.y);
            let fitted = Vec2::new(sz.x * scale, sz.y * scale);
            return (fitted, sz.x / sz.y, true);
        }
    }

    let fallback = (if is_2x2 { 450.0 } else { 400.0 }) * TILE_SCALE;
    (Vec2::splat(fallback), 1.0, false)
}

/// Chooses a clean board-overlay anchor near center, fanning out slightly if multiple kills overlap.
fn choose_portrait_anchor(unit_world_pos: Vec2, existing: &[(Vec2, f32)]) -> (Vec2, f32) {
    let mut x = (unit_world_pos.x * 0.36).clamp(-105.0 * TILE_SCALE, 105.0 * TILE_SCALE);
    let mut y = (-42.0 * TILE_SCALE + (unit_world_pos.y + 49.0 * TILE_SCALE) * 0.10)
        .clamp(-95.0 * TILE_SCALE, 18.0 * TILE_SCALE);

    // If another portrait is already dissolving near this spot, gently fan horizontally
    // so multi-kills remain individually readable on the board.
    if existing
        .iter()
        .any(|(pos, _)| (pos.x - x).abs() < 70.0 * TILE_SCALE)
    {
        let dir = if existing.len().is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let offset_step = 82.0 * TILE_SCALE * (existing.len().div_ceil(2) as f32);
        let candidate = x + dir * offset_step;
        let max_fan = 135.0 * TILE_SCALE;
        x = if candidate.abs() <= max_fan {
            candidate
        } else {
            (x - dir * offset_step).clamp(-max_fan, max_fan)
        };
        y = (y + if existing.len().is_multiple_of(2) {
            18.0 * TILE_SCALE
        } else {
            -18.0 * TILE_SCALE
        })
        .clamp(-105.0 * TILE_SCALE, 28.0 * TILE_SCALE);
    }

    let next_z = existing
        .iter()
        .map(|(_, z)| *z)
        .fold(PORTRAIT_DISSOLVE_BASE_Z - 0.6, f32::max)
        + 0.6;

    (Vec2::new(x, y), next_z)
}

/// Bundled Bevy resources & queries needed to spawn a death portrait dissolve effect.
#[derive(SystemParam)]
pub struct PortraitDissolveSpawner<'w, 's> {
    pub res: Res<'w, PortraitDissolveResources>,
    pub materials: ResMut<'w, Assets<PortraitDissolveMaterial>>,
    pub images: Res<'w, Assets<Image>>,
    pub existing: Query<'w, 's, &'static PortraitDissolveVfx>,
}

/// Spawns a Terra Battle-style full-portrait dissolve over the battle board for a killed character.
pub fn spawn_death_portrait_dissolve(
    commands: &mut Commands,
    assets: &GameAssets,
    spawner: &mut PortraitDissolveSpawner,
    character_id: CharacterId,
    unit_world_pos: Vec2,
    is_player: bool,
    is_2x2: bool,
    duration: f32,
) -> Entity {
    let mut rng = rand::rng();
    let portrait_image = assets.full_portrait(character_id);
    let (display_size, aspect, size_synced) =
        fit_portrait_size(spawner.images.get(&portrait_image), is_2x2);

    let existing_slots: Vec<(Vec2, f32)> = spawner
        .existing
        .iter()
        .map(|d| (d.base_pos, d.base_z))
        .collect();
    let (base_pos, base_z) = choose_portrait_anchor(unit_world_pos, &existing_slots);

    // Enemy kills dissolve with incandescent gold-white -> fiery ember-orange;
    // fallen player units dissolve with noble scarlet-crimson -> warm rose-white embers.
    let (edge_outer, edge_inner, flash_col) = if is_player {
        (
            Color::srgba(0.92, 0.14, 0.22, 1.0).to_linear(),
            Color::srgba(1.0, 0.90, 0.84, 1.0).to_linear(),
            Color::srgba(1.0, 0.86, 0.84, 1.0).to_linear(),
        )
    } else {
        (
            Color::srgba(1.0, 0.34, 0.06, 1.0).to_linear(),
            Color::srgba(1.0, 0.96, 0.78, 1.0).to_linear(),
            Color::srgba(1.0, 0.94, 0.84, 1.0).to_linear(),
        )
    };

    let seed = rng.random_range(1.0..97.0);
    let mat_handle = spawner.materials.add(PortraitDissolveMaterial {
        uniform: PortraitDissolveUniform {
            params: Vec4::new(0.0, 0.072, 1.0, 0.0),
            noise_params: Vec4::new(aspect, seed, 5.8, 0.36),
            edge_color_outer: Vec4::from_array(edge_outer.to_f32_array()),
            edge_color_inner: Vec4::from_array(edge_inner.to_f32_array()),
            flash_color: Vec4::from_array(flash_col.to_f32_array()),
        },
        portrait_texture: portrait_image.clone(),
    });

    let backdrop_size = Vec2::new(display_size.x * 1.18, display_size.y * 1.12);
    let backdrop_entity = commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            PortraitDissolveBackdrop,
            Pickable::IGNORE,
            Sprite {
                image: assets.unit_circle_gradient.clone(),
                custom_size: Some(backdrop_size),
                color: Color::srgba(0.05, 0.02, 0.10, 0.0),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, -0.2),
        ))
        .id();

    let mesh_entity = commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            PortraitDissolveMesh,
            Pickable::IGNORE,
            Mesh2d(spawner.res.unit_quad.clone()),
            MeshMaterial2d(mat_handle.clone()),
            Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::new(
                display_size.x,
                display_size.y,
                1.0,
            )),
        ))
        .id();

    let duration = clamp_dissolve_duration(duration);
    let shake_sign = if rng.random::<bool>() { 1.0 } else { -1.0 };

    let root = commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            PortraitDissolveVfx {
                character_id,
                is_player,
                is_2x2,
                base_pos,
                base_z,
                elapsed: 0.0,
                duration,
                portrait_image,
                material: mat_handle,
                mesh_entity,
                backdrop_entity,
                display_size,
                size_synced,
                dissolve_burst_emitted: false,
                particle_accum: 0.0,
                shake_sign,
            },
            Transform::from_translation(base_pos.extend(base_z)).with_scale(Vec3::splat(0.86)),
            Visibility::Visible,
            Pickable::IGNORE,
        ))
        .id();

    commands
        .entity(root)
        .add_children(&[backdrop_entity, mesh_entity]);

    root
}

/// Samples a UV coordinate on the portrait's opaque silhouette biased around the rising dissolve frontier.
fn sample_dissolve_front_uv(
    image: Option<&Image>,
    dissolve_progress: f32,
    rng: &mut impl Rng,
) -> Vec2 {
    // UV v=1 is bottom, v=0 is top; dissolve sweeps bottom -> top as progress rises 0 -> 1.
    let front_v = (1.0 - dissolve_progress).clamp(0.08, 0.94);

    let is_opaque = |u: f32, v: f32| -> bool {
        let Some(img) = image else {
            return true;
        };
        let Some(data) = img.data.as_ref() else {
            return true;
        };
        if !matches!(
            img.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
        ) {
            return true;
        }
        let w = img.width() as usize;
        let h = img.height() as usize;
        if w == 0 || h == 0 {
            return true;
        }
        let px = ((u * w as f32) as usize).min(w - 1);
        let py = ((v * h as f32) as usize).min(h - 1);
        let idx = (py * w + px) * 4 + 3;
        data.get(idx).copied().unwrap_or(255) >= 48
    };

    for _ in 0..10 {
        let u = rng.random_range(0.08..0.92);
        let v = (front_v + rng.random_range(-0.26..0.22)).clamp(0.05, 0.95);
        if is_opaque(u, v) {
            return Vec2::new(u, v);
        }
    }

    Vec2::new(
        rng.random_range(0.24..0.76),
        (front_v + rng.random_range(-0.18..0.14)).clamp(0.12, 0.88),
    )
}

fn spawn_dissolve_ash_particle(
    commands: &mut Commands,
    assets: &GameAssets,
    world_pos: Vec2,
    z: f32,
    is_player: bool,
    lifetime_scale: f32,
    rng: &mut impl Rng,
) {
    let use_star = rng.random_bool(0.55);
    let texture = if use_star {
        assets.vfx_star_02.clone()
    } else {
        assets.vfx_circle_01.clone()
    };
    let (start_color, end_color) = if is_player {
        (
            Color::srgba(1.0, 0.86, 0.84, 0.95),
            Color::srgba(0.88, 0.14, 0.22, 0.0),
        )
    } else {
        (
            Color::srgba(1.0, 0.94, 0.68, 0.98),
            Color::srgba(0.98, 0.28, 0.06, 0.0),
        )
    };

    let peak_scale = (if use_star {
        rng.random_range(0.045..0.095)
    } else {
        rng.random_range(0.025..0.055)
    }) * TILE_SCALE;

    commands.spawn((
        DespawnOnExit(Screen::Gameplay),
        Pickable::IGNORE,
        Sprite {
            image: texture,
            color: start_color,
            ..default()
        },
        Transform::from_translation(world_pos.extend(z)).with_scale(Vec3::splat(peak_scale * 0.4)),
        SimpleParticle {
            velocity: Vec2::new(
                rng.random_range(-48.0..48.0) * TILE_SCALE,
                rng.random_range(70.0..185.0) * TILE_SCALE,
            ),
            gravity: Vec2::new(
                rng.random_range(-18.0..18.0) * TILE_SCALE,
                110.0 * TILE_SCALE,
            ),
            damping: 65.0 * TILE_SCALE,
            elapsed: 0.0,
            lifetime: rng.random_range(0.45..0.85) * lifetime_scale,
            start_color,
            end_color,
            start_scale: peak_scale * 0.4,
            peak_scale,
            end_scale: 0.0,
            angular_vel: rng.random_range(-5.0..5.0),
        },
    ));
}

/// Animates every active full-portrait death dissolve (uniforms, motion, halo, and rising ash particles).
pub fn update_portrait_dissolve_vfx(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    battle: Res<BattleState>,
    images: Res<Assets<Image>>,
    mut materials: ResMut<Assets<PortraitDissolveMaterial>>,
    mut root_q: Query<(Entity, &mut PortraitDissolveVfx, &mut Transform)>,
    mut mesh_tf_q: Query<
        &mut Transform,
        (
            With<PortraitDissolveMesh>,
            Without<PortraitDissolveVfx>,
            Without<PortraitDissolveBackdrop>,
        ),
    >,
    mut backdrop_q: Query<&mut Sprite, With<PortraitDissolveBackdrop>>,
) {
    // Stay synchronized with `step_battle_state_machine` while unit inspection pauses battle.
    if battle.inspecting_unit.is_some() {
        return;
    }

    let dt = time.delta_secs();
    let mut rng = rand::rng();

    for (entity, mut vfx, mut root_tf) in &mut root_q {
        // Sync true aspect ratio once the portrait Image finishes loading (if it wasn't ready at spawn).
        if !vfx.size_synced {
            let (fitted, aspect, synced) =
                fit_portrait_size(images.get(&vfx.portrait_image), vfx.is_2x2);
            if synced {
                vfx.display_size = fitted;
                vfx.size_synced = true;
                if let Ok(mut mesh_tf) = mesh_tf_q.get_mut(vfx.mesh_entity) {
                    mesh_tf.scale = Vec3::new(fitted.x, fitted.y, 1.0);
                }
                if let Ok(mut backdrop) = backdrop_q.get_mut(vfx.backdrop_entity) {
                    backdrop.custom_size = Some(Vec2::new(fitted.x * 1.18, fitted.y * 1.12));
                }
                if let Some(mut mat) = materials.get_mut(&vfx.material) {
                    mat.uniform.noise_params.x = aspect;
                }
            }
        }

        vfx.elapsed += dt;
        if vfx.elapsed >= vfx.duration {
            commands.entity(entity).despawn();
            continue;
        }

        let t = vfx.elapsed;
        let pop_in_hold = pop_in_hold_seconds(vfx.duration);
        let dissolve_tail = (vfx.duration * 0.03).clamp(0.03, 0.12);
        let dissolve_span = (vfx.duration - pop_in_hold - dissolve_tail).max(0.1);
        let dissolve_raw = ((t - pop_in_hold) / dissolve_span).clamp(0.0, 1.0);
        // Gentle acceleration curve: character stays clearly legible for the pop-in hold, then sweeps away cleanly.
        let dissolve_progress = dissolve_raw.powf(1.15);

        // Scale pop-in fade, fatal impact flash, scale bounce, and hit-shake proportionally with `pop_in_hold`.
        let fade_in_dur = (pop_in_hold * 0.5).max(0.02);
        let master_alpha = (t / fade_in_dur).clamp(0.0, 1.0);

        let flash_dur = (pop_in_hold * 1.5).max(0.05);
        let flash = if t < flash_dur {
            let p = (t / flash_dur).clamp(0.0, 1.0);
            (1.0 - p) * (1.0 - p)
        } else {
            0.0
        };

        let pop_peak_dur = (pop_in_hold * 0.75).max(0.03);
        let pop_settle_dur = (pop_in_hold * 1.35).max(pop_peak_dur + 0.02);
        let anim_scale = if t < pop_peak_dur {
            let p = t / pop_peak_dur;
            let ease_out = 1.0 - (1.0 - p).powi(3);
            0.86 + 0.17 * ease_out
        } else if t < pop_settle_dur {
            let p = (t - pop_peak_dur) / (pop_settle_dur - pop_peak_dur);
            1.03 - 0.03 * p
        } else {
            1.0 + dissolve_progress * 0.045
        };

        let shake_dur = (pop_in_hold * 2.0).max(0.08);
        let (shake_x, shake_rot) = if t < shake_dur {
            let u = t / shake_dur;
            let decay = (-u * 4.2).exp();
            (
                (u * 19.5).sin() * 14.0 * TILE_SCALE * decay * vfx.shake_sign,
                (u * 17.0).sin() * 0.038 * decay * vfx.shake_sign,
            )
        } else {
            (0.0, 0.0)
        };
        let float_y = dissolve_progress * 22.0 * TILE_SCALE;

        root_tf.translation = Vec3::new(
            vfx.base_pos.x + shake_x,
            vfx.base_pos.y + float_y,
            vfx.base_z,
        );
        root_tf.scale = Vec3::splat(anim_scale);
        root_tf.rotation = Quat::from_rotation_z(shake_rot);

        // Update GPU dissolve uniforms.
        if let Some(mut mat) = materials.get_mut(&vfx.material) {
            mat.uniform.params.x = dissolve_progress;
            mat.uniform.params.z = flash;
            mat.uniform.params.w = master_alpha;
        }

        // Update subtle dark halo backdrop so the full portrait pops cleanly over the grid,
        // fading away smoothly as the portrait dissolves.
        if let Ok(mut backdrop) = backdrop_q.get_mut(vfx.backdrop_entity) {
            let halo_alpha = master_alpha * (1.0 - dissolve_progress).powf(1.25) * 0.48;
            backdrop.color = Color::srgba(0.05, 0.02, 0.10, halo_alpha);
        }

        // Emit silhouette-masked luminous ash/ember motes following the rising dissolve front.
        if dissolve_raw > 0.0 && dissolve_raw < 0.94 {
            let img_ref = images.get(&vfx.portrait_image);
            let particle_z = vfx.base_z + 0.25;
            let origin = root_tf.translation.truncate();
            let lifetime_scale = (vfx.duration / DEFAULT_UNIT_DISSOLVE_DURATION)
                .sqrt()
                .clamp(0.85, 1.45);

            if !vfx.dissolve_burst_emitted {
                vfx.dissolve_burst_emitted = true;
                for _ in 0..12 {
                    let uv = sample_dissolve_front_uv(img_ref, dissolve_progress, &mut rng);
                    let offset = Vec2::new(
                        (uv.x - 0.5) * vfx.display_size.x * anim_scale,
                        (0.5 - uv.y) * vfx.display_size.y * anim_scale,
                    );
                    spawn_dissolve_ash_particle(
                        &mut commands,
                        &assets,
                        origin + offset,
                        particle_z,
                        vfx.is_player,
                        lifetime_scale,
                        &mut rng,
                    );
                }
            }

            vfx.particle_accum += dt;
            let emit_interval = if vfx.is_2x2 { 0.016 } else { 0.022 };
            while vfx.particle_accum >= emit_interval {
                vfx.particle_accum -= emit_interval;
                let uv = sample_dissolve_front_uv(img_ref, dissolve_progress, &mut rng);
                let offset = Vec2::new(
                    (uv.x - 0.5) * vfx.display_size.x * anim_scale,
                    (0.5 - uv.y) * vfx.display_size.y * anim_scale,
                );
                spawn_dissolve_ash_particle(
                    &mut commands,
                    &assets,
                    origin + offset,
                    particle_z,
                    vfx.is_player,
                    lifetime_scale,
                    &mut rng,
                );
            }
        }
    }
}
