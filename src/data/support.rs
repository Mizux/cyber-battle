use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::cutscenes::DialogueEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SupportPair {
    YachieAndSaki,
    SakiAndYuuma,
    YuumaAndYachie,
}

impl SupportPair {
    pub const ALL: [SupportPair; 3] = [
        SupportPair::YachieAndSaki,
        SupportPair::SakiAndYuuma,
        SupportPair::YuumaAndYachie,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SupportPair::YachieAndSaki => "YACHIE_AND_SAKI",
            SupportPair::SakiAndYuuma => "SAKI_AND_YUUMA",
            SupportPair::YuumaAndYachie => "YUUMA_AND_YACHIE",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "yachie_and_saki" => Some(SupportPair::YachieAndSaki),
            "saki_and_yuuma" => Some(SupportPair::SakiAndYuuma),
            "yuuma_and_yachie" => Some(SupportPair::YuumaAndYachie),
            _ => None,
        }
    }
}

pub type SupportDialogues = HashMap<(SupportPair, u32), Vec<DialogueEntry>>;

const SUPPORTS_TOML: &str = include_str!("../../assets/data/supports.toml");

fn parse_support_level_key(key: &str) -> Option<u32> {
    let level_str = key.strip_prefix("level_")?;
    let level: u32 = level_str.parse().ok()?;
    (level >= 1 && level.to_string() == level_str).then_some(level)
}

pub fn parse_supports_toml(content: &str) -> Result<SupportDialogues, String> {
    let raw: HashMap<String, HashMap<String, Vec<DialogueEntry>>> =
        toml::from_str(content).map_err(|e| e.to_string())?;
    let mut defs = HashMap::new();

    for (pair_key, levels) in raw {
        let Some(pair) = SupportPair::from_key(&pair_key) else {
            return Err(format!(
                "Unknown support pair key in supports TOML: {pair_key}"
            ));
        };
        for (level_key, entries) in levels {
            let Some(level) = parse_support_level_key(&level_key) else {
                return Err(format!(
                    "Invalid support level key in supports TOML for {pair_key}: {level_key}"
                ));
            };
            defs.insert((pair, level), entries);
        }
    }

    Ok(defs)
}

fn get_all_supports() -> &'static SupportDialogues {
    static DEFS: OnceLock<SupportDialogues> = OnceLock::new();
    DEFS.get_or_init(|| {
        parse_supports_toml(SUPPORTS_TOML)
            .expect("Failed to parse embedded assets/data/supports.toml")
    })
}

pub fn get_support_dialogue(pair: SupportPair, level: u32) -> Option<&'static [DialogueEntry]> {
    get_all_supports().get(&(pair, level)).map(Vec::as_slice)
}
