//! A loading screen during which preloaded game assets finish loading before entering the title screen.
//! This avoids font/image pop-in and reduces stuttering, especially for audio on Wasm.

use bevy::prelude::*;

use crate::{
    AppSystems, asset_tracking::ResourceHandles, localization::Localization, screens::Screen,
    theme::prelude::*,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::Loading), spawn_loading_screen);
    app.add_systems(
        Update,
        enter_title_screen
            .in_set(AppSystems::Update)
            .run_if(in_state(Screen::Loading).and_then(all_assets_loaded)),
    );
}

fn spawn_loading_screen(mut commands: Commands, loc: Res<Localization>) {
    widget::screen_root(&mut commands, Screen::Loading, 40.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|center| {
            center.spawn((
                Text::new(loc.tr("LOADING")),
                TextFont::from_font_size(28.0),
                TextColor(ui_palette::TEXT_WHITE),
            ));
        });
    });
}

fn enter_title_screen(mut next_screen: ResMut<NextState<Screen>>) {
    next_screen.set(Screen::Title);
}

fn all_assets_loaded(resource_handles: Res<ResourceHandles>) -> bool {
    resource_handles.is_all_done()
}
