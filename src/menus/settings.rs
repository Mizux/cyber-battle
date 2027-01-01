//! The tabbed settings menu (accessible from both the main menu and the pause menu).

use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Button as UiButton;

use crate::{
    AppSystems,
    assets::GameAssets,
    audio::PlaySfxEvent,
    battle::{
        dissolve::{MAX_DISSOLVE_DURATION, MIN_DISSOLVE_DURATION, step_dissolve_duration},
        state::BattleState,
    },
    localization::{Locale, Localization},
    menus::Menu,
    save_data::SaveData,
    screens::Screen,
    theme::prelude::*,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Menu::Settings), spawn_settings_menu);
    app.add_systems(OnExit(Menu::Settings), cleanup_settings_state);
    app.add_systems(
        Update,
        handle_settings_buttons
            .in_set(AppSystems::Update)
            .run_if(in_state(Menu::Settings)),
    );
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

#[derive(Component, Clone, Copy)]
pub(crate) enum SettingsButton {
    SelectTab(SettingsTab),
    ToggleMusic,
    MusicDown,
    MusicUp,
    ToggleSfx,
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

impl SettingsButton {
    fn is_stepper_disabled(self, save_data: &SaveData) -> Option<bool> {
        match self {
            SettingsButton::MusicDown | SettingsButton::MusicUp => Some(!save_data.music_enabled),
            SettingsButton::SfxDown | SettingsButton::SfxUp => {
                Some(!save_data.sound_effects_enabled)
            }
            SettingsButton::UnitDissolveDown
            | SettingsButton::UnitDissolveUp
            | SettingsButton::BossDissolveDown
            | SettingsButton::BossDissolveUp => Some(!save_data.dissolve_animation_enabled),
            _ => None,
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum SettingsText {
    Title,
    TabLabel(SettingsTab),
    MusicToggleLabel,
    MusicToggleButton,
    SfxToggleLabel,
    SfxToggleButton,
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

    widget::menu_root(&mut commands, Menu::Settings, 40.0, ui_palette::SCREEN_BG).with_children(
        |root| {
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

                            // 2. Sound tab panel: Music toggle + volume, Sound Effects toggle + volume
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
                                    row_gap: Val::Px(28.0),
                                    ..default()
                                },
                            ))
                            .with_children(|rows| {
                                let music_key = if save_data.music_enabled {
                                    "ENABLED"
                                } else {
                                    "DISABLED"
                                };
                                spawn_toggle_row(
                                    rows,
                                    &assets,
                                    loc.tr("MUSIC"),
                                    loc.tr(music_key),
                                    SettingsText::MusicToggleLabel,
                                    SettingsText::MusicToggleButton,
                                    SettingsButton::ToggleMusic,
                                );

                                spawn_stepper_row(
                                    rows,
                                    &assets,
                                    StepperRow {
                                        label: loc.tr("MUSIC_VOLUME"),
                                        fill_percent: save_data.music_volume * 100.0,
                                        value_text: format!(
                                            "{}%",
                                            (save_data.music_volume * 100.0).round() as i32
                                        ),
                                        enabled: save_data.music_enabled,
                                        label_marker: SettingsText::MusicLabel,
                                        val_marker: SettingsText::MusicValue,
                                        fill_marker: SettingsBarFill::Music,
                                        down_btn: SettingsButton::MusicDown,
                                        up_btn: SettingsButton::MusicUp,
                                    },
                                );

                                let sfx_key = if save_data.sound_effects_enabled {
                                    "ENABLED"
                                } else {
                                    "DISABLED"
                                };
                                spawn_toggle_row(
                                    rows,
                                    &assets,
                                    loc.tr("SOUND_EFFECTS"),
                                    loc.tr(sfx_key),
                                    SettingsText::SfxToggleLabel,
                                    SettingsText::SfxToggleButton,
                                    SettingsButton::ToggleSfx,
                                );

                                spawn_stepper_row(
                                    rows,
                                    &assets,
                                    StepperRow {
                                        label: loc.tr("SFX_VOLUME"),
                                        fill_percent: save_data.sound_effects_volume * 100.0,
                                        value_text: format!(
                                            "{}%",
                                            (save_data.sound_effects_volume * 100.0).round() as i32
                                        ),
                                        enabled: save_data.sound_effects_enabled,
                                        label_marker: SettingsText::SfxLabel,
                                        val_marker: SettingsText::SfxValue,
                                        fill_marker: SettingsBarFill::Sfx,
                                        down_btn: SettingsButton::SfxDown,
                                        up_btn: SettingsButton::SfxUp,
                                    },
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
                                    StepperRow {
                                        label: loc.tr("UNIT_DISSOLVE_DURATION"),
                                        fill_percent: dissolve_duration_percent(
                                            save_data.unit_dissolve_duration,
                                        ),
                                        value_text: format_duration_seconds(
                                            save_data.unit_dissolve_duration,
                                        ),
                                        enabled: save_data.dissolve_animation_enabled,
                                        label_marker: SettingsText::UnitDissolveLabel,
                                        val_marker: SettingsText::UnitDissolveValue,
                                        fill_marker: SettingsBarFill::UnitDissolve,
                                        down_btn: SettingsButton::UnitDissolveDown,
                                        up_btn: SettingsButton::UnitDissolveUp,
                                    },
                                );

                                spawn_stepper_row(
                                    rows,
                                    &assets,
                                    StepperRow {
                                        label: loc.tr("BOSS_DISSOLVE_DURATION"),
                                        fill_percent: dissolve_duration_percent(
                                            save_data.boss_dissolve_duration,
                                        ),
                                        value_text: format_duration_seconds(
                                            save_data.boss_dissolve_duration,
                                        ),
                                        enabled: save_data.dissolve_animation_enabled,
                                        label_marker: SettingsText::BossDissolveLabel,
                                        val_marker: SettingsText::BossDissolveValue,
                                        fill_marker: SettingsBarFill::BossDissolve,
                                        down_btn: SettingsButton::BossDissolveDown,
                                        up_btn: SettingsButton::BossDissolveUp,
                                    },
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
        },
    );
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
            DespawnOnExit(Menu::Settings),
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
            GlobalZIndex(120),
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

struct StepperRow<'a> {
    label: &'a str,
    fill_percent: f32,
    value_text: String,
    enabled: bool,
    label_marker: SettingsText,
    val_marker: SettingsText,
    fill_marker: SettingsBarFill,
    down_btn: SettingsButton,
    up_btn: SettingsButton,
}

fn spawn_stepper_button(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    action: SettingsButton,
    glyph: &str,
    disabled: bool,
) {
    let mut ec = parent.spawn((
        action,
        UiButton,
        Hovered::default(),
        StyledButton { disabled },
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
        BackgroundColor(if disabled {
            ui_palette::SCREEN_BG
        } else {
            ui_palette::PANEL_BG
        }),
        BorderColor::all(if disabled {
            ui_palette::DISABLED_BORDER
        } else {
            ui_palette::BUTTON_BORDER
        }),
    ));
    if disabled {
        ec.insert(InteractionDisabled);
    }
    ec.with_children(|b| {
        b.spawn((
            Text::new(glyph),
            widget::text_font(assets.font_exo2.clone(), 26.0),
            TextColor(if disabled {
                ui_palette::TEXT_DISABLED
            } else {
                ui_palette::TEXT_WHITE
            }),
        ));
    });
}

fn spawn_stepper_row(parent: &mut ChildSpawnerCommands, assets: &GameAssets, spec: StepperRow<'_>) {
    let disabled = !spec.enabled;
    let text_color = if spec.enabled {
        ui_palette::TEXT_WHITE
    } else {
        ui_palette::TEXT_DISABLED
    };
    let bar_fill_color = if spec.enabled {
        ui_palette::BUTTON_BORDER
    } else {
        ui_palette::DISABLED_BORDER
    };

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
                spec.label_marker,
                Text::new(spec.label),
                widget::text_font(assets.font_exo2.clone(), 22.0),
                TextColor(text_color),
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
                spawn_stepper_button(ctrl, assets, spec.down_btn, "-", disabled);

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
                        spec.fill_marker,
                        Node {
                            width: Val::Percent(spec.fill_percent.clamp(0.0, 100.0)),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(bar_fill_color),
                    ));
                });

