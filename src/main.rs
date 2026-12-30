mod assets;
mod audio;
mod battle;
mod data;
mod localization;
mod save_data;
mod state;
#[cfg(test)]
mod tests;
mod theme;
mod ui;

use bevy::asset::AssetMetaCheck;
use bevy::camera::ScalingMode;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

use crate::assets::GameAssetsPlugin;
use crate::audio::AudioManagerPlugin;
use crate::battle::BattlePlugin;
use crate::localization::Localization;
use crate::save_data::SaveData;
use crate::state::{AppState, SceneTransitionPlugin};
use crate::theme::palette;

fn main() {
    let save_data = SaveData::load_or_default();
    let localization = Localization::new(save_data.locale);

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    // Static web hosts (e.g. GitHub Pages) return 404 for missing `.meta` sidecars.
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Cyber Battle".to_string(),
                        resolution: WindowResolution::new(
                            palette::WINDOW_WIDTH as u32,
                            palette::WINDOW_HEIGHT as u32,
                        ),
                        resizable: true,
                        canvas: Some("#bevy".to_string()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_linear()),
        )
        .insert_resource(ClearColor(palette::SCREEN_BG))
        .insert_resource(save_data)
        .insert_resource(localization)
        .init_state::<AppState>()
        .add_systems(Startup, setup_camera)
        .add_systems(Update, (sync_ui_scale, disable_msaa_on_touch))
        .add_plugins((
            GameAssetsPlugin,
            AudioManagerPlugin,
            SceneTransitionPlugin,
            theme::plugin,
            ui::GameUiPlugin,
            BattlePlugin,
        ))
        .run();
}

#[cfg(target_arch = "wasm32")]
fn is_touch_device() -> bool {
    web_sys::window()
        .map(|w| w.navigator().max_touch_points() > 0)
        .unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
fn is_touch_device() -> bool {
    false
}

fn setup_camera(mut commands: Commands) {
    let msaa = if is_touch_device() {
        Msaa::Off
    } else {
        Msaa::default()
    };
    commands.spawn((
        Camera2d,
        msaa,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: palette::WINDOW_WIDTH,
                min_height: palette::WINDOW_HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
}

/// Computes the `UiScale` needed to map the `720 x 960` reference UI layout cleanly onto any
/// logical viewport (mobile phones, tablets, resized desktop windows), matching `Camera2d`'s
/// `ScalingMode::AutoMin { min_width: 720, min_height: 960 }`.
pub(crate) fn compute_ui_scale(logical_width: f32, logical_height: f32) -> f32 {
    if !logical_width.is_finite()
        || !logical_height.is_finite()
        || logical_width <= 0.0
        || logical_height <= 0.0
    {
        return 1.0;
    }
    (logical_width / palette::WINDOW_WIDTH)
        .min(logical_height / palette::WINDOW_HEIGHT)
        .max(0.1)
}

/// Automatically keeps `UiScale` in sync with the primary window's logical size so mobile
/// viewports (e.g. ~412px wide on Pixel 6a/8a) auto-scale the full `720 x 960` UI to fit.
pub(crate) fn sync_ui_scale(
    window_q: Query<&Window, With<PrimaryWindow>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = window_q.single() else {
        return;
    };
    let target = compute_ui_scale(window.width(), window.height());
    if (ui_scale.0 - target).abs() > 1e-4 {
        ui_scale.0 = target;
    }
}

/// Switches the 2D camera to `Msaa::Off` on the first touch event (covers native touchscreens
/// and any browser that didn't report touch capability at startup).
fn disable_msaa_on_touch(touches: Res<Touches>, mut camera_q: Query<&mut Msaa, With<Camera2d>>) {
    if touches.any_just_pressed()
        && let Ok(mut msaa) = camera_q.single_mut()
        && *msaa != Msaa::Off
    {
        *msaa = Msaa::Off;
    }
}
