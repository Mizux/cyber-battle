use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{Activate, Button as UiButton};

use crate::assets::GameAssets;
use crate::data::characters::{CharacterId, get_character_def};
use crate::data::stats::Stats;
use crate::state::AppState;
use crate::theme::{self, StyledButton};

/// Buffered message emitted whenever any `bevy::ui_widgets::Button` is activated.
#[derive(Message, Debug, Clone, Copy)]
pub struct UiButtonActivated(pub Entity);

/// Global observer bridging Bevy 0.20 `ui_widgets::Activate` entity events to `UiButtonActivated`.
pub fn forward_button_activate(
    activate: On<Activate>,
    mut writer: MessageWriter<UiButtonActivated>,
) {
    writer.write(UiButtonActivated(activate.entity));
}

/// Keeps all `StyledButton` visuals synchronized with Godot `theme.tres` states.
pub fn update_styled_buttons(
    mut btn_q: Query<(
        &StyledButton,
        &Hovered,
        Has<Pressed>,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&Children>,
    )>,
    mut text_q: Query<&mut TextColor>,
) {
    for (styled, hovered, pressed, mut bg, mut border, children) in &mut btn_q {
        if styled.disabled {
            bg.0 = theme::SCREEN_BG;
            *border = BorderColor::all(theme::DISABLED_BORDER);
            if let Some(ch) = children {
                for c in ch.iter() {
                    if let Ok(mut tc) = text_q.get_mut(c) {
                        tc.0 = theme::TEXT_DISABLED;
                    }
                }
            }
            continue;
        }

        *border = BorderColor::all(theme::BUTTON_BORDER);
        bg.0 = if pressed {
            theme::BUTTON_PRESSED_BG
        } else if hovered.get() {
            theme::BUTTON_HOVER_BG
        } else {
            theme::PANEL_BG
        };
        if let Some(ch) = children {
            for c in ch.iter() {
                if let Ok(mut tc) = text_q.get_mut(c) {
                    tc.0 = theme::TEXT_WHITE;
                }
            }
        }
    }
}

pub fn spawn_screen_root<'a>(
    commands: &'a mut Commands,
    state: AppState,
    padding: f32,
) -> EntityCommands<'a> {
    commands.spawn((
        DespawnOnExit(state),
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            padding: UiRect::all(Val::Px(padding)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(theme::SCREEN_BG),
    ))
}

pub fn spawn_themed_button<M: Component>(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    label: &str,
    min_width: f32,
    disabled: bool,
    marker: M,
) {
    let mut ec = parent.spawn((
        marker,
        UiButton,
        Hovered::default(),
        StyledButton { disabled },
        theme::styled_button_node(min_width),
        BackgroundColor(if disabled {
            theme::SCREEN_BG
        } else {
            theme::PANEL_BG
        }),
        BorderColor::all(if disabled {
            theme::DISABLED_BORDER
        } else {
            theme::BUTTON_BORDER
        }),
    ));
    if disabled {
        ec.insert(InteractionDisabled);
    }
    ec.with_children(|btn| {
        btn.spawn((
            Text::new(label),
            theme::text_font(assets.font_exo2.clone(), 24.0),
            TextColor(if disabled {
                theme::TEXT_DISABLED
            } else {
                theme::TEXT_WHITE
            }),
        ));
    });
}

/// Spawns a 100x100 `UnitIcon` matching `ui/pre_battle_menu/unit_icon.tscn`.
pub fn spawn_unit_icon<M: Component>(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    character_id: CharacterId,
    marker: M,
    highlighted: bool,
) {
    let def = get_character_def(character_id);
    parent
        .spawn((
            marker,
            UiButton,
            Hovered::default(),
            Node {
                width: Val::Px(100.0),
                height: Val::Px(100.0),
                flex_shrink: 0.0,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(if highlighted { 3.0 } else { 0.0 })),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BorderColor::all(if highlighted {
                theme::BUTTON_BORDER
            } else {
                Color::NONE
            }),
        ))
        .with_children(|icon_root| {
            // Square BG
            icon_root.spawn((
                ImageNode::new(assets.unit_square_bg_player.clone()),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(96.0),
                    height: Val::Px(96.0),
                    ..default()
                },
            ));
            // Portrait
            icon_root.spawn((
                ImageNode::new(assets.portrait(character_id)),
                Node {
                    width: Val::Px(94.0),
                    height: Val::Px(94.0),
                    ..default()
                },
            ));
            // 9-slice red border overlay
            icon_root.spawn((
                theme::nine_slice_image(assets.red_panel_border.clone(), 30.0, 30.0, 30.0, 30.0),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(100.0),
                    height: Val::Px(100.0),
                    ..default()
                },
            ));
            // Weapon icon top-right
            icon_root.spawn((
                ImageNode::new(assets.weapon_icon(def.weapon_type)),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(-8.0),
                    top: Val::Px(-8.0),
                    width: Val::Px(42.0),
                    height: Val::Px(42.0),
                    ..default()
                },
            ));
        });
}

/// Spawns the 3-row 18px `UnitStatsContainer` with optional comparison diff coloring.
pub fn spawn_unit_stats_container(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    stats: &Stats,
    compare: Option<&Stats>,
) {
    let fmt_val = |base: i32, cmp: Option<i32>| -> (String, Color) {
        if let Some(c) = cmp {
            let diff = base - c;
            if diff > 0 {
                (format!("{base} (+{diff})"), theme::STAT_ADVANTAGE)
            } else if diff < 0 {
                (format!("{base} ({diff})"), theme::STAT_DISADVANTAGE)
            } else {
                (base.to_string(), theme::TEXT_WHITE)
            }
        } else {
            (base.to_string(), theme::TEXT_WHITE)
        }
    };

    let (hp_s, hp_c) = fmt_val(stats.health, compare.map(|c| c.health));
    let (lvl_s, lvl_c) = fmt_val(stats.level, compare.map(|c| c.level));
    let (atk_s, atk_c) = fmt_val(stats.attack, compare.map(|c| c.attack));
    let (def_s, def_c) = fmt_val(stats.defense, compare.map(|c| c.defense));
    let (satk_s, satk_c) = fmt_val(stats.spiritual_attack, compare.map(|c| c.spiritual_attack));
    let (sdef_s, sdef_c) = fmt_val(
        stats.spiritual_defense,
        compare.map(|c| c.spiritual_defense),
    );

    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0),
            ..default()
        })
        .with_children(|col| {
            // Row 1: HP / LVL
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|r| {
                r.spawn((
                    Text::new("HP:"),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(theme::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(hp_s),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(hp_c),
                    Node {
                        min_width: Val::Px(86.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new("LVL:"),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(theme::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(lvl_s),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(lvl_c),
                ));
            });

            // Row 2: ATK / DEF
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|r| {
                r.spawn((
                    Text::new("ATK:"),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(theme::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(atk_s),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(atk_c),
                    Node {
                        min_width: Val::Px(86.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new("DEF:"),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(theme::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(def_s),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(def_c),
                ));
            });

            // Row 3: SATK / SDEF
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|r| {
                r.spawn((
                    Text::new("SATK:"),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(theme::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(satk_s),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(satk_c),
                    Node {
                        min_width: Val::Px(86.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new("SDEF:"),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(theme::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(sdef_s),
                    theme::text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(sdef_c),
                ));
            });
        });
}
