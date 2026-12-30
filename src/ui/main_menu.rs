use bevy::app::AppExit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiButton;

use crate::assets::GameAssets;
use crate::audio::PlaySfxEvent;
use crate::battle::dissolve::{
    MAX_DISSOLVE_DURATION, MIN_DISSOLVE_DURATION, step_dissolve_duration,
};
use crate::localization::{Locale, Localization};
use crate::save_data::SaveData;
use crate::state::{AppState, SceneTransition};
use crate::theme::prelude::*;

const CREDITS_TEXT: &str = "~ Team ~
Panchamon: Character art
Saishoo: Music
Mizux: Programming, UI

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SettingsTab {
    #[default]
    Gameplay,
    Sound,
    Graphic,
}

impl SettingsTab {
    const ALL: [SettingsTab; 3] = [
        SettingsTab::Gameplay,
        SettingsTab::Sound,
        SettingsTab::Graphic,
    ];

    fn title_key(self) -> &'static str {
        match self {
            SettingsTab::Gameplay => "SETTINGS_TAB_GAMEPLAY",
            SettingsTab::Sound => "SETTINGS_TAB_SOUND",
            SettingsTab::Graphic => "SETTINGS_TAB_GRAPHIC",
        }
    }
}

#[derive(Resource, Default)]
pub(crate) struct SettingsMenuState {
    pub active_tab: SettingsTab,
}

