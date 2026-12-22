mod assets;
mod audio;
mod battle;
mod data;
mod localization;
mod save_data;
mod state;
mod theme;
mod ui;
#[cfg(test)]
mod tests;

use bevy::asset::AssetMetaCheck;
use bevy::camera::ScalingMode;
use bevy::prelude::*;
use bevy::window::WindowResolution;

use crate::assets::GameAssetsPlugin;
use crate::audio::AudioManagerPlugin;
use crate::battle::BattlePlugin;
use crate::localization::Localization;
use crate::save_data::SaveData;
use crate::state::{AppState, SceneTransitionPlugin};
use crate::ui::GameUiPlugin;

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
                        title: "Genso Battle".to_string(),
                        resolution: WindowResolution::new(
                            theme::WINDOW_WIDTH as u32,
                            theme::WINDOW_HEIGHT as u32,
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
        .insert_resource(ClearColor(theme::SCREEN_BG))
        .insert_resource(save_data)
        .insert_resource(localization)
        .init_state::<AppState>()
        .add_systems(Startup, setup_camera)
        .add_systems(Update, disable_msaa_on_touch)
        .add_plugins((
            GameAssetsPlugin,
            AudioManagerPlugin,
            SceneTransitionPlugin,
            GameUiPlugin,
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
                min_width: theme::WINDOW_WIDTH,
                min_height: theme::WINDOW_HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
}

/// Switches the 2D camera to `Msaa::Off` on the first touch event (covers native touchscreens
/// and any browser that didn't report touch capability at startup).
fn disable_msaa_on_touch(
    touches: Res<Touches>,
    mut camera_q: Query<&mut Msaa, With<Camera2d>>,
) {
    if touches.any_just_pressed()
        && let Ok(mut msaa) = camera_q.single_mut()
        && *msaa != Msaa::Off
    {
        *msaa = Msaa::Off;
    }
}