                spawn_stepper_button(ctrl, assets, spec.up_btn, "+", disabled);

                ctrl.spawn((
                    spec.val_marker,
                    Text::new(spec.value_text),
                    widget::text_font(assets.font_exo2.clone(), 19.0),
                    TextColor(text_color),
                    Node {
                        min_width: Val::Px(60.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            });
        });
}

fn return_target_menu(screen: Screen) -> Menu {
    if screen == Screen::Title {
        Menu::Main
    } else {
        Menu::Pause
    }
}

fn sync_battle_settings(save_data: &SaveData, battle: &mut Option<ResMut<BattleState>>) {
    if let Some(battle) = battle.as_deref_mut() {
        battle.allow_diagonal_movement = save_data.allow_diagonal_movement;
        battle.dissolve_animation_enabled = save_data.dissolve_animation_enabled;
        battle.unit_dissolve_duration = save_data.unit_dissolve_duration;
        battle.boss_dissolve_duration = save_data.boss_dissolve_duration;
    }
}

#[derive(SystemParam)]
struct SettingsUiQueries<'w, 's> {
    btn_q: Query<
        'w,
        's,
        (
            Entity,
            &'static SettingsButton,
            Option<&'static mut StyledButton>,
        ),
    >,
    popup_q: Query<'w, 's, Entity, With<ResetConfirmPopup>>,
    bar_q: Query<
        'w,
        's,
        (
            &'static SettingsBarFill,
            &'static mut Node,
            &'static mut BackgroundColor,
        ),
        (Without<SettingsTabPanel>, Without<SettingsTabButton>),
    >,
    panel_q:
        Query<'w, 's, (&'static SettingsTabPanel, &'static mut Node), Without<SettingsBarFill>>,
    tab_btn_q: Query<
        'w,
        's,
        (
            &'static SettingsTabButton,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        Without<SettingsBarFill>,
    >,
    text_q: Query<
        'w,
        's,
        (
            &'static SettingsText,
            &'static mut Text,
            &'static mut TextColor,
        ),
    >,
}

fn handle_settings_buttons(
    mut commands: Commands,
    assets: Res<GameAssets>,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    mut next_menu: ResMut<NextState<Menu>>,
    mut loc: ResMut<Localization>,
    mut save_data: ResMut<SaveData>,
    mut menu_state: ResMut<SettingsMenuState>,
    mut battle: Option<ResMut<BattleState>>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    mut ui: SettingsUiQueries,
) {
    let popup_open = !ui.popup_q.is_empty();
    if keys.just_released(KeyCode::Escape) {
        sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
        if popup_open {
            for e in &ui.popup_q {
                commands.entity(e).despawn();
            }
        } else {
            next_menu.set(return_target_menu(*screen.get()));
        }
        return;
    }

    for ev in clicks.read() {
        let Ok((_, btn, _)) = ui.btn_q.get(ev.0) else {
            continue;
        };
        let btn = *btn;
        if popup_open
            && !matches!(
                btn,
                SettingsButton::ConfirmReset | SettingsButton::CancelReset
            )
        {
            continue;
        }
        if btn.is_stepper_disabled(&save_data) == Some(true) {
            continue;
        }
        match btn {
            SettingsButton::SelectTab(tab) => {
                if menu_state.active_tab != tab {
                    menu_state.active_tab = tab;
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                }
            }
            SettingsButton::ToggleMusic => {
                save_data.music_enabled = !save_data.music_enabled;
                save_data.save_to_disk();
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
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
            SettingsButton::ToggleSfx => {
                save_data.sound_effects_enabled = !save_data.sound_effects_enabled;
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
                sync_battle_settings(&save_data, &mut battle);
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::UnitDissolveUp => {
                save_data.unit_dissolve_duration =
                    step_dissolve_duration(save_data.unit_dissolve_duration, 1);
                save_data.save_to_disk();
                sync_battle_settings(&save_data, &mut battle);
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::BossDissolveDown => {
                save_data.boss_dissolve_duration =
                    step_dissolve_duration(save_data.boss_dissolve_duration, -1);
                save_data.save_to_disk();
                sync_battle_settings(&save_data, &mut battle);
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::BossDissolveUp => {
                save_data.boss_dissolve_duration =
                    step_dissolve_duration(save_data.boss_dissolve_duration, 1);
                save_data.save_to_disk();
                sync_battle_settings(&save_data, &mut battle);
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
                sync_battle_settings(&save_data, &mut battle);
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::ToggleDissolveAnimation => {
                save_data.dissolve_animation_enabled = !save_data.dissolve_animation_enabled;
                save_data.save_to_disk();
                sync_battle_settings(&save_data, &mut battle);
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            }
            SettingsButton::ResetData => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                if ui.popup_q.is_empty() {
                    spawn_reset_confirm_popup(&mut commands, &assets, &loc);
                }
                return;
            }
            SettingsButton::CancelReset => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                for e in &ui.popup_q {
                    commands.entity(e).despawn();
                }
                return;
            }
            SettingsButton::ConfirmReset => {
                save_data.reset_to_default();
                loc.set_locale(save_data.locale);
                sync_battle_settings(&save_data, &mut battle);
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                for e in &ui.popup_q {
                    commands.entity(e).despawn();
                }
            }
            SettingsButton::Return => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                next_menu.set(return_target_menu(*screen.get()));
                return;
            }
        }

        let active_tab = menu_state.active_tab;
        for (panel, mut node) in &mut ui.panel_q {
            node.display = if panel.0 == active_tab {
                Display::Flex
            } else {
                Display::None
            };
        }
        for (tab_btn, mut bg, mut border) in &mut ui.tab_btn_q {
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
        for (entity, btn, styled) in &mut ui.btn_q {
            if let Some(disabled) = btn.is_stepper_disabled(&save_data) {
                if let Some(mut styled) = styled {
                    styled.disabled = disabled;
                }
                if disabled {
                    commands.entity(entity).insert(InteractionDisabled);
                } else {
                    commands.entity(entity).remove::<InteractionDisabled>();
                }
            }
        }
        for (kind, mut node, mut bg) in &mut ui.bar_q {
            let (pct, enabled) = match kind {
                SettingsBarFill::Music => (
                    (save_data.music_volume * 100.0).clamp(0.0, 100.0),
                    save_data.music_enabled,
                ),
                SettingsBarFill::Sfx => (
                    (save_data.sound_effects_volume * 100.0).clamp(0.0, 100.0),
                    save_data.sound_effects_enabled,
                ),
                SettingsBarFill::UnitDissolve => (
                    dissolve_duration_percent(save_data.unit_dissolve_duration),
                    save_data.dissolve_animation_enabled,
                ),
                SettingsBarFill::BossDissolve => (
                    dissolve_duration_percent(save_data.boss_dissolve_duration),
                    save_data.dissolve_animation_enabled,
                ),
            };
            node.width = Val::Percent(pct);
            bg.0 = if enabled {
                ui_palette::BUTTON_BORDER
            } else {
                ui_palette::DISABLED_BORDER
            };
        }
        let text_color_for = |enabled: bool| {
            if enabled {
                ui_palette::TEXT_WHITE
            } else {
                ui_palette::TEXT_DISABLED
            }
        };
        for (kind, mut text, mut color) in &mut ui.text_q {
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
                SettingsText::MusicToggleLabel => loc.tr("MUSIC").to_string(),
                SettingsText::MusicToggleButton => loc
                    .tr(if save_data.music_enabled {
                        "ENABLED"
                    } else {
                        "DISABLED"
                    })
                    .to_string(),
                SettingsText::SfxToggleLabel => loc.tr("SOUND_EFFECTS").to_string(),
                SettingsText::SfxToggleButton => loc
                    .tr(if save_data.sound_effects_enabled {
                        "ENABLED"
                    } else {
                        "DISABLED"
                    })
                    .to_string(),
                SettingsText::MusicValue => {
                    color.0 = text_color_for(save_data.music_enabled);
                    format!("{}%", (save_data.music_volume * 100.0).round() as i32)
                }
                SettingsText::SfxValue => {
                    color.0 = text_color_for(save_data.sound_effects_enabled);
                    format!(
                        "{}%",
                        (save_data.sound_effects_volume * 100.0).round() as i32
                    )
                }
                SettingsText::UnitDissolveValue => {
                    color.0 = text_color_for(save_data.dissolve_animation_enabled);
                    format_duration_seconds(save_data.unit_dissolve_duration)
                }
                SettingsText::BossDissolveValue => {
                    color.0 = text_color_for(save_data.dissolve_animation_enabled);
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
                SettingsText::MusicLabel => {
                    color.0 = text_color_for(save_data.music_enabled);
                    loc.tr("MUSIC_VOLUME").to_string()
                }
                SettingsText::SfxLabel => {
                    color.0 = text_color_for(save_data.sound_effects_enabled);
                    loc.tr("SFX_VOLUME").to_string()
                }
                SettingsText::UnitDissolveLabel => {
                    color.0 = text_color_for(save_data.dissolve_animation_enabled);
                    loc.tr("UNIT_DISSOLVE_DURATION").to_string()
                }
                SettingsText::BossDissolveLabel => {
                    color.0 = text_color_for(save_data.dissolve_animation_enabled);
                    loc.tr("BOSS_DISSOLVE_DURATION").to_string()
                }
                SettingsText::LangLabel => loc.tr("LANGUAGE").to_string(),
                SettingsText::DiagonalLabel => loc.tr("DIAGONAL_MOVEMENT").to_string(),
                SettingsText::DissolveAnimLabel => loc.tr("DISSOLVE_ANIMATION").to_string(),
                SettingsText::ResetButton => loc.tr("RESET_DATA").to_string(),
                SettingsText::Return => loc.tr("RETURN").to_string(),
            };
        }
    }
}
