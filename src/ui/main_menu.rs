use bevy::app::AppExit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiButton;

use crate::assets::GameAssets;
use crate::audio::PlaySfxEvent;
use crate::localization::{Locale, Localization};
use crate::save_data::SaveData;
use crate::state::{AppState, SceneTransition};
use crate::theme::{self, StyledButton};

use super::common::{spawn_screen_root, spawn_themed_button, UiButtonActivated};

const CREDITS_TEXT: &str = "~ Team ~
Manwad: Writing
Panchamon: Character art
Saishoo: Music
illusorybread: Programming, UI

~ Additional Graphics ~
City background: Shinjuku Station South Entrance area at night, Tokyo, Japan (2015-01-24 by calvision @Pixabay 617590)
Florentine24 palette by Haboo
Fonts from Google Fonts: Cinzel Decorative, EB Garamond, Exo 2
Kenney Particles Pack
Antialiased Line2D addon copyright © 2022-present Hugo Locurcio and contributors

~ Sounds ~
Duelyst
freesound.org: adambar, Bane_Sound, Barone026, cedarstudios, Clearwavsound, EminYILDIRIM, InspectorJ, kessir, Kinoton, lukabea, opticaillusions, Rock Savage, Timbre
Kenney Casino Audio

~ Additional Thanks ~
Terra Battle wiki & community";

#[derive(Component)]
enum TitleButton {
    Start,
    Settings,
    Credits,
    #[allow(dead_code)]
    Quit,
}

#[derive(Component)]
enum SettingsButton {
    MusicDown,
    MusicUp,
    SfxDown,
    SfxUp,
    ToggleLanguage,
    Return,
}

#[derive(Component)]
struct MusicLabelText;

#[derive(Component)]
struct SfxLabelText;

#[derive(Component)]
struct LangLabelText;

#[derive(Component)]
struct MusicValueText;

#[derive(Component)]
struct SfxValueText;

#[derive(Component)]
struct MusicBarFill;

#[derive(Component)]
struct SfxBarFill;

#[derive(Component)]
struct LangButtonText;

#[derive(Component)]
struct SettingsReturnText;

#[derive(Component)]
struct CreditsReturnButton;

pub struct MainMenuPlugin;

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Title), spawn_title_screen)
            .add_systems(
                Update,
                handle_title_buttons.run_if(in_state(AppState::Title)),
            )
            .add_systems(OnEnter(AppState::Settings), spawn_settings_menu)
            .add_systems(
                Update,
                handle_settings_buttons.run_if(in_state(AppState::Settings)),
            )
            .add_systems(OnEnter(AppState::Credits), spawn_credits_menu)
            .add_systems(
                Update,
                handle_credits_buttons.run_if(in_state(AppState::Credits)),
            );
    }
}

fn spawn_title_screen(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
) {
    spawn_screen_root(&mut commands, AppState::Title, 50.0).with_children(|root| {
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
                spawn_themed_button(btns, &assets, loc.tr("START"), 240.0, false, TitleButton::Start);
                spawn_themed_button(
                    btns,
                    &assets,
                    loc.tr("SETTINGS"),
                    240.0,
                    false,
                    TitleButton::Settings,
                );
                spawn_themed_button(
                    btns,
                    &assets,
                    loc.tr("CREDITS"),
                    240.0,
                    false,
                    TitleButton::Credits,
                );
                #[cfg(not(target_arch = "wasm32"))]
                spawn_themed_button(btns, &assets, loc.tr("QUIT"), 240.0, false, TitleButton::Quit);
            });
        });
    });
}

fn handle_title_buttons(
    assets: Res<GameAssets>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut exit_writer: MessageWriter<AppExit>,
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
            TitleButton::Start => transition.goto(AppState::PreBattle),
            TitleButton::Settings => transition.goto(AppState::Settings),
            TitleButton::Credits => transition.goto(AppState::Credits),
            TitleButton::Quit => {
                exit_writer.write(AppExit::Success);
            }
        }
    }
}

