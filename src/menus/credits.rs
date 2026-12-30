//! The credits menu.

use bevy::prelude::*;

use crate::{
    AppSystems, assets::GameAssets, audio::PlaySfxEvent, localization::Localization, menus::Menu,
    theme::prelude::*,
};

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

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Menu::Credits), spawn_credits_menu);
    app.add_systems(
        Update,
        handle_credits_buttons
            .in_set(AppSystems::Update)
            .run_if(in_state(Menu::Credits)),
    );
}

#[derive(Component)]
struct CreditsReturnButton;

fn spawn_credits_menu(mut commands: Commands, assets: Res<GameAssets>, loc: Res<Localization>) {
    widget::menu_root(&mut commands, Menu::Credits, 50.0, ui_palette::SCREEN_BG).with_children(
        |root| {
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
        },
    );
}

fn handle_credits_buttons(
    assets: Res<GameAssets>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next_menu: ResMut<NextState<Menu>>,
    mut sfx_writer: MessageWriter<PlaySfxEvent>,
    mut clicks: MessageReader<UiButtonActivated>,
    q: Query<&CreditsReturnButton>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
        next_menu.set(Menu::Main);
        return;
    }
    for ev in clicks.read() {
        if q.get(ev.0).is_ok() {
            sfx_writer.write(PlaySfxEvent::new(assets.sfx_button.clone()));
            next_menu.set(Menu::Main);
            return;
        }
    }
}
