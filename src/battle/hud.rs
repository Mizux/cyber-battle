use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiButton;
use rand::Rng;

use crate::assets::GameAssets;
use crate::audio::{MusicCommand, PlaySfxEvent};
use crate::data::battle::DragMode;
use crate::data::characters::get_character_def;
use crate::data::skills::get_skill_def;
use crate::localization::Localization;
use crate::save_data::SaveData;
use crate::screens::{Screen, transition::SceneTransition};
use crate::theme::prelude::*;

use super::BattleSystems;

use super::grid::UnitId;
use super::state::{BattlePhase, BattleState};
use super::vfx::SimpleParticle;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            handle_battle_hud_actions,
            update_battle_hud_display,
            update_battle_reward_counters,
        )
            .chain()
            .in_set(BattleSystems::Hud),
    );
}

#[derive(Component)]
pub struct DragBarFill;

#[derive(Component)]
pub struct TurnCountHudText;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleRewardCounter {
    Money,
    Exp,
    Chest,
}

#[derive(Component)]
pub struct BattleRewardsHudRow;

#[derive(Component)]
pub struct WeaponTriangleHudRow;

#[derive(Component)]
pub enum BattleHudButton {
    ToggleDragMode,
    GiveUp,
    VictoryContinue,
    DefeatTryAgain,
    DefeatQuit,
    InspectTab(usize),
    InspectClose,
}

#[derive(Component)]
pub struct DragModeButtonIcon;

#[derive(Component)]
pub struct DragModeButtonLabel;

#[derive(Component)]
pub struct WaveBannerRoot;

#[derive(Component)]
pub struct WaveBannerText;

#[derive(Component)]
pub struct TutorialSwapPromptOverlay;

#[derive(Component)]
pub struct TutorialSwapPromptText;

#[derive(Component)]
pub struct VictoryOverlayRoot;

#[derive(Component)]
pub struct VictoryDragTimeText;

#[derive(Component)]
pub struct VictoryTurnCountText;

#[derive(Component)]
pub struct DefeatOverlayRoot;

#[derive(Component)]
pub struct InspectOverlayRoot;

#[derive(Resource, Default)]
pub struct HudInspectTracker {
    pub shown_unit: Option<UnitId>,
    pub shown_tab: usize,
    pub victory_particle_timer: f32,
}

pub fn spawn_battle_hud(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
) {
    spawn_battle_hud_inner(&mut commands, &assets, &loc, &save_data);
}

