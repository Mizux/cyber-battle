use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::data::battle::DragMode;
use crate::data::chapters::ChapterId;
use crate::data::characters::{CharacterId, OwnedCharacter};
use crate::data::support::SupportPair;
use crate::localization::Locale;

pub(super) fn plugin(app: &mut App) {
    if !app.world().contains_resource::<SaveData>() {
        app.insert_resource(SaveData::load_or_default());
    }
}

pub const MAX_SQUAD_SIZE: usize = 6;
pub const MIN_SQUAD_SIZE: usize = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterSaveData {
    pub chapter_id: ChapterId,
    pub is_cleared: bool,
}

fn default_allow_diagonal_movement() -> bool {
    true
}

fn default_music_enabled() -> bool {
    true
}

fn default_sound_effects_enabled() -> bool {
    true
}

fn default_dissolve_animation_enabled() -> bool {
    true
}

fn default_unit_dissolve_duration() -> f32 {
    crate::battle::dissolve::DEFAULT_UNIT_DISSOLVE_DURATION
}

fn default_boss_dissolve_duration() -> f32 {
    crate::battle::dissolve::DEFAULT_BOSS_DISSOLVE_DURATION
}

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct SaveData {
    pub version: u32,
    #[serde(alias = "jobs")]
    pub characters: Vec<OwnedCharacter>,
    pub active_units: Vec<usize>,
    pub music_volume: f32,
    #[serde(default = "default_music_enabled")]
    pub music_enabled: bool,
    pub sound_effects_volume: f32,
    #[serde(default = "default_sound_effects_enabled")]
    pub sound_effects_enabled: bool,
    pub locale: Locale,
    pub drag_mode: DragMode,
    #[serde(default = "default_allow_diagonal_movement")]
    pub allow_diagonal_movement: bool,
    #[serde(default = "default_dissolve_animation_enabled")]
    pub dissolve_animation_enabled: bool,
    #[serde(default = "default_unit_dissolve_duration")]
    pub unit_dissolve_duration: f32,
    #[serde(default = "default_boss_dissolve_duration")]
    pub boss_dissolve_duration: f32,
    pub supports: HashMap<SupportPair, u32>,
    pub unlocked_chapters: Vec<ChapterSaveData>,
    pub current_chapter: ChapterId,
}

impl Default for SaveData {
    fn default() -> Self {
        // Exact port of `save_data/default_save_data.tres` + `game_data.gd` (level 10)
        Self {
            version: 1,
            characters: vec![
                OwnedCharacter::new(CharacterId::Yachie, 10),
                OwnedCharacter::new(CharacterId::Saki, 10),
                OwnedCharacter::new(CharacterId::Yuuma, 10),
                OwnedCharacter::new(CharacterId::EagleSpirit, 10),
                OwnedCharacter::new(CharacterId::OtterSpirit, 10),
                OwnedCharacter::new(CharacterId::WolfSpirit, 10),
                OwnedCharacter::new(CharacterId::EagleSpirit, 10),
                OwnedCharacter::new(CharacterId::OtterSpirit, 10),
                OwnedCharacter::new(CharacterId::WolfSpirit, 10),
            ],
            active_units: vec![0, 1, 2, 3, 4, 5],
            music_volume: 1.0,
            music_enabled: true,
            sound_effects_volume: 1.0,
            sound_effects_enabled: true,
            locale: Locale::En,
            drag_mode: DragMode::Click,
            allow_diagonal_movement: true,
            dissolve_animation_enabled: true,
            unit_dissolve_duration: crate::battle::dissolve::DEFAULT_UNIT_DISSOLVE_DURATION,
            boss_dissolve_duration: crate::battle::dissolve::DEFAULT_BOSS_DISSOLVE_DURATION,
            supports: HashMap::new(),
            unlocked_chapters: ChapterId::ALL
                .into_iter()
                .map(|chapter_id| ChapterSaveData {
                    chapter_id,
                    is_cleared: false,
                })
                .collect(),
            current_chapter: ChapterId::GreavesOfClay,
        }
    }
}

impl SaveData {
    #[cfg(not(target_arch = "wasm32"))]
    fn save_path() -> PathBuf {
        PathBuf::from("save-data.json")
    }

    #[cfg(target_arch = "wasm32")]
    const STORAGE_KEY: &'static str = "cyber-battle-save-data";

    #[cfg(not(target_arch = "wasm32"))]
    fn load_raw() -> Option<String> {
        std::fs::read_to_string(Self::save_path()).ok()
    }

