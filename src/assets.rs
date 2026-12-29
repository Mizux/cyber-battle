use std::collections::HashMap;

use bevy::prelude::*;

use crate::data::characters::{get_character_def, CharacterId};
use crate::data::status_effects::{get_status_effect_def, StatusEffectId};
use crate::data::weapons::WeaponType;

#[derive(Resource)]
#[allow(dead_code)]
pub struct GameAssets {
    // Fonts
    pub font_exo2: Handle<Font>,
    pub font_garamond: Handle<Font>,
    pub font_cinzel: Handle<Font>,

    // Portraits & full portraits
    pub portraits: HashMap<CharacterId, Handle<Image>>,
    pub full_portraits: HashMap<CharacterId, Handle<Image>>,

    // UI sprites
    pub title_logo: Handle<Image>,
    pub city_bg: Handle<Image>,
    pub grid_sprite: Handle<Image>,
    pub guide_sprite: Handle<Image>,
    pub cell_highlight: Handle<Image>,
    pub sword_icon: Handle<Image>,
    pub gun_icon: Handle<Image>,
    pub spear_icon: Handle<Image>,
    pub staff_icon: Handle<Image>,
    pub click_icon: Handle<Image>,
    pub drag_icon: Handle<Image>,
    pub clock_icon: Handle<Image>,
    pub coin_icon: Handle<Image>,
    pub exp_icon: Handle<Image>,
    pub chest_icon: Handle<Image>,
    pub letter_z_icon: Handle<Image>,
    pub arrow_right: Handle<Image>,
    pub status_effect_icons: HashMap<StatusEffectId, Handle<Image>>,

    // Panels & borders
    pub red_panel: Handle<Image>,
    pub red_panel_border: Handle<Image>,
    pub bright_red_panel_transparent: Handle<Image>,
    pub unit_square_bg_player: Handle<Image>,
    pub unit_square_bg_enemy: Handle<Image>,
    pub unit_square_bg_2x2: Handle<Image>,
    pub unit_player_border: Handle<Image>,
    pub enemy_border: Handle<Image>,
    pub enemy_border_2x2: Handle<Image>,
    pub unit_glow: Handle<Image>,
    pub unit_circle_gradient: Handle<Image>,

    // Bars
    pub hp_bar_bg: Handle<Image>,
    pub hp_bar_player: Handle<Image>,
    pub hp_bar_enemy: Handle<Image>,
    pub big_bar_bg: Handle<Image>,
    pub big_bar_yellow: Handle<Image>,

    // Pincer highlights (index 0 => 3 units .. index 5 => 8 units)
    pub pincer_highlights: [Handle<Image>; 6],
    pub pincer_highlight_corner: Handle<Image>,

    // VFX textures & atlas layouts
    pub vfx_hit_cross: Handle<Image>,
    pub vfx_hit_cross_layout: Handle<TextureAtlasLayout>,
    pub vfx_hit_simple: Handle<Image>,
    pub vfx_hit_simple_layout: Handle<TextureAtlasLayout>,
    pub vfx_chomp: Handle<Image>,
    pub vfx_chomp_layout: Handle<TextureAtlasLayout>,
    pub vfx_gun: Handle<Image>,
    pub vfx_gun_layout: Handle<TextureAtlasLayout>,
    pub vfx_sweep: Handle<Image>,
    pub vfx_sweep_layout: Handle<TextureAtlasLayout>,
    pub vfx_spotlight: Handle<Image>,
    pub vfx_star_02: Handle<Image>,
    pub vfx_circle_01: Handle<Image>,
    pub vfx_spark_all: Handle<Image>,
    pub vfx_spark_layout: Handle<TextureAtlasLayout>,

    // Audio
    pub music_battle: Handle<AudioSource>,
    pub sfx_button: Handle<AudioSource>,
    pub sfx_ceramic_place: Handle<AudioSource>,
    pub sfx_ceramic_drag_1: Handle<AudioSource>,
    pub sfx_ceramic_drag_2: Handle<AudioSource>,
    pub sfx_ceramic_drag_3: Handle<AudioSource>,
    pub sfx_casino_place10: Handle<AudioSource>,
    pub sfx_casino_shove1: Handle<AudioSource>,
    pub sfx_casino_shove2: Handle<AudioSource>,
    pub sfx_youkai_death: Handle<AudioSource>,
    pub sfx_pot_break_2: Handle<AudioSource>,
    pub sfx_sword_hit: Handle<AudioSource>,
    pub sfx_gun_hit: Handle<AudioSource>,
    pub sfx_spear_hit: Handle<AudioSource>,
    pub sfx_staff_hit: Handle<AudioSource>,
    pub sfx_chomp: Handle<AudioSource>,
    pub sfx_wind_whoosh: Handle<AudioSource>,
    pub sfx_magic_heal: Handle<AudioSource>,
    pub sfx_spell_1: Handle<AudioSource>,
    pub sfx_bells: Handle<AudioSource>,
    pub sfx_trap: Handle<AudioSource>,
}