fn spawn_settings_menu(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
) {
    spawn_screen_root(&mut commands, AppState::Settings, 50.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|col| {
            col.spawn(Node {
                flex_grow: 1.0,
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(56.0),
                ..default()
            })
            .with_children(|rows| {
                spawn_volume_row(
                    rows,
                    &assets,
                    loc.tr("MUSIC_VOLUME"),
                    save_data.music_volume,
                    MusicLabelText,
                    MusicValueText,
                    MusicBarFill,
                    SettingsButton::MusicDown,
                    SettingsButton::MusicUp,
                );

                spawn_volume_row(
                    rows,
                    &assets,
                    loc.tr("SOUND_EFFECTS"),
                    save_data.sound_effects_volume,
                    SfxLabelText,
                    SfxValueText,
                    SfxBarFill,
                    SettingsButton::SfxDown,
                    SettingsButton::SfxUp,
                );

                rows.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        LangLabelText,
                        Text::new(loc.tr("LANGUAGE")),
                        theme::text_font(assets.font_exo2.clone(), 24.0),
                        TextColor(theme::TEXT_WHITE),
                    ));

                    row.spawn((
                        SettingsButton::ToggleLanguage,
                        UiButton,
                        Hovered::default(),
                        StyledButton::default(),
                        theme::styled_button_node(240.0),
                        BackgroundColor(theme::PANEL_BG),
                        BorderColor::all(theme::BUTTON_BORDER),
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            LangButtonText,
                            Text::new(loc.locale.display_name()),
                            theme::text_font(assets.font_exo2.clone(), 24.0),
                            TextColor(theme::TEXT_WHITE),
                        ));
                    });
                });
            });

            col.spawn((
                SettingsButton::Return,
                UiButton,
                Hovered::default(),
                StyledButton::default(),
                theme::styled_button_node(240.0),
                BackgroundColor(theme::PANEL_BG),
                BorderColor::all(theme::BUTTON_BORDER),
            ))
            .with_children(|btn| {
                btn.spawn((
                    SettingsReturnText,
                    Text::new(loc.tr("RETURN")),
                    theme::text_font(assets.font_exo2.clone(), 24.0),
                    TextColor(theme::TEXT_WHITE),
                ));
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn spawn_volume_row<L: Component, V: Component, F: Component>(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    label: &str,
    value: f32,
    label_marker: L,
    val_marker: V,
    fill_marker: F,
    down_btn: SettingsButton,
    up_btn: SettingsButton,
) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: Val::Px(12.0),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                label_marker,
                Text::new(label),
                theme::text_font(assets.font_exo2.clone(), 24.0),
                TextColor(theme::TEXT_WHITE),
                Node {
                    min_width: Val::Px(210.0),
                    ..default()
                },
            ));

            row.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|ctrl| {
                ctrl.spawn((
                    down_btn,
                    UiButton,
                    Hovered::default(),
                    StyledButton::default(),
                    Node {
                        width: Val::Px(46.0),
                        height: Val::Px(46.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(theme::PANEL_BG),
                    BorderColor::all(theme::BUTTON_BORDER),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("-"),
                        theme::text_font(assets.font_exo2.clone(), 26.0),
                        TextColor(theme::TEXT_WHITE),
                    ));
                });

                ctrl.spawn((
                    Node {
                        flex_grow: 1.0,
                        height: Val::Px(22.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(theme::PANEL_BG),
                    BorderColor::all(theme::DISABLED_BORDER),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        fill_marker,
                        Node {
                            width: Val::Percent((value * 100.0).clamp(0.0, 100.0)),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(theme::BUTTON_BORDER),
                    ));
                });

                ctrl.spawn((
                    up_btn,
                    UiButton,
                    Hovered::default(),
                    StyledButton::default(),
                    Node {
                        width: Val::Px(46.0),
                        height: Val::Px(46.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(theme::PANEL_BG),
                    BorderColor::all(theme::BUTTON_BORDER),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("+"),
                        theme::text_font(assets.font_exo2.clone(), 26.0),
                        TextColor(theme::TEXT_WHITE),
                    ));
                });

                ctrl.spawn((
                    val_marker,
                    Text::new(format!("{}%", (value * 100.0).round() as i32)),
                    theme::text_font(assets.font_exo2.clone(), 20.0),
                    TextColor(theme::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(54.0),
                        ..default()
                    },
                ));
            });
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn handle_settings_buttons(
    assets: Res<GameAssets>,
    mut loc: ResMut<Localization>,
    mut save_data: ResMut<SaveData>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    btn_q: Query<&SettingsButton>,
    mut music_bar_q: Query<&mut Node, (With<MusicBarFill>, Without<SfxBarFill>)>,
    mut sfx_bar_q: Query<&mut Node, (With<SfxBarFill>, Without<MusicBarFill>)>,
    mut music_val_q: Query<&mut Text, (With<MusicValueText>, Without<SfxValueText>, Without<LangButtonText>, Without<MusicLabelText>, Without<SfxLabelText>, Without<LangLabelText>, Without<SettingsReturnText>)>,
    mut sfx_val_q: Query<&mut Text, (With<SfxValueText>, Without<MusicValueText>, Without<LangButtonText>, Without<MusicLabelText>, Without<SfxLabelText>, Without<LangLabelText>, Without<SettingsReturnText>)>,
    mut lang_btn_q: Query<&mut Text, (With<LangButtonText>, Without<MusicValueText>, Without<SfxValueText>, Without<MusicLabelText>, Without<SfxLabelText>, Without<LangLabelText>, Without<SettingsReturnText>)>,
    mut music_lbl_q: Query<&mut Text, (With<MusicLabelText>, Without<MusicValueText>, Without<SfxValueText>, Without<LangButtonText>, Without<SfxLabelText>, Without<LangLabelText>, Without<SettingsReturnText>)>,
    mut sfx_lbl_q: Query<&mut Text, (With<SfxLabelText>, Without<MusicValueText>, Without<SfxValueText>, Without<LangButtonText>, Without<MusicLabelText>, Without<LangLabelText>, Without<SettingsReturnText>)>,
    mut lang_lbl_q: Query<&mut Text, (With<LangLabelText>, Without<MusicValueText>, Without<SfxValueText>, Without<LangButtonText>, Without<MusicLabelText>, Without<SfxLabelText>, Without<SettingsReturnText>)>,
    mut ret_lbl_q: Query<&mut Text, (With<SettingsReturnText>, Without<MusicValueText>, Without<SfxValueText>, Without<LangButtonText>, Without<MusicLabelText>, Without<SfxLabelText>, Without<LangLabelText>)>,
) {
    if transition.is_busy() {
        return;
    }

    for ev in clicks.read() {
        let Ok(btn) = btn_q.get(ev.0) else {
            continue;
        };
        match btn {
            SettingsButton::MusicDown => {
                save_data.music_volume =
                    (((save_data.music_volume - 0.05) * 20.0).round() / 20.0).clamp(0.0, 1.0);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::MusicUp => {
                save_data.music_volume =
                    (((save_data.music_volume + 0.05) * 20.0).round() / 20.0).clamp(0.0, 1.0);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::SfxDown => {
                save_data.sound_effects_volume =
                    (((save_data.sound_effects_volume - 0.05) * 20.0).round() / 20.0).clamp(0.0, 1.0);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::SfxUp => {
                save_data.sound_effects_volume =
                    (((save_data.sound_effects_volume + 0.05) * 20.0).round() / 20.0).clamp(0.0, 1.0);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::ToggleLanguage => {
                let next_locale = match loc.locale {
                    Locale::En => Locale::Es,
                    Locale::Es => Locale::En,
                };
                loc.set_locale(next_locale);
                save_data.locale = next_locale;
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::Return => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                transition.goto(AppState::Title);
                return;
            }
        }

        if let Ok(mut n) = music_bar_q.single_mut() {
            n.width = Val::Percent(save_data.music_volume * 100.0);
        }
        if let Ok(mut n) = sfx_bar_q.single_mut() {
            n.width = Val::Percent(save_data.sound_effects_volume * 100.0);
        }
        if let Ok(mut t) = music_val_q.single_mut() {
            t.0 = format!("{}%", (save_data.music_volume * 100.0).round() as i32);
        }
        if let Ok(mut t) = sfx_val_q.single_mut() {
            t.0 = format!("{}%", (save_data.sound_effects_volume * 100.0).round() as i32);
        }
        if let Ok(mut t) = lang_btn_q.single_mut() {
            t.0 = loc.locale.display_name().to_string();
        }
        if let Ok(mut t) = music_lbl_q.single_mut() {
            t.0 = loc.tr("MUSIC_VOLUME").to_string();
        }
        if let Ok(mut t) = sfx_lbl_q.single_mut() {
            t.0 = loc.tr("SOUND_EFFECTS").to_string();
        }
        if let Ok(mut t) = lang_lbl_q.single_mut() {
            t.0 = loc.tr("LANGUAGE").to_string();
        }
        if let Ok(mut t) = ret_lbl_q.single_mut() {
            t.0 = loc.tr("RETURN").to_string();
        }
    }
}

fn spawn_credits_menu(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
) {
    spawn_screen_root(&mut commands, AppState::Credits, 50.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(20.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn(Node {
                flex_grow: 1.0,
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                overflow: Overflow::scroll_y(),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            })
            .with_children(|scroll| {
                scroll.spawn((
                    Text::new(CREDITS_TEXT),
                    theme::text_font(assets.font_exo2.clone(), 22.0),
                    TextColor(theme::TEXT_WHITE),
                    TextLayout::justify(Justify::Center),
                ));
            });

            spawn_themed_button(
                col,
                &assets,
                loc.tr("RETURN"),
                240.0,
                false,
                CreditsReturnButton,
            );
        });
    });
}

fn handle_credits_buttons(
    assets: Res<GameAssets>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    q: Query<&CreditsReturnButton>,
) {
    if transition.is_busy() {
        return;
    }
    for ev in clicks.read() {
        if q.get(ev.0).is_ok() {
            sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            transition.goto(AppState::Title);
        }
    }
}