    #[cfg(target_arch = "wasm32")]
    fn load_raw() -> Option<String> {
        web_sys::window()?
            .local_storage()
            .ok()??
            .get_item(Self::STORAGE_KEY)
            .ok()?
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_raw(json: &str) {
        let _ = std::fs::write(Self::save_path(), json);
    }

    #[cfg(target_arch = "wasm32")]
    fn save_raw(json: &str) {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.set_item(Self::STORAGE_KEY, json);
        }
    }

    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    fn delete_raw() {
        let _ = std::fs::remove_file(Self::save_path());
    }

    #[cfg(all(target_arch = "wasm32", not(test)))]
    fn delete_raw() {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.remove_item(Self::STORAGE_KEY);
        }
    }

    #[cfg(test)]
    fn delete_raw() {}

    pub fn load_or_default() -> Self {
        if let Some(contents) = Self::load_raw()
            && let Ok(mut data) = serde_json::from_str::<SaveData>(&contents)
        {
            for chapter_id in ChapterId::ALL {
                data.unlock_chapter(chapter_id);
            }
            data.unit_dissolve_duration =
                crate::battle::dissolve::clamp_dissolve_duration(data.unit_dissolve_duration);
            data.boss_dissolve_duration =
                crate::battle::dissolve::clamp_dissolve_duration(data.boss_dissolve_duration);
            return data;
        }
        Self::default()
    }

    pub fn save_to_disk(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            Self::save_raw(&json);
        }
    }

    pub fn reset_to_default(&mut self) {
        *self = Self::default();
        Self::delete_raw();
    }

    pub fn effective_music_volume(&self) -> f32 {
        if self.music_enabled {
            self.music_volume.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn effective_sfx_volume(&self) -> f32 {
        if self.sound_effects_enabled {
            self.sound_effects_volume.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn unlock_chapter(&mut self, chapter_id: ChapterId) {
        if !self.is_chapter_unlocked(chapter_id) {
            self.unlocked_chapters.push(ChapterSaveData {
                chapter_id,
                is_cleared: false,
            });
        }
    }

    pub fn is_chapter_unlocked(&self, chapter_id: ChapterId) -> bool {
        self.unlocked_chapters
            .iter()
            .any(|c| c.chapter_id == chapter_id)
    }

    pub fn is_chapter_cleared(&self, chapter_id: ChapterId) -> bool {
        self.unlocked_chapters
            .iter()
            .any(|c| c.chapter_id == chapter_id && c.is_cleared)
    }

    pub fn mark_chapter_cleared(&mut self, chapter_id: ChapterId) {
        if !self.is_chapter_unlocked(chapter_id) {
            self.unlock_chapter(chapter_id);
        }
        if let Some(entry) = self
            .unlocked_chapters
            .iter_mut()
            .find(|c| c.chapter_id == chapter_id)
        {
            entry.is_cleared = true;
        }
    }

    pub fn swap_characters(&mut self, old_char_idx: Option<usize>, new_char_idx: usize) {
        if new_char_idx >= self.characters.len() {
            return;
        }
        if let Some(old_idx) = old_char_idx {
            let Some(old_slot) = self.active_units.iter().position(|&i| i == old_idx) else {
                return;
            };
            let existing_new_slot = self.active_units.iter().position(|&i| i == new_char_idx);
            self.active_units[old_slot] = new_char_idx;
            if let Some(new_slot) = existing_new_slot {
                self.active_units[new_slot] = old_idx;
            }
        } else if self.active_units.len() < MAX_SQUAD_SIZE
            && !self.active_units.contains(&new_char_idx)
        {
            self.active_units.push(new_char_idx);
        }
    }

    pub fn remove_character(&mut self, char_idx: usize) {
        if let Some(pos) = self.active_units.iter().position(|&i| i == char_idx) {
            self.active_units.remove(pos);
        }
    }

    pub fn add_support_level(&mut self, pair: SupportPair) {
        let entry = self.supports.entry(pair).or_insert(0);
        *entry += 1;
    }

    pub fn support_level(&self, pair: SupportPair) -> u32 {
        self.supports.get(&pair).copied().unwrap_or(0)
    }

    pub fn max_support_level(&self) -> u32 {
        // Matches `support_selection_menu.tscn`: support_level_chapters = [GreavesOfClay, null, null, null]
        if self.is_chapter_unlocked(ChapterId::GreavesOfClay) {
            1
        } else {
            0
        }
    }
}
