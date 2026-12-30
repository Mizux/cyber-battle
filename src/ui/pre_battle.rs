use bevy::prelude::*;

use crate::assets::GameAssets;
use crate::audio::PlaySfxEvent;
use crate::data::chapters::{ChapterId, get_chapter_def};
use crate::data::skills::get_skill_def;
use crate::localization::Localization;
use crate::save_data::{MAX_SQUAD_SIZE, MIN_SQUAD_SIZE, SaveData};
use crate::state::{AppState, NavigationContext, SceneTransition};
use crate::theme;

use super::common::{
    UiButtonActivated, spawn_screen_root, spawn_themed_button, spawn_unit_icon,
    spawn_unit_stats_container,
};

#[derive(Component)]
enum PreBattleButton {
    Chapter(ChapterId),
    Squad,
    MainMenu,
}

#[derive(Component)]
enum SquadButton {
    Change { slot: usize, char_idx: usize },
    AddUnit,
    Return,
}

#[derive(Component)]
struct SquadIconButton {
    slot: usize,
    char_idx: usize,
}

#[derive(Resource, Default)]
struct SquadMenuState {
    selected_swap_slot: Option<usize>,
    last_click: Option<(usize, f64)>,
    needs_rebuild: bool,
}

#[derive(Component)]
enum ChangeUnitButton {
    Choose(usize),
    Remove,
    Return,
}

#[derive(Component)]
struct BenchIconButton(usize);

#[derive(Resource, Default)]
struct BenchClickState {
    last_click: Option<(usize, f64)>,
}

#[derive(Component)]
struct ViewUnitReturnButton;

pub struct PreBattlePlugin;

impl Plugin for PreBattlePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SquadMenuState>()
            .init_resource::<BenchClickState>()
            .add_systems(OnEnter(AppState::PreBattle), spawn_pre_battle_menu)
            .add_systems(
                Update,
                handle_pre_battle_buttons.run_if(in_state(AppState::PreBattle)),
            )
            .add_systems(OnEnter(AppState::Squad), enter_squad_menu)
            .add_systems(
                Update,
                (handle_squad_buttons, rebuild_squad_if_needed)
                    .chain()
                    .run_if(in_state(AppState::Squad)),
            )
            .add_systems(OnEnter(AppState::ChangeUnit), spawn_change_unit_menu)
            .add_systems(
                Update,
                handle_change_unit_buttons.run_if(in_state(AppState::ChangeUnit)),
            )
            .add_systems(OnEnter(AppState::ViewUnit), spawn_view_unit_menu)
            .add_systems(
                Update,
                handle_view_unit_buttons.run_if(in_state(AppState::ViewUnit)),
            );
    }
}

fn spawn_pre_battle_menu(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
) {
    spawn_screen_root(&mut commands, AppState::PreBattle, 44.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            row_gap: Val::Px(20.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                Text::new(loc.tr("BATTLES")),
                theme::text_font(assets.font_exo2.clone(), 28.0),
                TextColor(theme::TEXT_WHITE),
                Node {
                    margin: UiRect::vertical(Val::Px(12.0)),
                    ..default()
                },
            ));

            col.spawn(Node {
                flex_grow: 1.0,
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(18.0),
                ..default()
            })
            .with_children(|list| {
                for unlocked in &save_data.unlocked_chapters {
                    let def = get_chapter_def(unlocked.chapter_id);
                    let info = def.battle_info;

                    list.spawn(Node {
                        width: Val::Px(610.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_themed_button(
                            row,
                            &assets,
                            loc.tr(def.title_key),
                            240.0,
                            false,
                            PreBattleButton::Chapter(def.id),
                        );

                        row.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            min_width: Val::Px(74.0),
                            ..default()
                        })
                        .with_children(|c1| {
                            spawn_weapon_count(
                                c1,
                                &assets,
                                assets.sword_icon.clone(),
                                info.sword_enemy_count,
                            );
                            spawn_weapon_count(
                                c1,
                                &assets,
                                assets.spear_icon.clone(),
                                info.spear_enemy_count,
                            );
                        });

                        row.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            min_width: Val::Px(74.0),
                            ..default()
                        })
                        .with_children(|c2| {
                            spawn_weapon_count(
                                c2,
                                &assets,
                                assets.gun_icon.clone(),
                                info.gun_enemy_count,
                            );
                            spawn_weapon_count(
                                c2,
                                &assets,
                                assets.staff_icon.clone(),
                                info.staff_enemy_count,
                            );
                        });

                        row.spawn((
                            Text::new(format!("{}: {}", loc.tr("BATTLES"), info.phases_count)),
                            theme::text_font(assets.font_exo2.clone(), 22.0),
                            TextColor(theme::TEXT_WHITE),
                        ));
                    });
                }
            });

            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|bottom| {
                spawn_themed_button(
                    bottom,
                    &assets,
                    loc.tr("SQUAD"),
                    240.0,
                    false,
                    PreBattleButton::Squad,
                );
                spawn_themed_button(
                    bottom,
                    &assets,
                    loc.tr("RETURN_TO_MAIN_MENU"),
                    240.0,
                    false,
                    PreBattleButton::MainMenu,
                );
            });
        });
    });
}

