use bevy::prelude::*;

use crate::assets::GameAssets;
use crate::audio::PlaySfxEvent;
use crate::data::characters::CharacterId;
use crate::data::cutscenes::{DialogueEntry, get_chapter_cutscenes};
use crate::data::support::{SupportPair, get_support_dialogue};
use crate::localization::Localization;
use crate::save_data::SaveData;
use crate::state::{AppState, NavigationContext, SceneTransition};
use crate::theme;

use super::common::{UiButtonActivated, spawn_screen_root, spawn_themed_button};

#[derive(Resource, Default)]
struct ScriptCutsceneState {
    pages: Vec<Vec<String>>,
    current_page: usize,
    current_paragraph: usize,
    visible_chars: usize,
    accum: f32,
    next_state: AppState,
    auto_skipped: bool,
    dirty: bool,
}

#[derive(Resource, Default)]
struct DialogueCutsceneState {
    lines: Vec<DialogueEntry>,
    current_line: usize,
    visible_chars: usize,
    accum: f32,
    next_state: AppState,
    auto_skipped: bool,
    dirty: bool,
}

#[derive(Component)]
struct CutsceneSkipButton;

#[derive(Component)]
struct ScriptTextContainer;

#[derive(Component)]
struct DialogueMessagesContainer;

#[derive(Component)]
enum SupportButton {
    Pair(SupportPair),
    Return,
}

fn in_script_cutscene(state: Res<State<AppState>>) -> bool {
    matches!(
        state.get(),
        AppState::ScriptCutscene | AppState::PostBattleScriptCutscene
    )
}

fn in_dialogue_cutscene(state: Res<State<AppState>>) -> bool {
    matches!(
        state.get(),
        AppState::DialogueCutscene
            | AppState::PostBattleDialogueCutscene
            | AppState::SupportDialogueCutscene
    )
}

pub struct CutscenePlugin;

impl Plugin for CutscenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ScriptCutsceneState>()
            .init_resource::<DialogueCutsceneState>()
            .add_systems(OnEnter(AppState::ScriptCutscene), enter_pre_battle_script)
            .add_systems(
                OnEnter(AppState::PostBattleScriptCutscene),
                enter_post_battle_script,
            )
            .add_systems(Update, update_script_cutscene.run_if(in_script_cutscene))
            .add_systems(
                OnEnter(AppState::DialogueCutscene),
                enter_pre_battle_dialogue,
            )
            .add_systems(
                OnEnter(AppState::PostBattleDialogueCutscene),
                enter_post_battle_dialogue,
            )
            .add_systems(
                OnEnter(AppState::SupportDialogueCutscene),
                enter_support_dialogue,
            )
            .add_systems(
                Update,
                update_dialogue_cutscene.run_if(in_dialogue_cutscene),
            )
            .add_systems(OnEnter(AppState::SupportSelection), enter_support_selection)
            .add_systems(
                Update,
                handle_support_selection.run_if(in_state(AppState::SupportSelection)),
            );
    }
}

fn enter_pre_battle_script(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    nav: Res<NavigationContext>,
    mut state: ResMut<ScriptCutsceneState>,
    mut next_app_state: ResMut<NextState<AppState>>,
) {
    let raw_pages = get_chapter_cutscenes(nav.selected_chapter)
        .map(|c| c.pre_battle_script.as_slice())
        .unwrap_or(&[]);
    start_script_cutscene(
        &mut commands,
        &assets,
        &loc,
        &mut state,
        &mut next_app_state,
        AppState::ScriptCutscene,
        AppState::DialogueCutscene,
        raw_pages,
    );
}

fn enter_post_battle_script(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    nav: Res<NavigationContext>,
    mut state: ResMut<ScriptCutsceneState>,
    mut next_app_state: ResMut<NextState<AppState>>,
) {
    let raw_pages = get_chapter_cutscenes(nav.selected_chapter)
        .map(|c| c.post_battle_script.as_slice())
        .unwrap_or(&[]);
    start_script_cutscene(
        &mut commands,
        &assets,
        &loc,
        &mut state,
        &mut next_app_state,
        AppState::PostBattleScriptCutscene,
        AppState::PostBattleDialogueCutscene,
        raw_pages,
    );
}

