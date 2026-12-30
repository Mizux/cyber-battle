use bevy::prelude::*;

// TODO: use my Cyberpunk color palette.
// nanite: #ad1
// cyber: #bfdf00
// neon: #2020ff
// violet: #9910ff
// magenta: #ff00ff
// pink: #ff50ff
// special: #00ff00

pub const SCREEN_BG: Color = Color::srgba_u8(16, 16, 16, 255);
pub const BATTLE_BG_TINT: Color = Color::srgba_u8(16, 16, 16, 192);
pub const PANEL_BG: Color = Color::srgba_u8(12, 8, 42, 255);
pub const DIM_OVERLAY: Color = Color::srgba_u8(12, 8, 42, 192);
pub const BUTTON_HOVER_BG: Color = Color::srgba_u8(93, 24, 53, 255);
pub const BUTTON_PRESSED_BG: Color = Color::srgba_u8(166, 38, 84, 255);
pub const BUTTON_BORDER: Color = Color::srgba_u8(238, 48, 70, 255);
pub const DISABLED_BORDER: Color = Color::srgba_u8(166, 38, 84, 255);
pub const TEXT_WHITE: Color = Color::WHITE;
pub const TEXT_DISABLED: Color = Color::srgba_u8(255, 255, 255, 64);
pub const TAB_INACTIVE_TEXT: Color = Color::srgba_u8(176, 176, 176, 255);
pub const LOCKED_TEXT: Color = Color::srgba_u8(255, 255, 255, 192);
pub const STAT_ADVANTAGE: Color = Color::srgba_u8(155, 213, 71, 255);
pub const STAT_DISADVANTAGE: Color = Color::srgba_u8(255, 79, 79, 255);
pub const VICTORY_PARTICLE: Color = Color::srgba_u8(255, 127, 79, 255);
pub const HEAL_NUMBER: Color = Color::srgba_u8(148, 249, 124, 255);
pub const PLAYER_GLOW: Color = Color::srgba_u8(166, 38, 84, 255);
pub const ENEMY_GLOW: Color = Color::srgba_u8(199, 247, 242, 255);
pub const PLAYER_PINCER: Color = Color::srgba_u8(255, 79, 79, 255);
pub const ENEMY_PINCER: Color = Color::srgba_u8(199, 247, 242, 255);
pub const DELAYED_SKILL_HIGHLIGHT: Color = Color::srgba_u8(199, 247, 242, 192);
pub const CHAIN_PREVIEW: Color = Color::srgba_u8(160, 160, 16, 128);
pub const BLACK_TRANSPARENT: Color = Color::srgba_u8(0, 0, 0, 0);

// TODO: use a 16/10 ratio instead to better fit smartphone layout.
pub const WINDOW_WIDTH: f32 = 720.0;
pub const WINDOW_HEIGHT: f32 = 960.0;

/// 2D world camera reference dimensions for `TILE_SIZE = 128.0` (`1.28x` of `720 x 960`, exact 3:4 ratio).
pub const WORLD_SCALE: f32 = 1.28;
pub const WORLD_WIDTH: f32 = WINDOW_WIDTH * WORLD_SCALE;
pub const WORLD_HEIGHT: f32 = WINDOW_HEIGHT * WORLD_SCALE;