fn spawn_weapon_count(
    parent: &mut ChildSpawnerCommands,
    assets: &GameAssets,
    icon: Handle<Image>,
    count: usize,
) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|r| {
            r.spawn((
                ImageNode::new(icon),
                Node {
                    width: Val::Px(32.0),
                    height: Val::Px(32.0),
                    ..default()
                },
            ));
            r.spawn((
                Text::new(count.to_string()),
                theme::text_font(assets.font_exo2.clone(), 22.0),
                TextColor(theme::TEXT_WHITE),
            ));
        });
}

fn handle_pre_battle_buttons(
    assets: Res<GameAssets>,
    mut nav: ResMut<NavigationContext>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    q: Query<&PreBattleButton>,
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
            PreBattleButton::Chapter(chapter_id) => {
                nav.selected_chapter = *chapter_id;
                transition.goto(AppState::ScriptCutscene);
            }
            PreBattleButton::Squad => {
                nav.changed_slot_index = None;
                nav.changed_character_before = None;
                transition.goto(AppState::Squad);
            }
            PreBattleButton::MainMenu => {
                transition.goto(AppState::Title);
            }
        }
    }
}

fn enter_squad_menu(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
    nav: Res<NavigationContext>,
    mut squad_state: ResMut<SquadMenuState>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
) {
    squad_state.selected_swap_slot = None;
    squad_state.last_click = None;
    squad_state.needs_rebuild = false;

    let mut highlight_slot = None;
    if let (Some(slot), Some(before_char)) = (nav.changed_slot_index, nav.changed_character_before)
        && save_data.active_units.len() >= nav.squad_count_before_change
        && save_data.active_units.get(slot).copied() != Some(before_char)
    {
        highlight_slot = Some(slot);
    } else if nav.squad_count_before_change > 0
        && save_data.active_units.len() > nav.squad_count_before_change
    {
        highlight_slot = Some(save_data.active_units.len() - 1);
    }

    if highlight_slot.is_some() {
        sfx_writer.write(PlaySfxEvent::new(assets.sfx_ceramic_place.clone()));
    }

    build_squad_ui(
        &mut commands,
        &assets,
        &loc,
        &save_data,
        highlight_slot,
        None,
    );
}

