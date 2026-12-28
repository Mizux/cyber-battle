use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::skills::SkillId;
use super::stats::{Attribute, Stats};
use super::weapons::WeaponType;

pub const UNLOCK_SKILL_LEVEL_MULTIPLE: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CharacterId {
    EagleSpirit,
    OtterSpirit,
    Saki,
    WolfSpirit,
    Yachie,
    Yuuma,
    Dracorin,
    HaniwaOrbling,
    TrainingBoss,
    TrainingOrbling,
}

impl CharacterId {
    pub const ALL: [CharacterId; 10] = [
        CharacterId::EagleSpirit,
        CharacterId::OtterSpirit,
        CharacterId::Saki,
        CharacterId::WolfSpirit,
        CharacterId::Yachie,
        CharacterId::Yuuma,
        CharacterId::Dracorin,
        CharacterId::HaniwaOrbling,
        CharacterId::TrainingBoss,
        CharacterId::TrainingOrbling,
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "eagle_spirit" => Some(CharacterId::EagleSpirit),
            "otter_spirit" => Some(CharacterId::OtterSpirit),
            "saki" => Some(CharacterId::Saki),
            "wolf_spirit" => Some(CharacterId::WolfSpirit),
            "yachie" => Some(CharacterId::Yachie),
            "yuuma" => Some(CharacterId::Yuuma),
            "dracorin" => Some(CharacterId::Dracorin),
            "haniwa_orbling" => Some(CharacterId::HaniwaOrbling),
            "training_boss" => Some(CharacterId::TrainingBoss),
            "training_orbling" => Some(CharacterId::TrainingOrbling),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CharacterDef {
    pub id: CharacterId,
    pub name: String,
    pub unit_type: String,
    pub portrait: String,
    pub full_portrait: String,
    pub skills: Vec<SkillId>,
    pub weapon_type: WeaponType,
    pub health_percentage: f64,
    pub attack_percentage: f64,
    pub defense_percentage: f64,
    pub spiritual_attack_percentage: f64,
    pub spiritual_defense_percentage: f64,
    pub status_ailment_vulnerability: f32,
    pub same_attribute_resistance: f32,
    pub attribute: Attribute,
    pub max_turn_counter: i32,
    pub can_randomize_turn_counter: bool,
    pub movement_range: i32,
    pub skill_activation_rate_modifier: f32,
}

impl CharacterDef {
    pub fn unlocked_skills(&self, level: i32) -> &[SkillId] {
        let count = (level / UNLOCK_SKILL_LEVEL_MULTIPLE).max(0) as usize;
        let clamped = count.min(self.skills.len());
        &self.skills[..clamped]
    }

    pub fn compute_stats(&self, level: i32) -> Stats {
        Stats::from_character(self, level)
    }
}

const CHARACTERS_TOML: &str = include_str!("../../assets/data/characters.toml");

fn default_status_ailment_vulnerability() -> f32 {
    1.0
}

fn default_max_turn_counter() -> i32 {
    1
}

fn default_movement_range() -> i32 {
    5
}

#[derive(Debug, Deserialize)]
struct CharacterToml {
    name: String,
    unit_type: String,
    portrait: String,
    full_portrait: String,
    #[serde(default)]
    skills: Vec<SkillId>,
    weapon_type: WeaponType,
    health_percentage: f64,
    attack_percentage: f64,
    defense_percentage: f64,
    spiritual_attack_percentage: f64,
    spiritual_defense_percentage: f64,
    #[serde(default = "default_status_ailment_vulnerability")]
    status_ailment_vulnerability: f32,
    #[serde(default)]
    same_attribute_resistance: f32,
    #[serde(default)]
    attribute: Attribute,
    #[serde(default = "default_max_turn_counter")]
    max_turn_counter: i32,
    #[serde(default)]
    can_randomize_turn_counter: bool,
    #[serde(default = "default_movement_range")]
    movement_range: i32,
    #[serde(default)]
    skill_activation_rate_modifier: f32,
}

pub fn parse_characters_toml(content: &str) -> Result<HashMap<CharacterId, CharacterDef>, String> {
    let raw: HashMap<String, CharacterToml> = toml::from_str(content).map_err(|e| e.to_string())?;
    let mut defs = HashMap::new();

    for (key, ch) in raw {
        let Some(id) = CharacterId::from_key(&key) else {
            return Err(format!("Unknown character key in TOML: {key}"));
        };
        defs.insert(
            id,
            CharacterDef {
                id,
                name: ch.name,
                unit_type: ch.unit_type,
                portrait: ch.portrait,
                full_portrait: ch.full_portrait,
                skills: ch.skills,
                weapon_type: ch.weapon_type,
                health_percentage: ch.health_percentage,
                attack_percentage: ch.attack_percentage,
                defense_percentage: ch.defense_percentage,
                spiritual_attack_percentage: ch.spiritual_attack_percentage,
                spiritual_defense_percentage: ch.spiritual_defense_percentage,
                status_ailment_vulnerability: ch.status_ailment_vulnerability,
                same_attribute_resistance: ch.same_attribute_resistance,
                attribute: ch.attribute,
                max_turn_counter: ch.max_turn_counter,
                can_randomize_turn_counter: ch.can_randomize_turn_counter,
                movement_range: ch.movement_range,
                skill_activation_rate_modifier: ch.skill_activation_rate_modifier,
            },
        );
    }

    for char_id in CharacterId::ALL {
        if !defs.contains_key(&char_id) {
            return Err(format!(
                "Missing character definition in TOML: {:?}",
                char_id
            ));
        }
    }

    Ok(defs)
}

fn get_all_character_defs() -> &'static HashMap<CharacterId, CharacterDef> {
    static DEFS: OnceLock<HashMap<CharacterId, CharacterDef>> = OnceLock::new();
    DEFS.get_or_init(|| {
        parse_characters_toml(CHARACTERS_TOML)
            .expect("Failed to parse embedded assets/data/characters.toml")
    })
}

pub fn get_character_def(id: CharacterId) -> &'static CharacterDef {
    get_all_character_defs()
        .get(&id)
        .unwrap_or_else(|| panic!("Missing CharacterDef for character: {:?}", id))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnedCharacter {
    #[serde(alias = "job_id")]
    pub character_id: CharacterId,
    pub level: i32,
}

impl OwnedCharacter {
    pub fn new(character_id: CharacterId, level: i32) -> Self {
        Self {
            character_id,
            level,
        }
    }

    pub fn def(&self) -> &'static CharacterDef {
        get_character_def(self.character_id)
    }

    pub fn compute_stats(&self) -> Stats {
        self.def().compute_stats(self.level)
    }
}