impl GameAssets {
    pub fn weapon_icon(&self, weapon: WeaponType) -> Handle<Image> {
        match weapon {
            WeaponType::Sword => self.sword_icon.clone(),
            WeaponType::Gun => self.gun_icon.clone(),
            WeaponType::Spear => self.spear_icon.clone(),
            WeaponType::Staff => self.staff_icon.clone(),
        }
    }

    pub fn portrait(&self, character_id: CharacterId) -> Handle<Image> {
        self.portraits[&character_id].clone()
    }

    pub fn full_portrait(&self, character_id: CharacterId) -> Handle<Image> {
        self.full_portraits[&character_id].clone()
    }

    pub fn status_effect_icon(&self, id: StatusEffectId) -> Option<Handle<Image>> {
        self.status_effect_icons.get(&id).cloned()
    }

    #[cfg(test)]
    pub fn all_untyped_handles(&self) -> Vec<bevy::asset::UntypedHandle> {
        let mut out: Vec<bevy::asset::UntypedHandle> = vec![
            self.font_exo2.clone().untyped(),
            self.font_garamond.clone().untyped(),
            self.font_cinzel.clone().untyped(),
            self.title_logo.clone().untyped(),
            self.city_bg.clone().untyped(),
            self.grid_sprite.clone().untyped(),
            self.guide_sprite.clone().untyped(),
            self.cell_highlight.clone().untyped(),
            self.sword_icon.clone().untyped(),
            self.gun_icon.clone().untyped(),
            self.spear_icon.clone().untyped(),
            self.staff_icon.clone().untyped(),
            self.click_icon.clone().untyped(),
            self.drag_icon.clone().untyped(),
            self.clock_icon.clone().untyped(),
            self.coin_icon.clone().untyped(),
            self.exp_icon.clone().untyped(),
            self.chest_icon.clone().untyped(),
            self.letter_z_icon.clone().untyped(),
            self.arrow_right.clone().untyped(),
            self.red_panel.clone().untyped(),
            self.red_panel_border.clone().untyped(),
            self.bright_red_panel_transparent.clone().untyped(),
            self.unit_square_bg_player.clone().untyped(),
            self.unit_square_bg_enemy.clone().untyped(),
            self.unit_square_bg_2x2.clone().untyped(),
            self.unit_player_border.clone().untyped(),
            self.enemy_border.clone().untyped(),
            self.enemy_border_2x2.clone().untyped(),
            self.unit_glow.clone().untyped(),
            self.unit_circle_gradient.clone().untyped(),
            self.hp_bar_bg.clone().untyped(),
            self.hp_bar_player.clone().untyped(),
            self.hp_bar_enemy.clone().untyped(),
            self.big_bar_bg.clone().untyped(),
            self.big_bar_yellow.clone().untyped(),
            self.pincer_highlight_corner.clone().untyped(),
            self.vfx_hit_cross.clone().untyped(),
            self.vfx_hit_simple.clone().untyped(),
            self.vfx_chomp.clone().untyped(),
            self.vfx_gun.clone().untyped(),
            self.vfx_sweep.clone().untyped(),
            self.vfx_spotlight.clone().untyped(),
            self.vfx_star_02.clone().untyped(),
            self.vfx_circle_01.clone().untyped(),
            self.vfx_spark_all.clone().untyped(),
            self.music_battle.clone().untyped(),
            self.sfx_button.clone().untyped(),
            self.sfx_ceramic_place.clone().untyped(),
            self.sfx_ceramic_drag_1.clone().untyped(),
            self.sfx_ceramic_drag_2.clone().untyped(),
            self.sfx_ceramic_drag_3.clone().untyped(),
            self.sfx_casino_place10.clone().untyped(),
            self.sfx_casino_shove1.clone().untyped(),
            self.sfx_casino_shove2.clone().untyped(),
            self.sfx_youkai_death.clone().untyped(),
            self.sfx_pot_break_2.clone().untyped(),
            self.sfx_sword_hit.clone().untyped(),
            self.sfx_gun_hit.clone().untyped(),
            self.sfx_spear_hit.clone().untyped(),
            self.sfx_staff_hit.clone().untyped(),
            self.sfx_chomp.clone().untyped(),
            self.sfx_wind_whoosh.clone().untyped(),
            self.sfx_magic_heal.clone().untyped(),
            self.sfx_spell_1.clone().untyped(),
            self.sfx_bells.clone().untyped(),
            self.sfx_trap.clone().untyped(),
        ];
        for h in &self.pincer_highlights {
            out.push(h.clone().untyped());
        }
        for h in self.portraits.values() {
            out.push(h.clone().untyped());
        }
        for h in self.full_portraits.values() {
            out.push(h.clone().untyped());
        }
        for h in self.status_effect_icons.values() {
            out.push(h.clone().untyped());
        }
        out
    }
}