#[derive(Component)]
pub(crate) enum SettingsButton {
    SelectTab(SettingsTab),
    MusicDown,
    MusicUp,
    SfxDown,
    SfxUp,
    UnitDissolveDown,
    UnitDissolveUp,
    BossDissolveDown,
    BossDissolveUp,
    ToggleLanguage,
    ToggleDiagonalMovement,
    ToggleDissolveAnimation,
    ResetData,
    ConfirmReset,
    CancelReset,
    Return,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum SettingsText {
    Title,
    TabLabel(SettingsTab),
    MusicLabel,
    SfxLabel,
    UnitDissolveLabel,
    BossDissolveLabel,
    LangLabel,
    DiagonalLabel,
    DissolveAnimLabel,
    MusicValue,
    SfxValue,
    UnitDissolveValue,
    BossDissolveValue,
    LangButton,
    DiagonalButton,
    DissolveAnimButton,
    ResetButton,
    Return,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum SettingsBarFill {
    Music,
    Sfx,
    UnitDissolve,
    BossDissolve,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
struct SettingsTabButton(SettingsTab);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SettingsTabPanel(pub SettingsTab);

#[derive(Component)]
pub(crate) struct ResetConfirmPopup;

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
            .add_systems(OnExit(AppState::Settings), cleanup_settings_state)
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

fn spawn_title_screen(mut commands: Commands, assets: Res<GameAssets>, loc: Res<Localization>) {
    widget::screen_root(&mut commands, AppState::Title, 50.0).with_children(|root| {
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

fn cleanup_settings_state(mut commands: Commands) {
    commands.remove_resource::<SettingsMenuState>();
}

fn dissolve_duration_percent(seconds: f32) -> f32 {
    let span = (MAX_DISSOLVE_DURATION - MIN_DISSOLVE_DURATION).max(0.001);
    ((seconds - MIN_DISSOLVE_DURATION) / span * 100.0).clamp(0.0, 100.0)
}

fn format_duration_seconds(seconds: f32) -> String {
    format!("{seconds:.2}s")
}

fn spawn_settings_menu(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
) {
    let active_tab = SettingsTab::Gameplay;
    commands.insert_resource(SettingsMenuState { active_tab });

    widget::screen_root(&mut commands, AppState::Settings, 40.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            row_gap: Val::Px(22.0),
            ..default()
        })
        .with_children(|col| {
            // Header
            col.spawn((
                SettingsText::Title,
                Text::new(loc.tr("SETTINGS").to_uppercase()),
                widget::text_font(assets.font_exo2.clone(), 30.0),
                TextColor(ui_palette::TEXT_WHITE),
            ));

            // Tabbed settings area
            col.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|tabs_area| {
                // Tab bar: Gameplay | Sound | Graphics
                tabs_area
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|bar| {
                        for tab in SettingsTab::ALL {
                            let is_active = tab == active_tab;
                            bar.spawn((
                                SettingsTabButton(tab),
                                SettingsButton::SelectTab(tab),
                                UiButton,
                                Hovered::default(),
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: Val::Px(0.0),
                                    height: Val::Px(52.0),
                                    padding: UiRect::horizontal(Val::Px(10.0)),
                                    border: UiRect {
                                        left: Val::Px(2.0),
                                        right: Val::Px(2.0),
                                        top: Val::Px(2.0),
                                        bottom: Val::Px(0.0),
                                    },
                                    border_radius: BorderRadius::top(Val::Px(12.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(if is_active {
                                    ui_palette::PANEL_BG
                                } else {
                                    ui_palette::SCREEN_BG
                                }),
                                BorderColor::all(if is_active {
                                    ui_palette::BUTTON_BORDER
                                } else {
                                    ui_palette::DISABLED_BORDER
                                }),
                            ))
                            .with_children(|t| {
                                t.spawn((
                                    SettingsText::TabLabel(tab),
                                    Text::new(loc.tr(tab.title_key())),
                                    widget::text_font(assets.font_exo2.clone(), 22.0),
                                    TextColor(if is_active {
                                        ui_palette::TEXT_WHITE
                                    } else {
                                        ui_palette::TAB_INACTIVE_TEXT
                                    }),
                                ));
                            });
                        }
                    });

                // Tab content panel
                tabs_area
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            padding: UiRect::all(Val::Px(24.0)),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::bottom(Val::Px(16.0)),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(ui_palette::PANEL_BG),
                        BorderColor::all(ui_palette::DISABLED_BORDER),
                    ))
                    .with_children(|card| {
                        // 1. Gameplay tab panel: Language, Diagonal Movement, Dissolve Animation, Reset Data
                        card.spawn((
                            SettingsTabPanel(SettingsTab::Gameplay),
                            Node {
                                display: if active_tab == SettingsTab::Gameplay {
                                    Display::Flex
                                } else {
                                    Display::None
                                },
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                row_gap: Val::Px(32.0),
                                ..default()
                            },
                        ))
                        .with_children(|rows| {
                            spawn_toggle_row(
                                rows,
                                &assets,
                                loc.tr("LANGUAGE"),
                                loc.locale.display_name(),
                                SettingsText::LangLabel,
                                SettingsText::LangButton,
                                SettingsButton::ToggleLanguage,
                            );

                            let diag_key = if save_data.allow_diagonal_movement {
                                "ENABLED"
                            } else {
                                "DISABLED"
                            };
                            spawn_toggle_row(
                                rows,
                                &assets,
                                loc.tr("DIAGONAL_MOVEMENT"),
                                loc.tr(diag_key),
                                SettingsText::DiagonalLabel,
                                SettingsText::DiagonalButton,
                                SettingsButton::ToggleDiagonalMovement,
                            );

                            let dissolve_key = if save_data.dissolve_animation_enabled {
                                "ENABLED"
                            } else {
                                "DISABLED"
                            };
                            spawn_toggle_row(
                                rows,
                                &assets,
                                loc.tr("DISSOLVE_ANIMATION"),
                                loc.tr(dissolve_key),
                                SettingsText::DissolveAnimLabel,
                                SettingsText::DissolveAnimButton,
                                SettingsButton::ToggleDissolveAnimation,
                            );

                            rows.spawn(Node {
                                width: Val::Percent(100.0),
                                justify_content: JustifyContent::Center,
                                margin: UiRect::top(Val::Px(16.0)),
                                ..default()
                            })
                            .with_children(|row| {
                                row.spawn((
                                    SettingsButton::ResetData,
                                    UiButton,
                                    Hovered::default(),
                                    StyledButton::default(),
                                    widget::styled_button_node(240.0),
                                    BackgroundColor(ui_palette::PANEL_BG),
                                    BorderColor::all(ui_palette::BUTTON_BORDER),
                                ))
                                .with_children(|btn| {
                                    btn.spawn((
                                        SettingsText::ResetButton,
                                        Text::new(loc.tr("RESET_DATA")),
                                        widget::text_font(assets.font_exo2.clone(), 24.0),
                                        TextColor(ui_palette::TEXT_WHITE),
                                    ));
                                });
                            });
                        });

                        // 2. Sound tab panel: Music Volume, Sound Effects
                        card.spawn((
                            SettingsTabPanel(SettingsTab::Sound),
                            Node {
                                display: if active_tab == SettingsTab::Sound {
                                    Display::Flex
                                } else {
                                    Display::None
                                },
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                row_gap: Val::Px(40.0),
                                ..default()
                            },
                        ))
                        .with_children(|rows| {
                            spawn_stepper_row(
                                rows,
                                &assets,
                                loc.tr("MUSIC_VOLUME"),
                                save_data.music_volume * 100.0,
                                format!("{}%", (save_data.music_volume * 100.0).round() as i32),
                                SettingsText::MusicLabel,
                                SettingsText::MusicValue,
                                SettingsBarFill::Music,
                                SettingsButton::MusicDown,
                                SettingsButton::MusicUp,
                            );

                            spawn_stepper_row(
                                rows,
                                &assets,
                                loc.tr("SOUND_EFFECTS"),
                                save_data.sound_effects_volume * 100.0,
                                format!(
                                    "{}%",
                                    (save_data.sound_effects_volume * 100.0).round() as i32
                                ),
                                SettingsText::SfxLabel,
                                SettingsText::SfxValue,
                                SettingsBarFill::Sfx,
                                SettingsButton::SfxDown,
                                SettingsButton::SfxUp,
                            );
                        });

                        // 3. Graphic tab panel: Unit Dissolve Duration, Boss Dissolve Duration
                        card.spawn((
                            SettingsTabPanel(SettingsTab::Graphic),
                            Node {
                                display: if active_tab == SettingsTab::Graphic {
                                    Display::Flex
                                } else {
                                    Display::None
                                },
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                row_gap: Val::Px(40.0),
                                ..default()
                            },
                        ))
                        .with_children(|rows| {
                            spawn_stepper_row(
                                rows,
                                &assets,
                                loc.tr("UNIT_DISSOLVE_DURATION"),
                                dissolve_duration_percent(save_data.unit_dissolve_duration),
                                format_duration_seconds(save_data.unit_dissolve_duration),
                                SettingsText::UnitDissolveLabel,
                                SettingsText::UnitDissolveValue,
                                SettingsBarFill::UnitDissolve,
                                SettingsButton::UnitDissolveDown,
                                SettingsButton::UnitDissolveUp,
                            );

                            spawn_stepper_row(
                                rows,
                                &assets,
                                loc.tr("BOSS_DISSOLVE_DURATION"),
                                dissolve_duration_percent(save_data.boss_dissolve_duration),
                                format_duration_seconds(save_data.boss_dissolve_duration),
                                SettingsText::BossDissolveLabel,
                                SettingsText::BossDissolveValue,
                                SettingsBarFill::BossDissolve,
                                SettingsButton::BossDissolveDown,
                                SettingsButton::BossDissolveUp,
                            );
                        });
                    });
            });

            // Bottom Return button
            col.spawn((
                SettingsButton::Return,
                UiButton,
                Hovered::default(),
                StyledButton::default(),
                widget::styled_button_node(240.0),
                BackgroundColor(ui_palette::PANEL_BG),
                BorderColor::all(ui_palette::BUTTON_BORDER),
            ))
            .with_children(|btn| {
                btn.spawn((
                    SettingsText::Return,
                    Text::new(loc.tr("RETURN")),
                    widget::text_font(assets.font_exo2.clone(), 24.0),
                    TextColor(ui_palette::TEXT_WHITE),
                ));
            });
        });
    });
}

fn spawn_toggle_row(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    label: &str,
    value_label: &str,
    label_marker: SettingsText,
    value_marker: SettingsText,
    button_action: SettingsButton,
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
                widget::text_font(assets.font_exo2.clone(), 22.0),
                TextColor(ui_palette::TEXT_WHITE),
                Node {
                    flex_shrink: 1.0,
                    ..default()
                },
            ));

            row.spawn((
                button_action,
                UiButton,
                Hovered::default(),
                StyledButton::default(),
                widget::styled_button_node(210.0),
                BackgroundColor(ui_palette::PANEL_BG),
                BorderColor::all(ui_palette::BUTTON_BORDER),
            ))
            .with_children(|btn| {
                btn.spawn((
                    value_marker,
                    Text::new(value_label),
                    widget::text_font(assets.font_exo2.clone(), 22.0),
                    TextColor(ui_palette::TEXT_WHITE),
                ));
            });
        });
}