fn build_squad_ui(
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    save_data: &SaveData,
    highlight_slot: Option<usize>,
    selected_swap_slot: Option<usize>,
) {
    spawn_screen_root(commands, AppState::Squad, 40.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(14.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                Text::new(loc.tr("SQUAD")),
                theme::text_font(assets.font_exo2.clone(), 28.0),
                TextColor(theme::TEXT_WHITE),
            ));
            col.spawn((
                Text::new(loc.tr("SQUAD_DESCRIPTION")),
                theme::text_font(assets.font_exo2.clone(), 20.0),
                TextColor(theme::TAB_INACTIVE_TEXT),
            ));

            col.spawn(Node {
                flex_grow: 1.0,
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                padding: UiRect::all(Val::Px(8.0)),
                overflow: Overflow::scroll_y(),
                ..default()
            })
            .with_children(|list| {
                for (slot, &char_idx) in save_data.active_units.iter().enumerate() {
                    let Some(owned) = save_data.characters.get(char_idx) else {
                        continue;
                    };
                    let stats = owned.compute_stats();
                    let def = owned.def();
                    let is_highlighted =
                        highlight_slot == Some(slot) || selected_swap_slot == Some(slot);

                    list.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_unit_icon(
                            row,
                            assets,
                            owned.character_id,
                            SquadIconButton { slot, char_idx },
                            is_highlighted,
                        );

                        row.spawn(Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|info| {
                            info.spawn((
                                Text::new(loc.tr(&def.name)),
                                theme::text_font(assets.font_exo2.clone(), 24.0),
                                TextColor(theme::TEXT_WHITE),
                            ));
                            spawn_unit_stats_container(info, assets, &stats, None);
                        });

                        spawn_themed_button(
                            row,
                            assets,
                            loc.tr("CHANGE"),
                            120.0,
                            false,
                            SquadButton::Change { slot, char_idx },
                        );
                    });
                }
            });

            if save_data.active_units.len() < MAX_SQUAD_SIZE {
                spawn_themed_button(
                    col,
                    assets,
                    loc.tr("ADD_UNIT"),
                    240.0,
                    false,
                    SquadButton::AddUnit,
                );
            }

            let return_disabled = save_data.active_units.len() < MIN_SQUAD_SIZE;
            spawn_themed_button(
                col,
                assets,
                loc.tr("RETURN"),
                240.0,
                return_disabled,
                SquadButton::Return,
            );
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_squad_buttons(
    time: Res<Time>,
    assets: Res<GameAssets>,
    mut save_data: ResMut<SaveData>,
    mut nav: ResMut<NavigationContext>,
    mut squad_state: ResMut<SquadMenuState>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    btn_q: Query<&SquadButton>,
    icon_q: Query<&SquadIconButton>,
) {
    if transition.is_busy() {
        return;
    }

    let now = time.elapsed_secs_f64();
    for ev in clicks.read() {
        if let Ok(btn) = btn_q.get(ev.0) {
            match btn {
                SquadButton::Change { slot, char_idx } => {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    nav.changing_character_index = Some(*char_idx);
                    nav.changed_slot_index = Some(*slot);
                    nav.changed_character_before = Some(*char_idx);
                    nav.squad_count_before_change = save_data.active_units.len();
                    transition.goto(AppState::ChangeUnit);
                    return;
                }
                SquadButton::AddUnit => {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    nav.changing_character_index = None;
                    nav.changed_slot_index = None;
                    nav.changed_character_before = None;
                    nav.squad_count_before_change = save_data.active_units.len();
                    transition.goto(AppState::ChangeUnit);
                    return;
                }
                SquadButton::Return => {
                    if save_data.active_units.len() >= MIN_SQUAD_SIZE {
                        sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                        nav.changed_slot_index = None;
                        nav.changed_character_before = None;
                        transition.goto(AppState::PreBattle);
                        return;
                    }
                }
            }
        } else if let Ok(icon) = icon_q.get(ev.0) {
            if let Some((prev_slot, prev_t)) = squad_state.last_click
                && prev_slot == icon.slot
                && (now - prev_t) <= 0.35
            {
                squad_state.last_click = None;
                squad_state.selected_swap_slot = None;
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                nav.viewing_character_index = Some(icon.char_idx);
                nav.return_stack.push(AppState::Squad);
                transition.goto(AppState::ViewUnit);
                return;
            }
            squad_state.last_click = Some((icon.slot, now));

            if let Some(first_slot) = squad_state.selected_swap_slot {
                if first_slot == icon.slot {
                    squad_state.selected_swap_slot = None;
                    squad_state.needs_rebuild = true;
                } else if first_slot < save_data.active_units.len()
                    && icon.slot < save_data.active_units.len()
                {
                    save_data.active_units.swap(first_slot, icon.slot);
                    save_data.save_to_disk();
                    sfx_writer.write(PlaySfxEvent::with_db(
                        assets.sfx_ceramic_place.clone(),
                        -3.0,
                    ));
                    squad_state.selected_swap_slot = None;
                    squad_state.needs_rebuild = true;
                }
            } else {
                squad_state.selected_swap_slot = Some(icon.slot);
                squad_state.needs_rebuild = true;
            }
        }
    }
}

