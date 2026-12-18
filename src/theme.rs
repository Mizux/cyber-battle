use bevy::prelude::*;

// Exact Florentine24-based palette from `theme.tres` and scene files
pub const SCREEN_BG: Color = Color::srgba(0.207843, 0.0313726, 0.164706, 1.0);
pub const BATTLE_BG_TINT: Color = Color::srgba(0.207843, 0.0313726, 0.164706, 0.752941);
pub const PANEL_BG: Color = Color::srgba(0.0470588, 0.0313726, 0.164706, 1.0);
pub const DIM_OVERLAY: Color = Color::srgba(0.0470588, 0.0313726, 0.164706, 0.752941);
pub const BUTTON_HOVER_BG: Color = Color::srgba(0.364706, 0.0941176, 0.207843, 1.0);
pub const BUTTON_PRESSED_BG: Color = Color::srgba(0.65098, 0.14902, 0.329412, 1.0);
pub const BUTTON_BORDER: Color = Color::srgba(0.933333, 0.188235, 0.27451, 1.0);
pub const DISABLED_BORDER: Color = Color::srgba(0.65098, 0.14902, 0.329412, 1.0);
pub const TEXT_WHITE: Color = Color::WHITE;
pub const TEXT_DISABLED: Color = Color::srgba(1.0, 1.0, 1.0, 0.25098);
pub const TAB_INACTIVE_TEXT: Color = Color::srgba(0.69, 0.69, 0.69, 1.0);
pub const LOCKED_TEXT: Color = Color::srgba(1.0, 1.0, 1.0, 0.752941);
pub const STAT_ADVANTAGE: Color = Color::srgba(0.607843, 0.835294, 0.278431, 1.0);
pub const STAT_DISADVANTAGE: Color = Color::srgba(1.0, 0.309804, 0.309804, 1.0);
pub const VICTORY_PARTICLE: Color = Color::srgba(1.0, 0.498039, 0.309804, 1.0);
pub const HEAL_NUMBER: Color = Color::srgba(0.580392, 0.976471, 0.486275, 1.0);
pub const PLAYER_GLOW: Color = Color::srgba(0.65098, 0.14902, 0.329412, 1.0);
pub const ENEMY_GLOW: Color = Color::srgba(0.780392, 0.968627, 0.94902, 1.0);
pub const PLAYER_PINCER: Color = Color::srgba(1.0, 0.309804, 0.309804, 1.0);
pub const ENEMY_PINCER: Color = Color::srgba(0.780392, 0.968627, 0.94902, 1.0);
pub const DELAYED_SKILL_HIGHLIGHT: Color = Color::srgba(0.780392, 0.968627, 0.94902, 0.752941);
pub const CHAIN_PREVIEW: Color = Color::srgba(0.65098, 0.14902, 0.329412, 0.501961);
pub const BLACK_TRANSPARENT: Color = Color::srgba(0.0, 0.0, 0.0, 0.0);

pub const WINDOW_WIDTH: f32 = 720.0;
pub const WINDOW_HEIGHT: f32 = 960.0;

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

/// Marker for interactive themed buttons (handles hover/press/disabled visual styling & click SFX).
#[derive(Component)]
pub struct StyledButton {
    pub disabled: bool,
}

impl Default for StyledButton {
    fn default() -> Self {
        Self { disabled: false }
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