#[allow(clippy::too_many_arguments)]
fn start_script_cutscene(
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    state: &mut ScriptCutsceneState,
    next_app_state: &mut NextState<AppState>,
    current_state: AppState,
    next_state: AppState,
    raw_pages: &[String],
) {
    *state = ScriptCutsceneState {
        next_state,
        dirty: true,
        ..default()
    };

    state.pages = raw_pages
        .iter()
        .map(|line| loc.tr(line).split('\n').map(|s| s.to_string()).collect())
        .collect();

    if state.pages.is_empty() {
        state.auto_skipped = true;
        next_app_state.set(next_state);
        return;
    }

    spawn_screen_root(commands, current_state, 50.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                ScriptTextContainer,
                Node {
                    flex_grow: 1.0,
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    ..default()
                },
            ));

            col.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::FlexEnd,
                ..default()
            })
            .with_children(|r| {
                spawn_themed_button(r, assets, loc.tr("SKIP"), 160.0, false, CutsceneSkipButton);
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn update_script_cutscene(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<ScriptCutsceneState>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    skip_q: Query<&CutsceneSkipButton>,
    container_q: Query<(Entity, Option<&Children>), With<ScriptTextContainer>>,
) {
    if state.auto_skipped || transition.is_busy() || state.pages.is_empty() {
        return;
    }

    for ev in clicks.read() {
        if skip_q.get(ev.0).is_ok() {
            sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            transition.goto(state.next_state);
            return;
        }
    }
    if keys.just_released(KeyCode::Escape) {
        transition.goto(state.next_state);
        return;
    }

    let page_len = state.pages[state.current_page].len();
    let total_chars = state.pages[state.current_page]
        .get(state.current_paragraph)
        .map(|s| s.chars().count())
        .unwrap_or(0);

    state.accum += time.delta_secs();
    if state.visible_chars < total_chars && state.accum >= 0.02 {
        state.accum = 0.0;
        state.visible_chars += 1;
        state.dirty = true;
    }

    let advance_pressed = keys.just_released(KeyCode::Space)
        || mouse.just_released(MouseButton::Left)
        || touches.any_just_released();
    if advance_pressed {
        state.dirty = true;
        if state.visible_chars < total_chars {
            state.visible_chars = total_chars;
        } else {
            state.current_paragraph += 1;
            state.visible_chars = 0;
            if state.current_paragraph >= page_len {
                state.current_page += 1;
                state.current_paragraph = 0;
                if state.current_page >= state.pages.len() {
                    transition.goto(state.next_state);
                    return;
                }
            }
        }
    }

    if state.dirty
        && let Ok((container, children)) = container_q.single()
    {
        state.dirty = false;
        if let Some(ch) = children {
            for c in ch.iter() {
                commands.entity(c).despawn();
            }
        }
        let page = &state.pages[state.current_page];
        commands.entity(container).with_children(|parent| {
            for (idx, p) in page.iter().enumerate() {
                if idx > state.current_paragraph {
                    break;
                }
                let shown: String = if idx < state.current_paragraph {
                    p.clone()
                } else {
                    p.chars().take(state.visible_chars).collect()
                };
                parent.spawn((
                    Text::new(shown),
                    theme::text_font(assets.font_garamond.clone(), 24.0),
                    TextColor(theme::TEXT_WHITE),
                ));
            }
        });
    }
}

fn enter_pre_battle_dialogue(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    nav: Res<NavigationContext>,
    mut state: ResMut<DialogueCutsceneState>,
    mut next_app_state: ResMut<NextState<AppState>>,
) {
    let lines = get_chapter_cutscenes(nav.selected_chapter)
        .map(|c| c.pre_battle_dialogue.as_slice())
        .unwrap_or(&[]);
    start_dialogue_cutscene(
        &mut commands,
        &assets,
        &loc,
        &mut state,
        &mut next_app_state,
        AppState::DialogueCutscene,
        AppState::Battle,
        lines,
    );
}

fn enter_post_battle_dialogue(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    nav: Res<NavigationContext>,
    mut state: ResMut<DialogueCutsceneState>,
    mut next_app_state: ResMut<NextState<AppState>>,
) {
    let lines = get_chapter_cutscenes(nav.selected_chapter)
        .map(|c| c.post_battle_dialogue.as_slice())
        .unwrap_or(&[]);
    start_dialogue_cutscene(
        &mut commands,
        &assets,
        &loc,
        &mut state,
        &mut next_app_state,
        AppState::PostBattleDialogueCutscene,
        AppState::SupportSelection,
        lines,
    );
}

fn enter_support_dialogue(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    nav: Res<NavigationContext>,
    mut state: ResMut<DialogueCutsceneState>,
    mut next_app_state: ResMut<NextState<AppState>>,
) {
    let lines = nav
        .selected_support
        .and_then(|(pair, level)| get_support_dialogue(pair, level))
        .unwrap_or(&[]);
    start_dialogue_cutscene(
        &mut commands,
        &assets,
        &loc,
        &mut state,
        &mut next_app_state,
        AppState::SupportDialogueCutscene,
        AppState::PreBattle,
        lines,
    );
}

#[allow(clippy::too_many_arguments)]
fn start_dialogue_cutscene(
    commands: &mut Commands,
    assets: &GameAssets,
    loc: &Localization,
    state: &mut DialogueCutsceneState,
    next_app_state: &mut NextState<AppState>,
    current_state: AppState,
    next_state: AppState,
    entries: &[DialogueEntry],
) {
    *state = DialogueCutsceneState {
        next_state,
        dirty: true,
        ..default()
    };

    state.lines = entries.to_vec();

    if state.lines.is_empty() {
        state.auto_skipped = true;
        next_app_state.set(next_state);
        return;
    }

    spawn_screen_root(commands, current_state, 40.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            row_gap: Val::Px(14.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                DialogueMessagesContainer,
                Node {
                    flex_grow: 1.0,
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(14.0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
            ));

            col.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::FlexEnd,
                ..default()
            })
            .with_children(|r| {
                spawn_themed_button(r, assets, loc.tr("SKIP"), 160.0, false, CutsceneSkipButton);
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn update_dialogue_cutscene(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<DialogueCutsceneState>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    skip_q: Query<&CutsceneSkipButton>,
    container_q: Query<(Entity, Option<&Children>), With<DialogueMessagesContainer>>,
) {
    if state.auto_skipped || transition.is_busy() || state.lines.is_empty() {
        return;
    }

    for ev in clicks.read() {
        if skip_q.get(ev.0).is_ok() {
            sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            transition.goto(state.next_state);
            return;
        }
    }
    if keys.just_released(KeyCode::Escape) {
        transition.goto(state.next_state);
        return;
    }

    let current_line_text = loc.tr(&state.lines[state.current_line].line).to_string();
    let total_chars = current_line_text.chars().count();

    state.accum += time.delta_secs();
    if state.visible_chars < total_chars && state.accum >= 0.02 {
        state.accum = 0.0;
        state.visible_chars += 1;
        state.dirty = true;
    }

    let advance_pressed = keys.just_released(KeyCode::Space)
        || mouse.just_released(MouseButton::Left)
        || touches.any_just_released();
    if advance_pressed {
        state.dirty = true;
        if state.visible_chars < total_chars {
            state.visible_chars = total_chars;
        } else {
            state.current_line += 1;
            state.visible_chars = 0;
            if state.current_line >= state.lines.len() {
                transition.goto(state.next_state);
                return;
            }
            sfx_writer.write(PlaySfxEvent::new(assets.sfx_casino_place10.clone()));
        }
    }

    if state.dirty
        && let Ok((container, children)) = container_q.single()
    {
        state.dirty = false;
        if let Some(ch) = children {
            for c in ch.iter() {
                commands.entity(c).despawn();
            }
        }
        commands.entity(container).with_children(|parent| {
            for (idx, entry) in state.lines.iter().enumerate() {
                if idx > state.current_line {
                    break;
                }
                let is_past = idx < state.current_line;
                let text_color = if is_past {
                    theme::LOCKED_TEXT
                } else {
                    theme::TEXT_WHITE
                };
                let full_text = loc.tr(&entry.line);
                let shown: String = if is_past {
                    full_text.to_string()
                } else {
                    full_text.chars().take(state.visible_chars).collect()
                };
                let speaker_portrait = match entry.speaker.as_str() {
                    "YACHIE" => Some(assets.portrait(CharacterId::Yachie)),
                    "SAKI" => Some(assets.portrait(CharacterId::Saki)),
                    "YUUMA" => Some(assets.portrait(CharacterId::Yuuma)),
                    "EAGLE_SPIRIT" => Some(assets.portrait(CharacterId::EagleSpirit)),
                    "OTTER_SPIRIT" => Some(assets.portrait(CharacterId::OtterSpirit)),
                    "WOLF_SPIRIT" => Some(assets.portrait(CharacterId::WolfSpirit)),
                    _ => None,
                };

                parent
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::FlexStart,
                        column_gap: Val::Px(12.0),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn(Node {
                            width: Val::Px(96.0),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|spk| {
                            if let Some(p) = speaker_portrait {
                                spk.spawn((
                                    ImageNode::new(p),
                                    Node {
                                        width: Val::Px(80.0),
                                        height: Val::Px(80.0),
                                        ..default()
                                    },
                                ));
                            }
                            spk.spawn((
                                Text::new(loc.tr(&entry.speaker)),
                                theme::text_font(assets.font_exo2.clone(), 18.0),
                                TextColor(text_color),
                            ));
                        });

                        row.spawn((
                            theme::nine_slice_image(
                                assets.red_panel.clone(),
                                25.0,
                                25.0,
                                25.0,
                                22.0,
                            ),
                            Node {
                                flex_grow: 1.0,
                                min_width: Val::Px(0.0),
                                padding: UiRect::all(Val::Px(16.0)),
                                ..default()
                            },
                        ))
                        .with_children(|bubble| {
                            bubble.spawn((
                                Text::new(shown),
                                theme::text_font(assets.font_exo2.clone(), 22.0),
                                TextColor(text_color),
                            ));
                        });
                    });
            }
        });
    }
}

fn enter_support_selection(
    mut commands: Commands,
    assets: Res<GameAssets>,
    loc: Res<Localization>,
    save_data: Res<SaveData>,
    nav: Res<NavigationContext>,
    mut next_app_state: ResMut<NextState<AppState>>,
) {
    if save_data.is_chapter_cleared(nav.selected_chapter) {
        next_app_state.set(AppState::PreBattle);
        return;
    }

    let max_support = save_data.max_support_level();
    let mut any_enabled = false;

    spawn_screen_root(&mut commands, AppState::SupportSelection, 50.0).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(48.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                Text::new(loc.tr("POST_BATTLE")),
                theme::text_font(assets.font_exo2.clone(), 24.0),
                TextColor(theme::TEXT_WHITE),
                TextLayout::justify(Justify::Center),
            ));

            col.spawn((
                Text::new(loc.tr("CHOOSE_A_PAIR")),
                theme::text_font(assets.font_exo2.clone(), 24.0),
                TextColor(theme::TEXT_WHITE),
                TextLayout::justify(Justify::Center),
            ));

            col.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|btns| {
                for pair in SupportPair::ALL {
                    let next_lvl = save_data.support_level(pair) + 1;
                    let disabled = next_lvl > max_support;
                    if !disabled {
                        any_enabled = true;
                    }
                    let label = format!("{} Lv. {}", loc.tr(pair.key()), next_lvl);
                    spawn_themed_button(
                        btns,
                        &assets,
                        &label,
                        320.0,
                        disabled,
                        SupportButton::Pair(pair),
                    );
                }

                if !any_enabled {
                    spawn_themed_button(
                        btns,
                        &assets,
                        loc.tr("RETURN"),
                        320.0,
                        false,
                        SupportButton::Return,
                    );
                }
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_support_selection(
    assets: Res<GameAssets>,
    mut save_data: ResMut<SaveData>,
    mut nav: ResMut<NavigationContext>,
    mut transition: ResMut<SceneTransition>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    q: Query<&SupportButton>,
) {
    if transition.is_busy() {
        return;
    }
    let max_support = save_data.max_support_level();

    for ev in clicks.read() {
        let Ok(btn) = q.get(ev.0) else {
            continue;
        };
        match btn {
            SupportButton::Pair(pair) => {
                let next_lvl = save_data.support_level(*pair) + 1;
                if next_lvl > max_support {
                    continue;
                }
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                save_data.mark_chapter_cleared(nav.selected_chapter);
                save_data.add_support_level(*pair);
                save_data.save_to_disk();
                nav.selected_support = Some((*pair, next_lvl));
                transition.goto(AppState::SupportDialogueCutscene);
                return;
            }
            SupportButton::Return => {
                sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
                save_data.mark_chapter_cleared(nav.selected_chapter);
                save_data.save_to_disk();
                transition.goto(AppState::PreBattle);
                return;
            }
        }
    }
}