fn rebuild_squad_if_needed(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
    mut squad_state: ResMut<SquadMenuState>,
    scoped_q: Query<Entity, With<DespawnOnExit<AppState>>>,
) {
    if !squad_state.needs_rebuild {
        return;
    }
    squad_state.needs_rebuild = false;
    for e in &scoped_q {
        commands.entity(e).despawn();
    }
    build_squad_ui(
        &mut commands,
        &assets,
        &loc,
        &save_data,
        None,
        squad_state.selected_swap_slot,
    );
}

fn spawn_change_unit_menu(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
    nav: Res<NavigationContext>,
    mut click_state: ResMut<BenchClickState>,
) {
    click_state.last_click = None;
    let compare_stats = nav
        .changing_character_index
        .and_then(|idx| save_data.characters.get(idx))
        .map(|c| c.compute_stats());
    let remove_disabled = nav.changing_character_index.is_none();

    spawn_screen_root(&mut commands, AppState::ChangeUnit, 40.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(16.0),
            ..default()
        })
        .with_children(|col| {
            spawn_themed_button(
                col,
                &assets,
                loc.tr("REMOVE"),
                240.0,
                remove_disabled,
                ChangeUnitButton::Remove,
            );

            col.spawn(Node {
                flex_grow: 1.0,
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                padding: UiRect::all(Val::Px(8.0)),
                overflow: Overflow::scroll_y(),
                ..default()
            })
            .with_children(|list| {
                for (char_idx, owned) in save_data.characters.iter().enumerate() {
                    if save_data.active_units.contains(&char_idx) {
                        continue;
                    }
                    let stats = owned.compute_stats();
                    let def = owned.def();

                    list.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_unit_icon(
                            row,
                            &assets,
                            owned.character_id,
                            BenchIconButton(char_idx),
                            false,
                        );

                        row.spawn(Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|info| {
                            info.spawn((
                                Text::new(loc.tr(&def.name)),
                                theme::text_font(assets.font_exo2.clone(), 24.0),
                                TextColor(theme::TEXT_WHITE),
                            ));
                            spawn_unit_stats_container(
                                info,
                                &assets,
                                &stats,
                                compare_stats.as_ref(),
                            );
                        });

                        spawn_themed_button(
                            row,
                            &assets,
                            loc.tr("CHOOSE"),
                            120.0,
                            false,
                            ChangeUnitButton::Choose(char_idx),
                        );
                    });
                }
            });

            spawn_themed_button(
                col,
                &assets,
                loc.tr("RETURN"),
                240.0,
                false,
                ChangeUnitButton::Return,
            );
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_change_unit_buttons(
    time: Res<Time>,
    assets: Res<GameAssets>,
    mut save_data: ResMut<SaveData>,
    mut nav: ResMut<NavigationContext>,
    mut click_state: ResMut<BenchClickState>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    btn_q: Query<&ChangeUnitButton>,
    icon_q: Query<&BenchIconButton>,
) {
    if transition.is_busy() {
        return;
    }

    let now = time.elapsed_secs_f64();
    for ev in clicks.read() {
        if let Ok(btn) = btn_q.get(ev.0) {
            match btn {
                ChangeUnitButton::Choose(new_char_idx) => {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    save_data.swap_characters(nav.changing_character_index, *new_char_idx);
                    save_data.save_to_disk();
                    transition.goto(AppState::Squad);
                    return;
                }
                ChangeUnitButton::Remove => {
                    if let Some(old_idx) = nav.changing_character_index {
                        sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                        save_data.remove_character(old_idx);
                        save_data.save_to_disk();
                        transition.goto(AppState::Squad);
                        return;
                    }
                }
                ChangeUnitButton::Return => {
                    sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                    transition.goto(AppState::Squad);
                    return;
                }
            }
        } else if let Ok(icon) = icon_q.get(ev.0) {
            if let Some((prev_idx, prev_t)) = click_state.last_click
                && prev_idx == icon.0
                && (now - prev_t) <= 0.35
            {
                click_state.last_click = None;
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                nav.viewing_character_index = Some(icon.0);
                nav.return_stack.push(AppState::ChangeUnit);
                transition.goto(AppState::ViewUnit);
                return;
            }
            click_state.last_click = Some((icon.0, now));
        }
    }
}

