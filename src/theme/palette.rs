//! Exact Florentine24-based color palette and reference viewport constants.

use bevy::prelude::*;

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

pub const WINDOW_WIDTH: f32 = 720.0;
pub const WINDOW_HEIGHT: f32 = 960.0;