fn spawn_reset_confirm_popup(commands: &mut Commands, assets: &GameAssets, loc: &Localization) {
    commands
        .spawn((
            DespawnOnExit(AppState::Settings),
            ResetConfirmPopup,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(32.0)),
                ..default()
            },
            BackgroundColor(ui_palette::DIM_OVERLAY),
            GlobalZIndex(80),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        max_width: Val::Px(540.0),
                        padding: UiRect::all(Val::Px(32.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(16.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(24.0),
                        ..default()
                    },
                    BackgroundColor(ui_palette::PANEL_BG),
                    BorderColor::all(ui_palette::BUTTON_BORDER),
                ))
                .with_children(|dialog| {
                    dialog.spawn((
                        Text::new(loc.tr("RESET_DATA")),
                        widget::text_font(assets.font_exo2.clone(), 28.0),
                        TextColor(ui_palette::TEXT_WHITE),
                        TextLayout::justify(Justify::Center),
                    ));
                    dialog.spawn((
                        Text::new(loc.tr("RESET_DATA_CONFIRM")),
                        widget::text_font(assets.font_exo2.clone(), 22.0),
                        TextColor(ui_palette::TAB_INACTIVE_TEXT),
                        TextLayout::justify(Justify::Center),
                    ));
                    dialog
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::Center,
                            column_gap: Val::Px(20.0),
                            ..default()
                        })
                        .with_children(|btns| {
                            widget::themed_button(
                                btns,
                                assets,
                                loc.tr("CANCEL"),
                                180.0,
                                false,
                                SettingsButton::CancelReset,
                            );
                            widget::themed_button(
                                btns,
                                assets,
                                loc.tr("CONFIRM"),
                                180.0,
                                false,
                                SettingsButton::ConfirmReset,
                            );
                        });
                });
        });
}

