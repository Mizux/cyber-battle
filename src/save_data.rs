use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::data::chapters::ChapterId;
use crate::data::enums::{DragMode, SupportPair};
use crate::data::jobs::{JobId, OwnedJob};
use crate::localization::Locale;

pub const MAX_SQUAD_SIZE: usize = 6;
pub const MIN_SQUAD_SIZE: usize = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterSaveData {
    pub chapter_id: ChapterId,
    pub is_cleared: bool,
}

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct SaveData {
    pub version: u32,
    pub jobs: Vec<OwnedJob>,
    pub active_units: Vec<usize>,
    pub music_volume: f32,
    pub sound_effects_volume: f32,
    pub locale: Locale,
    pub drag_mode: DragMode,
    pub supports: HashMap<SupportPair, u32>,
    pub unlocked_chapters: Vec<ChapterSaveData>,
    pub current_chapter: ChapterId,
}

impl Default for SaveData {
    fn default() -> Self {
        // Exact port of `save_data/default_save_data.tres` + `game_data.gd` (level 10)
        Self {
            version: 1,
            jobs: vec![
                OwnedJob::new(JobId::Yachie, 10),
                OwnedJob::new(JobId::Saki, 10),
                OwnedJob::new(JobId::Yuuma, 10),
                OwnedJob::new(JobId::EagleSpirit, 10),
                OwnedJob::new(JobId::OtterSpirit, 10),
                OwnedJob::new(JobId::WolfSpirit, 10),
                OwnedJob::new(JobId::EagleSpirit, 10),
                OwnedJob::new(JobId::OtterSpirit, 10),
                OwnedJob::new(JobId::WolfSpirit, 10),
            ],
            active_units: vec![0, 1, 2, 3, 4, 5],
            music_volume: 1.0,
            sound_effects_volume: 1.0,
            locale: Locale::En,
            drag_mode: DragMode::Click,
            supports: HashMap::new(),
            unlocked_chapters: vec![
                ChapterSaveData {
                    chapter_id: ChapterId::Tutorial,
                    is_cleared: false,
                },
                ChapterSaveData {
                    chapter_id: ChapterId::GreavesOfClay,
                    is_cleared: false,
                },
            ],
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

    pub fn load_or_default() -> Self {
        if let Some(contents) = Self::load_raw()
            && let Ok(mut data) = serde_json::from_str::<SaveData>(&contents)
        {
            if data.unlocked_chapters.is_empty() {
                data.unlock_chapter(ChapterId::Tutorial);
                data.unlock_chapter(ChapterId::GreavesOfClay);
            }
            return data;
        }
        Self::default()
    }

    pub fn save_to_disk(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            Self::save_raw(&json);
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

    pub fn swap_jobs(&mut self, old_job_idx: Option<usize>, new_job_idx: usize) {
        if new_job_idx >= self.jobs.len() {
            return;
        }
        if let Some(old_idx) = old_job_idx {
            let Some(old_slot) = self.active_units.iter().position(|&i| i == old_idx) else {
                return;
            };
            let existing_new_slot = self.active_units.iter().position(|&i| i == new_job_idx);
            self.active_units[old_slot] = new_job_idx;
            if let Some(new_slot) = existing_new_slot {
                self.active_units[new_slot] = old_idx;
            }
        } else if self.active_units.len() < MAX_SQUAD_SIZE
            && !self.active_units.contains(&new_job_idx)
        {
            self.active_units.push(new_job_idx);
        }
    }

    pub fn remove_job(&mut self, job_idx: usize) {
        if let Some(pos) = self.active_units.iter().position(|&i| i == job_idx) {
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
