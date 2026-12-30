//! Helper functions for creating common themed UI widgets.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Button as UiButton;

use crate::assets::GameAssets;
use crate::data::characters::{CharacterId, get_character_def};
use crate::data::stats::Stats;
use crate::theme::{interaction::StyledButton, palette};

pub fn text_font(font: Handle<Font>, size: f32) -> TextFont {
    TextFont::from_font_size(size).with_font(font)
}

pub fn nine_slice_image(image: Handle<Image>, l: f32, t: f32, r: f32, b: f32) -> ImageNode {
    ImageNode {
        image,
        image_mode: NodeImageMode::Sliced(TextureSlicer {
            border: BorderRect {
                min_inset: Vec2::new(l, t),
                max_inset: Vec2::new(r, b),
            },
            center_scale_mode: SliceScaleMode::Stretch,
            sides_scale_mode: SliceScaleMode::Stretch,
            max_corner_scale: 1.0,
        }),
        ..default()
    }
}

pub fn styled_button_node(min_width: f32) -> Node {
    Node {
        min_width: Val::Px(min_width),
        padding: UiRect {
            left: Val::Px(12.0),
            right: Val::Px(12.0),
            top: Val::Px(16.0),
            bottom: Val::Px(16.0),
        },
        border: UiRect::all(Val::Px(2.0)),
        border_radius: BorderRadius::all(Val::Px(16.0)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// Spawns a full-screen root node that despawns automatically when exiting `state`.
pub fn screen_root<'a, S: States>(
    commands: &'a mut Commands,
    state: S,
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
        BackgroundColor(palette::SCREEN_BG),
    ))
}

/// Spawns a full-screen menu root node above HUD overlays (`GlobalZIndex(110)`).
pub fn menu_root<'a, S: States>(
    commands: &'a mut Commands,
    state: S,
    padding: f32,
    background: Color,
) -> EntityCommands<'a> {
    commands.spawn((
        DespawnOnExit(state),
        GlobalZIndex(110),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            padding: UiRect::all(Val::Px(padding)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(background),
    ))
}

pub fn themed_button<M: Component>(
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
        styled_button_node(min_width),
        BackgroundColor(if disabled {
            palette::SCREEN_BG
        } else {
            palette::PANEL_BG
        }),
        BorderColor::all(if disabled {
            palette::DISABLED_BORDER
        } else {
            palette::BUTTON_BORDER
        }),
    ));
    if disabled {
        ec.insert(InteractionDisabled);
    }
    ec.with_children(|btn| {
        btn.spawn((
            Text::new(label),
            text_font(assets.font_exo2.clone(), 24.0),
            TextColor(if disabled {
                palette::TEXT_DISABLED
            } else {
                palette::TEXT_WHITE
            }),
        ));
    });
}

/// Spawns a 100x100 `UnitIcon` matching `ui/pre_battle_menu/unit_icon.tscn`.
pub fn unit_icon<M: Component>(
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
                palette::BUTTON_BORDER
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
                nine_slice_image(assets.red_panel_border.clone(), 30.0, 30.0, 30.0, 30.0),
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
pub fn unit_stats_container(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    stats: &Stats,
    compare: Option<&Stats>,
) {
    let fmt_val = |base: i32, cmp: Option<i32>| -> (String, Color) {
        if let Some(c) = cmp {
            let diff = base - c;
            if diff > 0 {
                (format!("{base} (+{diff})"), palette::STAT_ADVANTAGE)
            } else if diff < 0 {
                (format!("{base} ({diff})"), palette::STAT_DISADVANTAGE)
            } else {
                (base.to_string(), palette::TEXT_WHITE)
            }
        } else {
            (base.to_string(), palette::TEXT_WHITE)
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
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(palette::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(hp_s),
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(hp_c),
                    Node {
                        min_width: Val::Px(86.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new("LVL:"),
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(palette::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(lvl_s),
                    text_font(assets.font_exo2.clone(), 18.0),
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
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(palette::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(atk_s),
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(atk_c),
                    Node {
                        min_width: Val::Px(86.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new("DEF:"),
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(palette::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(def_s),
                    text_font(assets.font_exo2.clone(), 18.0),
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
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(palette::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(satk_s),
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(satk_c),
                    Node {
                        min_width: Val::Px(86.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new("SDEF:"),
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(palette::TEXT_WHITE),
                    Node {
                        min_width: Val::Px(48.0),
                        ..default()
                    },
                ));
                r.spawn((
                    Text::new(sdef_s),
                    text_font(assets.font_exo2.clone(), 18.0),
                    TextColor(sdef_c),
                ));
            });
        });
}