fn spawn_stepper_row(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    label: &str,
    fill_percent: f32,
    value_text: String,
    label_marker: SettingsText,
    val_marker: SettingsText,
    fill_marker: SettingsBarFill,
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
                widget::text_font(assets.font_exo2.clone(), 22.0),
                TextColor(ui_palette::TEXT_WHITE),
                Node {
                    width: Val::Px(195.0),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));

            row.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|ctrl| {
                ctrl.spawn((
                    down_btn,
                    UiButton,
                    Hovered::default(),
                    StyledButton::default(),
                    Node {
                        width: Val::Px(44.0),
                        height: Val::Px(44.0),
                        flex_shrink: 0.0,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(ui_palette::PANEL_BG),
                    BorderColor::all(ui_palette::BUTTON_BORDER),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("-"),
                        widget::text_font(assets.font_exo2.clone(), 26.0),
                        TextColor(ui_palette::TEXT_WHITE),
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
                    BackgroundColor(ui_palette::SCREEN_BG),
                    BorderColor::all(ui_palette::DISABLED_BORDER),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        fill_marker,
                        Node {
                            width: Val::Percent(fill_percent.clamp(0.0, 100.0)),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(ui_palette::BUTTON_BORDER),
                    ));
                });

                ctrl.spawn((
                    up_btn,
                    UiButton,
                    Hovered::default(),
                    StyledButton::default(),
                    Node {
                        width: Val::Px(44.0),
                        height: Val::Px(44.0),
                        flex_shrink: 0.0,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(ui_palette::PANEL_BG),
                    BorderColor::all(ui_palette::BUTTON_BORDER),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("+"),
                        widget::text_font(assets.font_exo2.clone(), 26.0),
                        TextColor(ui_palette::TEXT_WHITE),
                    ));
                });

                ctrl.spawn((
                    val_marker,
                    Text::new(value_text),
                    widget::text_font(assets.font_exo2.clone(), 19.0),
                    TextColor(ui_palette::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(60.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            });
        });
}

