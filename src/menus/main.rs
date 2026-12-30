//! The main menu (seen on the title screen).

#[cfg(not(target_arch = "wasm32"))]
use bevy::app::AppExit;
use bevy::prelude::*;

use crate::{
    AppSystems,
    assets::GameAssets,
    audio::PlaySfxEvent,
    localization::Localization,
    menus::Menu,
    screens::{Screen, transition::SceneTransition},
    theme::prelude::*,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Menu::Main), spawn_main_menu);
    app.add_systems(
        Update,
        handle_title_buttons
            .in_set(AppSystems::Update)
            .run_if(in_state(Menu::Main)),
    );
}

#[derive(Component)]
enum TitleButton {
    Start,
    Settings,
    Credits,
    #[allow(dead_code)]
    Quit,
}

fn spawn_main_menu(mut commands: Commands, assets: Res<GameAssets>, loc: Res<Localization>) {
    widget::menu_root(&mut commands, Menu::Main, 50.0, ui_palette::SCREEN_BG).with_children(
        |root| {
            root.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: Val::Px(24.0),
                ..default()
            })
            .with_children(|col| {
                col.spawn(Node {
                    flex_grow: 1.0,
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|logo_wrap| {
                    logo_wrap.spawn((
                        ImageNode::new(assets.title_logo.clone()),
                        Node {
                            max_width: Val::Px(600.0),
                            max_height: Val::Px(360.0),
                            ..default()
                        },
                    ));
                });

                col.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(12.0),
                    margin: UiRect::bottom(Val::Px(32.0)),
                    ..default()
                })
                .with_children(|btns| {
                    widget::themed_button(
                        btns,
                        &assets,
                        loc.tr("START"),
                        240.0,
                        false,
                        TitleButton::Start,
                    );
                    widget::themed_button(
                        btns,
                        &assets,
                        loc.tr("SETTINGS"),
                        240.0,
                        false,
                        TitleButton::Settings,
                    );
                    widget::themed_button(
                        btns,
                        &assets,
                        loc.tr("CREDITS"),
                        240.0,
                        false,
                        TitleButton::Credits,
                    );
                    #[cfg(not(target_arch = "wasm32"))]
                    widget::themed_button(
                        btns,
                        &assets,
                        loc.tr("QUIT"),
                        240.0,
                        false,
                        TitleButton::Quit,
                    );
                });
            });
        },
    );
}

fn handle_title_buttons(
    assets: Res<GameAssets>,
    mut transition: ResMut<SceneTransition>,
    mut next_menu: ResMut<NextState<Menu>>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    #[cfg(not(target_arch = "wasm32"))] mut exit_writer: MessageWriter<AppExit>,
    mut clicks: MessageReader<UiButtonActivated>,
    q: Query<&TitleButton>,
) {
    if transition.is_busy() {
        return;
    }
    for ev in clicks.read() {
        let Ok(btn) = q.get(ev.0) else {
            continue;
        };
        sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
        match btn {
            TitleButton::Start => transition.goto(Screen::PreBattle),
            TitleButton::Settings => next_menu.set(Menu::Settings),
            TitleButton::Credits => next_menu.set(Menu::Credits),
            TitleButton::Quit => {
                #[cfg(not(target_arch = "wasm32"))]
                exit_writer.write(AppExit::Success);
            }
        }
    }
}