pub struct GameAssetsPlugin;

impl Plugin for GameAssetsPlugin {
    fn build(&self, _app: &mut App) {}

    fn finish(&self, app: &mut App) {
        // Initialize eagerly in `finish()` so all asset loaders (Image, Font, Audio) are already
        // registered AND `GameAssets` exists before the initial `StateTransition` (`OnEnter(Title)`
        // runs before `PreStartup` in Bevy 0.20).
        app.init_resource::<GameAssets>();
    }
}

impl FromWorld for GameAssets {
    fn from_world(world: &mut World) -> Self {
        let asset_server = world.resource::<AssetServer>().clone();
        let mut layouts = world.resource_mut::<Assets<TextureAtlasLayout>>();
        build_game_assets(&asset_server, &mut layouts)
    }
}

fn build_game_assets(
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
) -> GameAssets {
    let mut portraits = HashMap::new();
    let mut full_portraits = HashMap::new();
    for character_id in CharacterId::ALL {
        let def = get_character_def(character_id);
        portraits.insert(character_id, asset_server.load(def.portrait.as_str()));
        full_portraits.insert(character_id, asset_server.load(def.full_portrait.as_str()));
    }

    // Build exact sprite sheet TextureAtlasLayouts matching Godot `.tscn` AtlasTextures
    // hit_cross.png: 7 frames of 512x512 in 3 cols x 3 rows
    let vfx_hit_cross_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(512, 512),
        3,
        3,
        None,
        None,
    ));
    // hit_simple.png: 6 frames of 512x512 in 3 cols x 2 rows
    let vfx_hit_simple_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(512, 512),
        3,
        2,
        None,
        None,
    ));
    // chomp.png: 4 cols x 4 rows of 256x256 (frames 0..12 plus frame 13 at (256,768) => index 13)
    let vfx_chomp_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(256, 256),
        4,
        4,
        None,
        None,
    ));
    // gun.png: 6 frames of 256x256 in 3 cols x 2 rows
    let vfx_gun_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(256, 256),
        3,
        2,
        None,
        None,
    ));
    // sweep.png: 8 frames of 256x256 in 3 cols x 3 rows
    let vfx_sweep_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(256, 256),
        3,
        3,
        None,
        None,
    ));
    // spark_all_512.png: 2x2 grid of 256x256
    let vfx_spark_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(256, 256),
        2,
        2,
        None,
        None,
    ));
    let mut status_effect_icons = HashMap::new();
    for id in StatusEffectId::ALL {
        if let Some(path) = get_status_effect_def(id).icon {
            status_effect_icons.insert(id, asset_server.load(path));
        }
    }

    let assets = GameAssets {
        font_exo2: asset_server.load("fonts/Exo2-Regular.ttf"),
        font_garamond: asset_server.load("fonts/EBGaramond-Regular.ttf"),
        font_cinzel: asset_server.load("fonts/CinzelDecorative-Bold.ttf"),

        portraits,
        full_portraits,

        title_logo: asset_server.load("ui/logo_title.png"),
        city_bg: asset_server.load("ui/bg_city.png"),
        grid_sprite: asset_server.load("ui/board_grid.png"),
        guide_sprite: asset_server.load("ui/board_guide.png"),
        cell_highlight: asset_server.load("ui/board_cell_highlight.png"),
        sword_icon: asset_server.load(WeaponType::Sword.texture_path()),
        gun_icon: asset_server.load(WeaponType::Gun.texture_path()),
        spear_icon: asset_server.load(WeaponType::Spear.texture_path()),
        staff_icon: asset_server.load(WeaponType::Staff.texture_path()),
        click_icon: asset_server.load("ui/icon_click.png"),
        drag_icon: asset_server.load("ui/icon_drag.png"),
        clock_icon: asset_server.load("ui/icon_clock.png"),
        coin_icon: asset_server.load("ui/icon_coin.png"),
        exp_icon: asset_server.load("ui/icon_exp.png"),
        chest_icon: asset_server.load("ui/icon_chest.png"),
        letter_z_icon: asset_server.load("ui/icon_status_sleep.png"),
        arrow_right: asset_server.load("ui/icon_arrow_right.png"),
        status_effect_icons,

        red_panel: asset_server.load("ui/panel_red.png"),
        red_panel_border: asset_server.load("ui/panel_red_border.png"),
        bright_red_panel_transparent: asset_server.load("ui/panel_bright_red_transparent.png"),
        unit_square_bg_player: asset_server.load("ui/unit_bg_player.png"),
        unit_square_bg_enemy: asset_server.load("enemies/unit_square_bg.png"),
        unit_square_bg_2x2: asset_server.load("ui/unit_bg_2x2.png"),
        unit_player_border: asset_server.load("ui/unit_border_player.png"),
        enemy_border: asset_server.load("ui/unit_border_enemy.png"),
        enemy_border_2x2: asset_server.load("ui/unit_border_enemy_2x2.png"),
        unit_glow: asset_server.load("ui/unit_glow.png"),
        unit_circle_gradient: asset_server.load("ui/unit_circle_gradient.png"),

        hp_bar_bg: asset_server.load("ui/bar_hp_bg.png"),
        hp_bar_player: asset_server.load("ui/bar_hp_player.png"),
        hp_bar_enemy: asset_server.load("ui/bar_hp_enemy.png"),
        big_bar_bg: asset_server.load("ui/bar_big_bg.png"),
        big_bar_yellow: asset_server.load("ui/bar_big_yellow.png"),

        pincer_highlights: [
            asset_server.load("pincer_highlights/pincer_highlight_3x1.png"),
            asset_server.load("pincer_highlights/pincer_highlight_4x1.png"),
            asset_server.load("pincer_highlights/pincer_highlight_5x1.png"),
            asset_server.load("pincer_highlights/pincer_highlight_6x1.png"),
            asset_server.load("pincer_highlights/pincer_highlight_7x1.png"),
            asset_server.load("pincer_highlights/pincer_highlight_8x1.png"),
        ],
        pincer_highlight_corner: asset_server.load("pincer_highlights/pincer_highlight_corner.png"),

        vfx_hit_cross: asset_server.load("vfx/hit_cross.png"),
        vfx_hit_cross_layout,
        vfx_hit_simple: asset_server.load("vfx/hit_simple.png"),
        vfx_hit_simple_layout,
        vfx_chomp: asset_server.load("vfx/chomp.png"),
        vfx_chomp_layout,
        vfx_gun: asset_server.load("vfx/gun.png"),
        vfx_gun_layout,
        vfx_sweep: asset_server.load("vfx/sweep.png"),
        vfx_sweep_layout,
        vfx_spotlight: asset_server.load("vfx/spotlight_4.png"),
        vfx_star_02: asset_server.load("vfx/star_02.png"),
        vfx_circle_01: asset_server.load("vfx/kenney/circle_01.png"),
        vfx_spark_all: asset_server.load("vfx/kenney/spark_all_512.png"),
        vfx_spark_layout,

        music_battle: asset_server.load("music/Unlocated_Hell.mp3"),
        sfx_button: asset_server.load("sfx/chess_place_2.wav"),
        sfx_ceramic_place: asset_server.load("sfx/ceramic_place_1.wav"),
        sfx_ceramic_drag_1: asset_server.load("sfx/ceramic_drag_1.wav"),
        sfx_ceramic_drag_2: asset_server.load("sfx/ceramic_drag_2.wav"),
        sfx_ceramic_drag_3: asset_server.load("sfx/ceramic_drag_3.wav"),
        sfx_casino_place10: asset_server.load("sfx/casino/place10.wav"),
        sfx_casino_shove1: asset_server.load("sfx/casino/shove1.wav"),
        sfx_casino_shove2: asset_server.load("sfx/casino/shove2.wav"),
        sfx_youkai_death: asset_server.load("sfx/youkai_death.wav"),
        sfx_pot_break_2: asset_server.load("sfx/pot_break_2.wav"),
        sfx_sword_hit: asset_server.load(WeaponType::Sword.hit_sfx_path()),
        sfx_gun_hit: asset_server.load(WeaponType::Gun.hit_sfx_path()),
        sfx_spear_hit: asset_server.load(WeaponType::Spear.hit_sfx_path()),
        sfx_staff_hit: asset_server.load(WeaponType::Staff.hit_sfx_path()),
        sfx_chomp: asset_server.load("sfx/sfx_f4_general_attack_impact_2_delay.wav"),
        sfx_wind_whoosh: asset_server.load("sfx/wind_whoosh.wav"),
        sfx_magic_heal: asset_server.load("sfx/magic_heal.wav"),
        sfx_spell_1: asset_server.load("sfx/spell_1.wav"),
        sfx_bells: asset_server.load("sfx/bells.wav"),
        sfx_trap: asset_server.load("sfx/sfx_neutral_beastsaberspinetiger_attack_impact.wav"),
    };

    assets
}
