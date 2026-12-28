use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::chapters::ChapterId;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DialogueEntry {
    pub speaker: String,
    pub line: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ChapterCutscenes {
    #[serde(default)]
    pub pre_battle_script: Vec<String>,
    #[serde(default)]
    pub pre_battle_dialogue: Vec<DialogueEntry>,
    #[serde(default)]
    pub post_battle_script: Vec<String>,
    #[serde(default)]
    pub post_battle_dialogue: Vec<DialogueEntry>,
}

const CUTSCENES_TOML: &str = include_str!("../../assets/data/cutscenes.toml");

pub fn parse_cutscenes_toml(content: &str) -> Result<HashMap<ChapterId, ChapterCutscenes>, String> {
    let raw: HashMap<String, ChapterCutscenes> =
        toml::from_str(content).map_err(|e| e.to_string())?;
    let mut defs = HashMap::new();

    for (key, cutscenes) in raw {
        let Some(id) = ChapterId::from_key(&key) else {
            return Err(format!("Unknown chapter key in cutscenes TOML: {key}"));
        };
        defs.insert(id, cutscenes);
    }

    Ok(defs)
}

fn get_all_cutscenes() -> &'static HashMap<ChapterId, ChapterCutscenes> {
    static DEFS: OnceLock<HashMap<ChapterId, ChapterCutscenes>> = OnceLock::new();
    DEFS.get_or_init(|| {
        parse_cutscenes_toml(CUTSCENES_TOML)
            .expect("Failed to parse embedded assets/data/cutscenes.toml")
    })
}

pub fn get_chapter_cutscenes(id: ChapterId) -> Option<&'static ChapterCutscenes> {
    get_all_cutscenes().get(&id)
}