pub fn spawn_battle_hud_inner(
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    save_data: &SaveData,
) {
    commands.insert_resource(HudInspectTracker::default());

    // 1. Top HUD Bar (`720 x 120`, matching `board/battle.tscn`)
    commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Px(120.0),
                padding: UiRect {
                    left: Val::Px(20.0),
                    right: Val::Px(20.0),
                    top: Val::Px(12.0),
                    bottom: Val::Px(12.0),
                },
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                ..default()
            },
            GlobalZIndex(20),
            Pickable::IGNORE,
        ))
        .with_children(|bar| {
            // Left column (250px): Drag Timer row + Battle Rewards row (Money, EXP, Chests)
            bar.spawn((
                Node {
                    width: Val::Px(250.0),
                    height: Val::Px(96.0),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|left| {
                // Drag timer row
                left.spawn((
                    Node {
                        height: Val::Px(52.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn((
                        ImageNode::new(assets.clock_icon.clone()),
                        Node {
                            width: Val::Px(32.0),
                            height: Val::Px(32.0),
                            ..default()
                        },
                    ));

                    row.spawn((
                        widget::nine_slice_image(assets.big_bar_bg.clone(), 10.0, 6.0, 10.0, 6.0),
                        Node {
                            width: Val::Px(200.0),
                            height: Val::Px(18.0),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                    ))
                    .with_children(|pbar| {
                        pbar.spawn((
                            DragBarFill,
                            widget::nine_slice_image(
                                assets.big_bar_yellow.clone(),
                                10.0,
                                6.0,
                                10.0,
                                6.0,
                            ),
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                        ));
                    });
                });

                // Battle reward counters row: Money, EXP, Chests
                left.spawn((
                    BattleRewardsHudRow,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(32.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: Val::Px(8.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|rewards| {
                    for (icon, kind) in [
                        (assets.coin_icon.clone(), BattleRewardCounter::Money),
                        (assets.exp_icon.clone(), BattleRewardCounter::Exp),
                        (assets.chest_icon.clone(), BattleRewardCounter::Chest),
                    ] {
                        rewards
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(5.0),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ))
                            .with_children(|item| {
                                item.spawn((
                                    ImageNode::new(icon),
                                    Node {
                                        width: Val::Px(26.0),
                                        height: Val::Px(26.0),
                                        flex_shrink: 0.0,
                                        ..default()
                                    },
                                ));
                                item.spawn((
                                    kind,
                                    Text::new("0"),
                                    widget::text_font(assets.font_exo2.clone(), 18.0),
                                    TextColor(ui_palette::TEXT_WHITE),
                                ));
                            });
                    }
                });
            });

            // Middle column: Turn label + count
            bar.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(96.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|mid| {
                mid.spawn((
                    Text::new("Turn"),
                    widget::text_font(assets.font_exo2.clone(), 22.0),
                    TextColor(ui_palette::TEXT_WHITE),
                ));
                mid.spawn((
                    TurnCountHudText,
                    Text::new("1"),
                    widget::text_font(assets.font_cinzel.clone(), 38.0),
                    TextColor(ui_palette::TEXT_WHITE),
                ));
            });

            // Right column: Action buttons row (`Click`/`Hold`, `Give up`) + Weapon triangle row below
            let (dm_icon, dm_key) = match save_data.drag_mode {
                DragMode::Click => (assets.click_icon.clone(), "CLICK"),
                DragMode::Hold => (assets.drag_icon.clone(), "HOLD"),
            };
            bar.spawn((
                Node {
                    height: Val::Px(96.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|right| {
                right
                    .spawn((
                        Node {
                            height: Val::Px(52.0),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(10.0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|btns| {
                        // Drag mode toggle button (`Click` / `Hold`)
                        btns.spawn((
                            BattleHudButton::ToggleDragMode,
                            UiButton,
                            Hovered::default(),
                            StyledButton::default(),
                            Node {
                                width: Val::Px(112.0),
                                height: Val::Px(52.0),
                                padding: UiRect::horizontal(Val::Px(8.0)),
                                border: UiRect::all(Val::Px(2.0)),
                                border_radius: BorderRadius::all(Val::Px(14.0)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                column_gap: Val::Px(6.0),
                                ..default()
                            },
                            BackgroundColor(ui_palette::PANEL_BG),
                            BorderColor::all(ui_palette::BUTTON_BORDER),
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                DragModeButtonIcon,
                                ImageNode::new(dm_icon),
                                Node {
                                    width: Val::Px(26.0),
                                    height: Val::Px(26.0),
                                    ..default()
                                },
                            ));
                            btn.spawn((
                                DragModeButtonLabel,
                                Text::new(loc.tr(dm_key)),
                                widget::text_font(assets.font_exo2.clone(), 18.0),
                                TextColor(ui_palette::TEXT_WHITE),
                            ));
                        });

                        // Give up button
                        btns.spawn((
                            BattleHudButton::GiveUp,
                            UiButton,
                            Hovered::default(),
                            StyledButton::default(),
                            Node {
                                min_width: Val::Px(104.0),
                                height: Val::Px(52.0),
                                padding: UiRect::horizontal(Val::Px(12.0)),
                                border: UiRect::all(Val::Px(2.0)),
                                border_radius: BorderRadius::all(Val::Px(14.0)),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            BackgroundColor(ui_palette::PANEL_BG),
                            BorderColor::all(ui_palette::BUTTON_BORDER),
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                Text::new(loc.tr("GIVE_UP")),
                                widget::text_font(assets.font_exo2.clone(), 20.0),
                                TextColor(ui_palette::TEXT_WHITE),
                            ));
                        });
                    });

                // Weapon triangle row: Sword > Gun > Spear > Sword
                right
                    .spawn((
                        WeaponTriangleHudRow,
                        Node {
                            height: Val::Px(32.0),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            column_gap: Val::Px(0.0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|tri| {
                        let icons = [
                            assets.sword_icon.clone(),
                            assets.arrow_right.clone(),
                            assets.gun_icon.clone(),
                            assets.arrow_right.clone(),
                            assets.spear_icon.clone(),
                            assets.arrow_right.clone(),
                            assets.sword_icon.clone(),
                        ];
                        for (idx, icon) in icons.into_iter().enumerate() {
                            let size = if idx % 2 == 1 { 22.0 } else { 30.0 };
                            tri.spawn((
                                ImageNode::new(icon),
                                Node {
                                    width: Val::Px(size),
                                    height: Val::Px(size),
                                    ..default()
                                },
                            ));
                        }
                    });
            });
        });

    // 2. Enemy Phase Banner (`BATTLE X/Y`)
    commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            WaveBannerRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(30),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|center| {
            center
                .spawn((
                    widget::nine_slice_image(
                        assets.bright_red_panel_transparent.clone(),
                        26.0,
                        29.0,
                        27.0,
                        19.0,
                    ),
                    Node {
                        width: Val::Px(320.0),
                        height: Val::Px(68.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|panel| {
                    panel.spawn((
                        WaveBannerText,
                        Text::new("BATTLE 1/5"),
                        widget::text_font(assets.font_exo2.clone(), 24.0),
                        TextColor(ui_palette::TEXT_WHITE),
                    ));
                });
        });

    // 3. Tutorial Phase 4 Swap Prompt Overlay
    commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            TutorialSwapPromptOverlay,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(25),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|center| {
            center
                .spawn((
                    widget::nine_slice_image(
                        assets.bright_red_panel_transparent.clone(),
                        24.0,
                        32.0,
                        27.0,
                        29.0,
                    ),
                    Node {
                        width: Val::Px(420.0),
                        padding: UiRect::all(Val::Px(24.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|panel| {
                    panel.spawn((
                        TutorialSwapPromptText,
                        Text::new(loc.tr("TUTORIAL_SWAP_PROMPT")),
                        widget::text_font(assets.font_exo2.clone(), 22.0),
                        TextColor(ui_palette::TEXT_WHITE),
                        TextLayout::justify(Justify::Center),
                        Pickable::IGNORE,
                    ));
                });
        });

    // 4. Victory Overlay
    commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            VictoryOverlayRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(50.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceAround,
                ..default()
            },
            BackgroundColor(ui_palette::DIM_OVERLAY),
            GlobalZIndex(60),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new(loc.tr("VICTORY")),
                widget::text_font(assets.font_exo2.clone(), 64.0),
                TextColor(ui_palette::TEXT_WHITE),
                Node {
                    margin: UiRect::top(Val::Px(120.0)),
                    ..default()
                },
            ));

            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(18.0),
                ..default()
            })
            .with_children(|stats| {
                stats.spawn((
                    VictoryDragTimeText,
                    Text::new(""),
                    widget::text_font(assets.font_exo2.clone(), 24.0),
                    TextColor(ui_palette::TEXT_WHITE),
                ));
                stats.spawn((
                    VictoryTurnCountText,
                    Text::new(""),
                    widget::text_font(assets.font_exo2.clone(), 24.0),
                    TextColor(ui_palette::TEXT_WHITE),
                ));
            });

            root.spawn((
                BattleHudButton::VictoryContinue,
                UiButton,
                Hovered::default(),
                StyledButton::default(),
                widget::styled_button_node(240.0),
                BackgroundColor(ui_palette::PANEL_BG),
                BorderColor::all(ui_palette::BUTTON_BORDER),
            ))
            .with_children(|btn| {
                btn.spawn((
                    Text::new(loc.tr("CONTINUE")),
                    widget::text_font(assets.font_exo2.clone(), 24.0),
                    TextColor(ui_palette::TEXT_WHITE),
                ));
            });
        });

    // 5. Defeat Overlay
    commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            DefeatOverlayRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(50.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceAround,
                ..default()
            },
            BackgroundColor(ui_palette::DIM_OVERLAY),
            GlobalZIndex(60),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new(loc.tr("DEFEAT")),
                widget::text_font(assets.font_exo2.clone(), 64.0),
                TextColor(ui_palette::TEXT_WHITE),
                Node {
                    margin: UiRect::top(Val::Px(120.0)),
                    ..default()
                },
            ));

            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|btns| {
                btns.spawn((
                    BattleHudButton::DefeatTryAgain,
                    UiButton,
                    Hovered::default(),
                    StyledButton::default(),
                    widget::styled_button_node(240.0),
                    BackgroundColor(ui_palette::PANEL_BG),
                    BorderColor::all(ui_palette::BUTTON_BORDER),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new(loc.tr("TRY_AGAIN")),
                        widget::text_font(assets.font_exo2.clone(), 24.0),
                        TextColor(ui_palette::TEXT_WHITE),
                    ));
                });

                btns.spawn((
                    BattleHudButton::DefeatQuit,
                    UiButton,
                    Hovered::default(),
                    StyledButton::default(),
                    widget::styled_button_node(240.0),
                    BackgroundColor(ui_palette::PANEL_BG),
                    BorderColor::all(ui_palette::BUTTON_BORDER),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new(loc.tr("QUIT")),
                        widget::text_font(assets.font_exo2.clone(), 24.0),
                        TextColor(ui_palette::TEXT_WHITE),
                    ));
                });
            });
        });
}

/// Syncs battle HUD progress bar, turn counter, banners, victory/defeat overlays, and inspect overlay.
pub fn update_battle_hud_display(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    battle: Res<BattleState>,
    mut tracker: ResMut<HudInspectTracker>,
    mut drag_fill_q: Query<&mut Node, With<DragBarFill>>,
    mut turn_text_q: Query<
        &mut Text,
        (
            With<TurnCountHudText>,
            Without<WaveBannerText>,
            Without<VictoryDragTimeText>,
            Without<VictoryTurnCountText>,
        ),
    >,
    mut banner_vis_q: Query<
        &mut Visibility,
        (
            With<WaveBannerRoot>,
            Without<TutorialSwapPromptOverlay>,
            Without<VictoryOverlayRoot>,
            Without<DefeatOverlayRoot>,
        ),
    >,
    mut banner_text_q: Query<
        &mut Text,
        (
            With<WaveBannerText>,
            Without<TurnCountHudText>,
            Without<VictoryDragTimeText>,
            Without<VictoryTurnCountText>,
        ),
    >,
    mut tut_vis_q: Query<
        &mut Visibility,
        (
            With<TutorialSwapPromptOverlay>,
            Without<WaveBannerRoot>,
            Without<VictoryOverlayRoot>,
            Without<DefeatOverlayRoot>,
        ),
    >,
    mut vic_vis_q: Query<
        &mut Visibility,
        (
            With<VictoryOverlayRoot>,
            Without<WaveBannerRoot>,
            Without<TutorialSwapPromptOverlay>,
            Without<DefeatOverlayRoot>,
        ),
    >,
    mut def_vis_q: Query<
        &mut Visibility,
        (
            With<DefeatOverlayRoot>,
            Without<WaveBannerRoot>,
            Without<TutorialSwapPromptOverlay>,
            Without<VictoryOverlayRoot>,
        ),
    >,
    mut vic_drag_q: Query<
        &mut Text,
        (
            With<VictoryDragTimeText>,
            Without<TurnCountHudText>,
            Without<WaveBannerText>,
            Without<VictoryTurnCountText>,
        ),
    >,
    mut vic_turn_q: Query<
        &mut Text,
        (
            With<VictoryTurnCountText>,
            Without<TurnCountHudText>,
            Without<WaveBannerText>,
            Without<VictoryDragTimeText>,
        ),
    >,
    inspect_root_q: Query<Entity, With<InspectOverlayRoot>>,
) {
    if let Ok(mut node) = drag_fill_q.single_mut() {
        node.width = Val::Percent(battle.drag_bar_percent.clamp(0.0, 100.0));
    }

    if let Ok(mut txt) = turn_text_q.single_mut() {
        let s = battle.player_turn_count.max(1).to_string();
        if txt.0 != s {
            txt.0 = s;
        }
    }

    if let Ok(mut vis) = banner_vis_q.single_mut() {
        *vis = if battle.banner_alpha > 0.02 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut txt) = banner_text_q.single_mut()
        && txt.0 != battle.banner_text
    {
        txt.0 = battle.banner_text.clone();
    }

    if let Ok(mut vis) = tut_vis_q.single_mut() {
        *vis = if battle.tutorial_phase4_prompt_visible && !battle.is_battle_finished {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    let is_victory = matches!(battle.phase, BattlePhase::Victory);
    let is_defeat = matches!(battle.phase, BattlePhase::Defeat);

    if let Ok(mut vis) = vic_vis_q.single_mut() {
        *vis = if is_victory {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut vis) = def_vis_q.single_mut() {
        *vis = if is_defeat {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if is_victory {
        if let Ok(mut t) = vic_drag_q.single_mut() {
            let formatted = loc
                .tr("TOTAL_DRAG_TIME")
                .replace("{time}", &format!("{:.1}", battle.total_drag_time_seconds));
            if t.0 != formatted {
                t.0 = formatted;
            }
        }
        if let Ok(mut t) = vic_turn_q.single_mut() {
            let formatted = loc
                .tr("TURN_COUNT")
                .replace("{count}", &battle.player_turn_count.to_string());
            if t.0 != formatted {
                t.0 = formatted;
            }
        }

        tracker.victory_particle_timer += time.delta_secs();
        if tracker.victory_particle_timer >= 0.12 {
            tracker.victory_particle_timer = 0.0;
            let mut rng = rand::rng();
            let x = rng.random_range(-300.0..300.0);
            let y = 240.0 + rng.random_range(-16.0..16.0);
            commands.spawn((
                DespawnOnExit(Screen::Gameplay),
                Sprite {
                    image: assets.vfx_spotlight.clone(),
                    color: ui_palette::VICTORY_PARTICLE,
                    ..default()
                },
                Transform::from_translation(Vec3::new(x, y, 24.0)).with_scale(Vec3::splat(0.45)),
                SimpleParticle {
                    velocity: Vec2::new(
                        rng.random_range(-60.0..60.0),
                        rng.random_range(30.0..90.0),
                    ),
                    gravity: Vec2::new(0.0, 30.0),
                    damping: 0.0,
                    elapsed: 0.0,
                    lifetime: 1.4,
                    start_color: ui_palette::VICTORY_PARTICLE,
                    end_color: ui_palette::VICTORY_PARTICLE.with_alpha(0.0),
                    start_scale: 0.45,
                    peak_scale: 0.5,
                    end_scale: 0.0,
                    angular_vel: 0.0,
                },
            ));
        }
    }

    if tracker.shown_unit != battle.inspecting_unit || tracker.shown_tab != battle.inspect_tab {
        for e in &inspect_root_q {
            commands.entity(e).despawn();
        }
        tracker.shown_unit = battle.inspecting_unit;
        tracker.shown_tab = battle.inspect_tab;

        if let Some(uid) = battle.inspecting_unit
            && let Some(unit) = battle.units.get(&uid)
        {
            spawn_in_battle_inspect_overlay(&mut commands, &assets, &loc, unit, battle.inspect_tab);
        }
    }
}

/// Syncs the battle reward counter texts (Money, EXP, Chests) from `BattleState`.
pub fn update_battle_reward_counters(
    battle: Res<BattleState>,
    mut reward_q: Query<(&BattleRewardCounter, &mut Text)>,
) {
    for (kind, mut txt) in &mut reward_q {
        let value = match kind {
            BattleRewardCounter::Money => battle.money_earned,
            BattleRewardCounter::Exp => battle.exp_earned,
            BattleRewardCounter::Chest => battle.chests_earned,
        };
        let s = value.to_string();
        if txt.0 != s {
            txt.0 = s;
        }
    }
}

/// Handles all battle HUD and overlay button activations.
pub fn handle_battle_hud_actions(
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    mut save_data: ResMut<SaveData>,
    mut battle: ResMut<BattleState>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut music_writer: MessageWriter<MusicCommand>,
    mut clicks: MessageReader<UiButtonActivated>,
    btn_q: Query<&BattleHudButton>,
    mut dm_icon_q: Query<&mut ImageNode, With<DragModeButtonIcon>>,
    mut dm_label_q: Query<&mut Text, With<DragModeButtonLabel>>,
) {
    for ev in clicks.read() {
        let Ok(btn) = btn_q.get(ev.0) else {
            continue;
        };
        match btn {
            BattleHudButton::ToggleDragMode => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                let next_mode = match battle.drag_mode {
                    DragMode::Click => DragMode::Hold,
                    DragMode::Hold => DragMode::Click,
                };
                battle.drag_mode = next_mode;
                save_data.drag_mode = next_mode;
                save_data.save_to_disk();
                if let Ok(mut img) = dm_icon_q.single_mut() {
                    img.image = match next_mode {
                        DragMode::Click => assets.click_icon.clone(),
                        DragMode::Hold => assets.drag_icon.clone(),
                    };
                }
                if let Ok(mut lbl) = dm_label_q.single_mut() {
                    lbl.0 = loc
                        .tr(match next_mode {
                            DragMode::Click => "CLICK",
                            DragMode::Hold => "HOLD",
                        })
                        .to_string();
                }
            }
            BattleHudButton::GiveUp => {
                if !battle.is_battle_finished {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    battle.phase = BattlePhase::Defeat;
                    battle.is_battle_finished = true;
                    battle.tutorial_phase4_prompt_visible = false;
                    music_writer.write(MusicCommand::Stop);
                }
            }
            BattleHudButton::VictoryContinue => {
                if !transition.is_busy() {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    music_writer.write(MusicCommand::FadeOut(0.9));
                    if battle.battle_def.has_post_battle_cutscene {
                        transition.goto(Screen::PostBattleScriptCutscene);
                    } else {
                        save_data.mark_chapter_cleared(battle.chapter_id);
                        save_data.save_to_disk();
                        transition.goto(Screen::PreBattle);
                    }
                }
            }
            BattleHudButton::DefeatTryAgain => {
                if !transition.is_busy() {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    transition.restart(Screen::Gameplay);
                }
            }
            BattleHudButton::DefeatQuit => {
                if !transition.is_busy() {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    music_writer.write(MusicCommand::Stop);
                    transition.goto(Screen::PreBattle);
                }
            }
            BattleHudButton::InspectTab(tab) => {
                if battle.inspect_tab != *tab {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    battle.inspect_tab = *tab;
                }
            }
            BattleHudButton::InspectClose => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                battle.inspecting_unit = None;
            }
        }
    }
}

fn spawn_in_battle_inspect_overlay(
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    unit: &super::logic::UnitData,
    active_tab: usize,
) {
    let char_def = get_character_def(unit.character_id);
    let is_enemy = !unit.is_player();
    let unlocked = unit.unlocked_skills();

    commands
        .spawn((
            DespawnOnExit(Screen::Gameplay),
            InspectOverlayRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(36.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(ui_palette::SCREEN_BG),
            GlobalZIndex(80),
        ))
        .with_children(|root| {
            root.spawn((
                Text::new(loc.tr(&char_def.name).to_uppercase()),
                widget::text_font(assets.font_exo2.clone(), 28.0),
                TextColor(ui_palette::TEXT_WHITE),
                Node {
                    align_self: AlignSelf::Center,
                    ..default()
                },
            ));

            root.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    ImageNode::new(assets.full_portrait(unit.character_id)),
                    Node {
                        width: Val::Px(260.0),
                        height: Val::Px(260.0),
                        ..default()
                    },
                ));

                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|right| {
                    right
                        .spawn((
                            widget::nine_slice_image(
                                assets.red_panel_border.clone(),
                                30.0,
                                30.0,
                                30.0,
                                30.0,
                            ),
                            Node {
                                width: Val::Px(100.0),
                                height: Val::Px(100.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                        ))
                        .with_children(|icon_box| {
                            icon_box.spawn((
                                ImageNode::new(assets.portrait(unit.character_id)),
                                Node {
                                    width: Val::Px(90.0),
                                    height: Val::Px(90.0),
                                    ..default()
                                },
                            ));
                            icon_box.spawn((
                                ImageNode::new(assets.weapon_icon(unit.current_stats.weapon_type)),
                                Node {
                                    position_type: PositionType::Absolute,
                                    right: Val::Px(-8.0),
                                    top: Val::Px(-8.0),
                                    width: Val::Px(40.0),
                                    height: Val::Px(40.0),
                                    ..default()
                                },
                            ));
                        });

                    let base = &unit.base_stats;
                    let cur = &unit.current_stats;
                    spawn_stat_line(
                        right,
                        assets,
                        "HP:",
                        format!("{}/{}", cur.health, base.health),
                        ui_palette::TEXT_WHITE,
                        ui_palette::TEXT_WHITE,
                    );
                    spawn_stat_pair_line(
                        right,
                        assets,
                        "ATK:",
                        cur.attack,
                        base.attack,
                        "DEF:",
                        cur.defense,
                        base.defense,
                    );
                    spawn_stat_pair_line(
                        right,
                        assets,
                        "SATK:",
                        cur.spiritual_attack,
                        base.spiritual_attack,
                        "SDEF:",
                        cur.spiritual_defense,
                        base.spiritual_defense,
                    );
                });
            });

            // Tab bar (`SKILLS_TAB` / `STATUS_EFFECTS_TAB`)
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|tabs| {
                for (idx, key) in [(0, "SKILLS_TAB"), (1, "STATUS_EFFECTS_TAB")] {
                    let is_active = active_tab == idx;
                    tabs.spawn((
                        BattleHudButton::InspectTab(idx),
                        UiButton,
                        Hovered::default(),
                        Node {
                            padding: UiRect {
                                left: Val::Px(14.0),
                                right: Val::Px(14.0),
                                top: Val::Px(8.0),
                                bottom: Val::Px(8.0),
                            },
                            border: UiRect {
                                left: Val::Px(2.0),
                                right: Val::Px(2.0),
                                top: Val::Px(2.0),
                                bottom: Val::Px(0.0),
                            },
                            border_radius: BorderRadius::top(Val::Px(12.0)),
                            ..default()
                        },
                        BackgroundColor(if is_active {
                            ui_palette::PANEL_BG
                        } else {
                            ui_palette::SCREEN_BG
                        }),
                        BorderColor::all(ui_palette::DISABLED_BORDER),
                    ))
                    .with_children(|t| {
                        t.spawn((
                            Text::new(loc.tr(key)),
                            widget::text_font(assets.font_exo2.clone(), 20.0),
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
            root.spawn((
                Node {
                    flex_grow: 1.0,
                    width: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(16.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                BackgroundColor(ui_palette::PANEL_BG),
                BorderColor::all(ui_palette::DISABLED_BORDER),
            ))
            .with_children(|panel| {
                if active_tab == 0 {
                    for &skill_id in &unit.skills {
                        let sk = get_skill_def(skill_id);
                        let is_locked = !unlocked.contains(&skill_id);
                        let label = sk.format_label(loc, true, !is_enemy);
                        panel
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::FlexStart,
                                column_gap: Val::Px(10.0),
                                ..default()
                            })
                            .with_children(|row| {
                                row.spawn((
                                    ImageNode::new(assets.weapon_icon(sk.primary_weapon_type)),
                                    Node {
                                        width: Val::Px(32.0),
                                        height: Val::Px(32.0),
                                        flex_shrink: 0.0,
                                        ..default()
                                    },
                                ));
                                row.spawn((
                                    Text::new(label),
                                    widget::text_font(assets.font_exo2.clone(), 20.0),
                                    TextColor(if is_locked {
                                        ui_palette::LOCKED_TEXT
                                    } else {
                                        ui_palette::TEXT_WHITE
                                    }),
                                ));
                            });
                    }
                } else if unit.status_effects.is_empty() {
                    panel.spawn((
                        Text::new(loc.tr("NONE")),
                        widget::text_font(assets.font_exo2.clone(), 20.0),
                        TextColor(ui_palette::TAB_INACTIVE_TEXT),
                    ));
                } else {
                    for se in &unit.status_effects {
                        panel.spawn((
                            Text::new(se.description(loc)),
                            widget::text_font(assets.font_exo2.clone(), 20.0),
                            TextColor(ui_palette::TEXT_WHITE),
                        ));
                    }
                }
            });

            root.spawn((
                BattleHudButton::InspectClose,
                UiButton,
                Hovered::default(),
                StyledButton::default(),
                Node {
                    align_self: AlignSelf::Center,
                    ..widget::styled_button_node(240.0)
                },
                BackgroundColor(ui_palette::PANEL_BG),
                BorderColor::all(ui_palette::BUTTON_BORDER),
            ))
            .with_children(|btn| {
                btn.spawn((
                    Text::new(loc.tr("RETURN")),
                    widget::text_font(assets.font_exo2.clone(), 24.0),
                    TextColor(ui_palette::TEXT_WHITE),
                ));
            });
        });
}

fn spawn_stat_line(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    label: &str,
    value: String,
    label_color: Color,
    value_color: Color,
) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|r| {
            r.spawn((
                Text::new(label),
                widget::text_font(assets.font_exo2.clone(), 18.0),
                TextColor(label_color),
            ));
            r.spawn((
                Text::new(value),
                widget::text_font(assets.font_exo2.clone(), 18.0),
                TextColor(value_color),
            ));
        });
}

fn spawn_stat_pair_line(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    l1: &str,
    v1: i32,
    b1: i32,
    l2: &str,
    v2: i32,
    b2: i32,
) {
    let fmt = |v: i32, b: i32| -> (String, Color) {
        let diff = v - b;
        if diff > 0 {
            (format!("{v} (+{diff})"), ui_palette::STAT_ADVANTAGE)
        } else if diff < 0 {
            (format!("{v} ({diff})"), ui_palette::STAT_DISADVANTAGE)
        } else {
            (v.to_string(), ui_palette::TEXT_WHITE)
        }
    };
    let (s1, c1) = fmt(v1, b1);
    let (s2, c2) = fmt(v2, b2);

    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(12.0),
            ..default()
        })
        .with_children(|r| {
            r.spawn((
                Text::new(format!("{l1} ")),
                widget::text_font(assets.font_exo2.clone(), 18.0),
                TextColor(ui_palette::TEXT_WHITE),
            ));
            r.spawn((
                Text::new(s1),
                widget::text_font(assets.font_exo2.clone(), 18.0),
                TextColor(c1),
            ));
            r.spawn((
                Text::new(format!("{l2} ")),
                widget::text_font(assets.font_exo2.clone(), 18.0),
                TextColor(ui_palette::TEXT_WHITE),
            ));
            r.spawn((
                Text::new(s2),
                widget::text_font(assets.font_exo2.clone(), 18.0),
                TextColor(c2),
            ));
        });
}
