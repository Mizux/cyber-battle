//! The in-battle pause menu.

use bevy::{input::common_conditions::input_just_pressed, prelude::*};

use crate::{
    AppSystems,
    assets::GameAssets,
    audio::{MusicCommand, PlaySfxEvent},
    battle::state::{BattlePhase, BattleState},
    localization::Localization,
    menus::Menu,
    screens::{Screen, transition::SceneTransition},
    theme::prelude::*,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Menu::Pause), spawn_pause_menu);
    app.add_systems(
        Update,
        (
            go_back
                .in_set(AppSystems::RecordInput)
                .run_if(in_state(Menu::Pause).and_then(input_just_pressed(KeyCode::Escape))),
            handle_pause_buttons
                .in_set(AppSystems::Update)
                .run_if(in_state(Menu::Pause)),
        ),
    );
}

#[derive(Component)]
pub(crate) enum PauseButton {
    Continue,
    Settings,
    GiveUp,
    ReturnToTitle,
}

fn spawn_pause_menu(mut commands: Commands, assets: Res<GameAssets>, loc: Res<Localization>) {
    widget::menu_root(&mut commands, Menu::Pause, 50.0, Color::NONE).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(20.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                Text::new(loc.tr("PAUSED").to_uppercase()),
                widget::text_font(assets.font_exo2.clone(), 34.0),
                TextColor(ui_palette::TEXT_WHITE),
                Node {
                    margin: UiRect::bottom(Val::Px(12.0)),
                    ..default()
                },
            ));

            widget::themed_button(
                col,
                &assets,
                loc.tr("CONTINUE"),
                280.0,
                false,
                PauseButton::Continue,
            );
            widget::themed_button(
                col,
                &assets,
                loc.tr("SETTINGS"),
                280.0,
                false,
                PauseButton::Settings,
            );
            widget::themed_button(
                col,
                &assets,
                loc.tr("GIVE_UP"),
                280.0,
                false,
                PauseButton::GiveUp,
            );
            widget::themed_button(
                col,
                &assets,
                loc.tr("RETURN_TO_MAIN_MENU"),
                280.0,
                false,
                PauseButton::ReturnToTitle,
            );
        });
    });
}

fn handle_pause_buttons(
    assets: Res<GameAssets>,
    mut next_menu: ResMut<NextState<Menu>>,
    mut transition: ResMut<SceneTransition>,
    mut battle: Option<ResMut<BattleState>>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut music_writer: MessageWriter<MusicCommand>,
    mut clicks: MessageReader<UiButtonActivated>,
    q: Query<&PauseButton>,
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
            PauseButton::Continue => {
                next_menu.set(Menu::None);
            }
            PauseButton::Settings => {
                next_menu.set(Menu::Settings);
            }
            PauseButton::GiveUp => {
                if let Some(battle) = battle.as_deref_mut()
                    && !battle.is_battle_finished
                {
                    battle.phase = BattlePhase::Defeat;
                    battle.is_battle_finished = true;
                    battle.tutorial_phase4_prompt_visible = false;
                    music_writer.write(MusicCommand::Stop);
                }
                next_menu.set(Menu::None);
            }
            PauseButton::ReturnToTitle => {
                music_writer.write(MusicCommand::Stop);
                transition.goto(Screen::Title);
            }
        }
    }
}

fn go_back(mut next_menu: ResMut<NextState<Menu>>) {
    next_menu.set(Menu::None);
}
