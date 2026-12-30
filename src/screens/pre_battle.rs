//! Pre-battle chapter selection screen.

use bevy::prelude::*;

use crate::{
    AppSystems,
    assets::GameAssets,
    audio::PlaySfxEvent,
    data::chapters::{ChapterId, get_chapter_def},
    localization::Localization,
    save_data::SaveData,
    screens::{NavigationContext, Screen, transition::SceneTransition},
    theme::prelude::*,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::PreBattle), spawn_pre_battle_menu);
    app.add_systems(
        Update,
        handle_pre_battle_buttons
            .in_set(AppSystems::Update)
            .run_if(in_state(Screen::PreBattle)),
    );
}

#[derive(Component)]
enum PreBattleButton {
    Chapter(ChapterId),
    Squad,
    MainMenu,
}

fn spawn_pre_battle_menu(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
) {
    widget::screen_root(&mut commands, Screen::PreBattle, 44.0).with_children(|root| {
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
                widget::text_font(assets.font_exo2.clone(), 28.0),
                TextColor(ui_palette::TEXT_WHITE),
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
                        widget::themed_button(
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
                            widget::text_font(assets.font_exo2.clone(), 22.0),
                            TextColor(ui_palette::TEXT_WHITE),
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
                widget::themed_button(
                    bottom,
                    &assets,
                    loc.tr("SQUAD"),
                    240.0,
                    false,
                    PreBattleButton::Squad,
                );
                widget::themed_button(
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
                widget::text_font(assets.font_exo2.clone(), 22.0),
                TextColor(ui_palette::TEXT_WHITE),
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
                transition.goto(Screen::ScriptCutscene);
            }
            PreBattleButton::Squad => {
                nav.changed_slot_index = None;
                nav.changed_character_before = None;
                transition.goto(Screen::Squad);
            }
            PreBattleButton::MainMenu => {
                transition.goto(Screen::Title);
            }
        }
    }
}
