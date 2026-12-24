use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum WeaponType {
    #[default]
    Sword,
    Gun,
    Spear,
    Staff,
}

impl WeaponType {
    pub const ALL: [WeaponType; 4] = [
        WeaponType::Sword,
        WeaponType::Gun,
        WeaponType::Spear,
        WeaponType::Staff,
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "sword" => Some(WeaponType::Sword),
            "gun" => Some(WeaponType::Gun),
            "spear" => Some(WeaponType::Spear),
            "staff" => Some(WeaponType::Staff),
            _ => None,
        }
    }

    pub fn def(self) -> &'static WeaponDef {
        get_weapon_def(self)
    }

    pub fn beats(self) -> Option<WeaponType> {
        self.def().beats
    }

    pub fn is_physical(self) -> bool {
        self.def().is_physical
    }

    pub fn damage_modifier(self) -> f64 {
        self.def().damage_modifier
    }

    pub fn advantage_multiplier(self) -> f64 {
        self.def().advantage_multiplier
    }

    pub fn disadvantage_multiplier(self) -> f64 {
        self.def().disadvantage_multiplier
    }

    pub fn texture_path(self) -> &'static str {
        &self.def().texture_path
    }

    pub fn hit_sfx_path(self) -> &'static str {
        &self.def().hit_sfx_path
    }

    pub fn hit_sfx_volume_db(self) -> f32 {
        self.def().hit_sfx_volume_db
    }

    pub fn localization_key(self) -> &'static str {
        &self.def().localization_key
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeaponDef {
    pub id: WeaponType,
    pub localization_key: String,
    pub texture_path: String,
    pub hit_sfx_path: String,
    pub hit_sfx_volume_db: f32,
    pub is_physical: bool,
    pub damage_modifier: f64,
    pub beats: Option<WeaponType>,
    pub advantage_multiplier: f64,
    pub disadvantage_multiplier: f64,
}

const WEAPONS_TOML: &str = include_str!("../../assets/data/weapons.toml");

fn default_damage_modifier() -> f64 {
    1.57
}

fn default_advantage_multiplier() -> f64 {
    2.0
}

fn default_disadvantage_multiplier() -> f64 {
    0.8
}

#[derive(Debug, Deserialize)]
struct WeaponToml {
    localization_key: String,
    texture_path: String,
    hit_sfx_path: String,
    #[serde(default)]
    hit_sfx_volume_db: f32,
    is_physical: bool,
    #[serde(default = "default_damage_modifier")]
    damage_modifier: f64,
    #[serde(default)]
    beats: Option<WeaponType>,
    #[serde(default = "default_advantage_multiplier")]
    advantage_multiplier: f64,
    #[serde(default = "default_disadvantage_multiplier")]
    disadvantage_multiplier: f64,
}

pub fn parse_weapons_toml(content: &str) -> Result<HashMap<WeaponType, WeaponDef>, String> {
    let raw: HashMap<String, WeaponToml> = toml::from_str(content).map_err(|e| e.to_string())?;
    let mut defs = HashMap::new();

    for (key, w) in raw {
        let Some(id) = WeaponType::from_key(&key) else {
            return Err(format!("Unknown weapon key in TOML: {key}"));
        };
        defs.insert(
            id,
            WeaponDef {
                id,
                localization_key: w.localization_key,
                texture_path: w.texture_path,
                hit_sfx_path: w.hit_sfx_path,
                hit_sfx_volume_db: w.hit_sfx_volume_db,
                is_physical: w.is_physical,
                damage_modifier: w.damage_modifier,
                beats: w.beats,
                advantage_multiplier: w.advantage_multiplier,
                disadvantage_multiplier: w.disadvantage_multiplier,
            },
        );
    }

    for weapon in WeaponType::ALL {
        if !defs.contains_key(&weapon) {
            return Err(format!("Missing weapon definition in TOML: {:?}", weapon));
        }
    }

    Ok(defs)
}

fn get_all_weapon_defs() -> &'static HashMap<WeaponType, WeaponDef> {
    static DEFS: OnceLock<HashMap<WeaponType, WeaponDef>> = OnceLock::new();
    DEFS.get_or_init(|| {
        parse_weapons_toml(WEAPONS_TOML)
            .expect("Failed to parse embedded assets/data/weapons.toml")
    })
}

pub fn get_weapon_def(weapon: WeaponType) -> &'static WeaponDef {
    get_all_weapon_defs()
        .get(&weapon)
        .unwrap_or_else(|| panic!("Missing WeaponDef for weapon: {:?}", weapon))
}