fn handle_settings_buttons(
    mut commands: Commands,
    assets: Res<GameAssets>,
    keys: Res<ButtonInput<KeyCode>>,
    mut loc: ResMut<Localization>,
    mut save_data: ResMut<SaveData>,
    mut menu_state: ResMut<SettingsMenuState>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    btn_q: Query<&SettingsButton>,
    popup_q: Query<Entity, With<ResetConfirmPopup>>,
    mut bar_q: Query<(&SettingsBarFill, &mut Node), Without<SettingsTabPanel>>,
    mut panel_q: Query<(&SettingsTabPanel, &mut Node), Without<SettingsBarFill>>,
    mut tab_btn_q: Query<(&SettingsTabButton, &mut BackgroundColor, &mut BorderColor)>,
    mut text_q: Query<(&SettingsText, &mut Text, &mut TextColor)>,
) {
    if transition.is_busy() {
        return;
    }

    let popup_open = !popup_q.is_empty();
    if popup_open && keys.just_released(KeyCode::Escape) {
        sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
        for e in &popup_q {
            commands.entity(e).despawn();
        }
        return;
    }

    for ev in clicks.read() {
        let Ok(btn) = btn_q.get(ev.0) else {
            continue;
        };
        if popup_open
            && !matches!(
                btn,
                SettingsButton::ConfirmReset | SettingsButton::CancelReset
            )
        {
            continue;
        }
        match btn {
            SettingsButton::SelectTab(tab) => {
                if menu_state.active_tab != *tab {
                    menu_state.active_tab = *tab;
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                }
            }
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
                    (((save_data.sound_effects_volume - 0.05) * 20.0).round() / 20.0)
                        .clamp(0.0, 1.0);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::SfxUp => {
                save_data.sound_effects_volume =
                    (((save_data.sound_effects_volume + 0.05) * 20.0).round() / 20.0)
                        .clamp(0.0, 1.0);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::UnitDissolveDown => {
                save_data.unit_dissolve_duration =
                    step_dissolve_duration(save_data.unit_dissolve_duration, -1);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::UnitDissolveUp => {
                save_data.unit_dissolve_duration =
                    step_dissolve_duration(save_data.unit_dissolve_duration, 1);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::BossDissolveDown => {
                save_data.boss_dissolve_duration =
                    step_dissolve_duration(save_data.boss_dissolve_duration, -1);
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::BossDissolveUp => {
                save_data.boss_dissolve_duration =
                    step_dissolve_duration(save_data.boss_dissolve_duration, 1);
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
            SettingsButton::ToggleDiagonalMovement => {
                save_data.allow_diagonal_movement = !save_data.allow_diagonal_movement;
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::ToggleDissolveAnimation => {
                save_data.dissolve_animation_enabled = !save_data.dissolve_animation_enabled;
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::ResetData => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                if popup_q.is_empty() {
                    spawn_reset_confirm_popup(&mut commands, &assets, &loc);
                }
                return;
            }
            SettingsButton::CancelReset => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                for e in &popup_q {
                    commands.entity(e).despawn();
                }
                return;
            }
            SettingsButton::ConfirmReset => {
                save_data.reset_to_default();
                loc.set_locale(save_data.locale);
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                for e in &popup_q {
                    commands.entity(e).despawn();
                }
            }
            SettingsButton::Return => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                transition.goto(AppState::Title);
                return;
            }
        }

        let active_tab = menu_state.active_tab;
        for (panel, mut node) in &mut panel_q {
            node.display = if panel.0 == active_tab {
                Display::Flex
            } else {
                Display::None
            };
        }
        for (tab_btn, mut bg, mut border) in &mut tab_btn_q {
            let is_active = tab_btn.0 == active_tab;
            bg.0 = if is_active {
                ui_palette::PANEL_BG
            } else {
                ui_palette::SCREEN_BG
            };
            *border = BorderColor::all(if is_active {
                ui_palette::BUTTON_BORDER
            } else {
                ui_palette::DISABLED_BORDER
            });
        }
        for (kind, mut node) in &mut bar_q {
            node.width = Val::Percent(match kind {
                SettingsBarFill::Music => (save_data.music_volume * 100.0).clamp(0.0, 100.0),
                SettingsBarFill::Sfx => (save_data.sound_effects_volume * 100.0).clamp(0.0, 100.0),
                SettingsBarFill::UnitDissolve => {
                    dissolve_duration_percent(save_data.unit_dissolve_duration)
                }
                SettingsBarFill::BossDissolve => {
                    dissolve_duration_percent(save_data.boss_dissolve_duration)
                }
            });
        }
        for (kind, mut text, mut color) in &mut text_q {
            text.0 = match kind {
                SettingsText::Title => loc.tr("SETTINGS").to_uppercase(),
                SettingsText::TabLabel(tab) => {
                    color.0 = if *tab == active_tab {
                        ui_palette::TEXT_WHITE
                    } else {
                        ui_palette::TAB_INACTIVE_TEXT
                    };
                    loc.tr(tab.title_key()).to_string()
                }
                SettingsText::MusicValue => {
                    format!("{}%", (save_data.music_volume * 100.0).round() as i32)
                }
                SettingsText::SfxValue => {
                    format!(
                        "{}%",
                        (save_data.sound_effects_volume * 100.0).round() as i32
                    )
                }
                SettingsText::UnitDissolveValue => {
                    format_duration_seconds(save_data.unit_dissolve_duration)
                }
                SettingsText::BossDissolveValue => {
                    format_duration_seconds(save_data.boss_dissolve_duration)
                }
                SettingsText::LangButton => loc.locale.display_name().to_string(),
                SettingsText::DiagonalButton => loc
                    .tr(if save_data.allow_diagonal_movement {
                        "ENABLED"
                    } else {
                        "DISABLED"
                    })
                    .to_string(),
                SettingsText::DissolveAnimButton => loc
                    .tr(if save_data.dissolve_animation_enabled {
                        "ENABLED"
                    } else {
                        "DISABLED"
                    })
                    .to_string(),
                SettingsText::MusicLabel => loc.tr("MUSIC_VOLUME").to_string(),
                SettingsText::SfxLabel => loc.tr("SOUND_EFFECTS").to_string(),
                SettingsText::UnitDissolveLabel => loc.tr("UNIT_DISSOLVE_DURATION").to_string(),
                SettingsText::BossDissolveLabel => loc.tr("BOSS_DISSOLVE_DURATION").to_string(),
                SettingsText::LangLabel => loc.tr("LANGUAGE").to_string(),
                SettingsText::DiagonalLabel => loc.tr("DIAGONAL_MOVEMENT").to_string(),
                SettingsText::DissolveAnimLabel => loc.tr("DISSOLVE_ANIMATION").to_string(),
                SettingsText::ResetButton => loc.tr("RESET_DATA").to_string(),
                SettingsText::Return => loc.tr("RETURN").to_string(),
            };
        }
    }
}

fn spawn_credits_menu(mut commands: Commands, assets: Res<GameAssets>, loc: Res<Localization>) {
    widget::screen_root(&mut commands, AppState::Credits, 50.0).with_children(|root| {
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
                    widget::text_font(assets.font_exo2.clone(), 22.0),
                    TextColor(ui_palette::TEXT_WHITE),
                    TextLayout::justify(Justify::Center),
                ));
            });

            widget::themed_button(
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