fn spawn_view_unit_menu(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
    nav: Res<NavigationContext>,
) {
    let owned = nav
        .viewing_character_index
        .and_then(|i| save_data.characters.get(i))
        .or_else(|| save_data.characters.first());
    let Some(owned) = owned else {
        return;
    };
    let def = owned.def();
    let stats = owned.compute_stats();
    let unlocked = def.unlocked_skills(owned.level);

    spawn_screen_root(&mut commands, AppState::ViewUnit, 40.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(16.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                Text::new(loc.tr(&def.name).to_uppercase()),
                theme::text_font(assets.font_exo2.clone(), 28.0),
                TextColor(theme::TEXT_WHITE),
            ));

            col.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    ImageNode::new(assets.full_portrait(owned.character_id)),
                    Node {
                        width: Val::Px(270.0),
                        height: Val::Px(270.0),
                        ..default()
                    },
                ));

                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|right| {
                    spawn_unit_icon(
                        right,
                        &assets,
                        owned.character_id,
                        Name::new("ViewIcon"),
                        false,
                    );
                    spawn_unit_stats_container(right, &assets, &stats, None);
                });
            });

            col.spawn((
                Node {
                    flex_grow: 1.0,
                    width: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(16.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                BackgroundColor(theme::PANEL_BG),
                BorderColor::all(theme::DISABLED_BORDER),
            ))
            .with_children(|panel| {
                for &skill_id in &def.skills {
                    let sk = get_skill_def(skill_id);
                    let is_locked = !unlocked.contains(&skill_id);
                    let desc = sk.format_label(&loc, true, true);
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::FlexStart,
                            column_gap: Val::Px(10.0),
                            ..default()
                        })
                        .with_children(|srow| {
                            srow.spawn((
                                ImageNode::new(assets.weapon_icon(sk.primary_weapon_type)),
                                Node {
                                    width: Val::Px(32.0),
                                    height: Val::Px(32.0),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                            ));
                            srow.spawn((
                                Text::new(desc),
                                theme::text_font(assets.font_exo2.clone(), 22.0),
                                TextColor(if is_locked {
                                    theme::LOCKED_TEXT
                                } else {
                                    theme::TEXT_WHITE
                                }),
                            ));
                        });
                }
            });

            spawn_themed_button(
                col,
                &assets,
                loc.tr("RETURN"),
                240.0,
                false,
                ViewUnitReturnButton,
            );
        });
    });
}

fn handle_view_unit_buttons(
    assets: Res<GameAssets>,
    mut nav: ResMut<NavigationContext>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    q: Query<&ViewUnitReturnButton>,
) {
    if transition.is_busy() {
        return;
    }
    for ev in clicks.read() {
        if q.get(ev.0).is_ok() {
            sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            let back = nav.return_stack.pop().unwrap_or(AppState::Squad);
            transition.goto(back);
        }
    }
}
