//! Reusable UI widgets, color palette, and interaction styling.

// Unused utilities may trigger dead_code lints undesirably.
#![allow(dead_code)]

pub mod interaction;
pub mod palette;
pub mod widget;

#[allow(unused_imports)]
pub mod prelude {
    pub use super::{
        interaction::{StyledButton, UiButtonActivated},
        palette as ui_palette, widget,
    };
}

use bevy::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(interaction::plugin);
}
