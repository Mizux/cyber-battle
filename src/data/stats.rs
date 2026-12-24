use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::status_effects::StatusEffectType;
use super::weapons::WeaponType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Attribute {
    #[default]
    None,
    Attribute1,
    Attribute2,
}

impl Attribute {
    pub fn beats(self) -> Option<Attribute> {
        match self {
            Attribute::Attribute1 => Some(Attribute::Attribute2),
            Attribute::Attribute2 => Some(Attribute::Attribute1),
            Attribute::None => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum StatsType {
    #[default]
    None,
    Attack,
    Defense,
    SpiritualAttack,
    SpiritualDefense,
    SkillActivationRateModifier,
    StatusEffectVulnerability,
}

impl StatsType {
    pub fn localization_key(self) -> &'static str {
        match self {
            StatsType::None => "NONE",
            StatsType::Attack => "ATTACK",
            StatsType::Defense => "DEFENSE",
            StatsType::SpiritualAttack => "SPIRITUAL_ATTACK",
            StatsType::SpiritualDefense => "SPIRITUAL_DEFENSE",
            StatsType::SkillActivationRateModifier => "SKILL_ACTIVATION_RATE_MODIFIER",
            StatsType::StatusEffectVulnerability => "STATUS_EFFECT_VULNERABILITY",
        }
    }
}

pub const DEFAULT_HP: i32 = 1500;
pub const DEFAULT_STAT: i32 = 50;
pub const STAT_GROWTH_PER_LEVEL: f64 = 0.1;

#[derive(Debug, Clone)]
pub struct StatsTemplate {
    pub unit_name: &'static str,
    pub unit_type: &'static str,
    pub health_percentage: f64,
    pub attack_percentage: f64,
    pub defense_percentage: f64,
    pub spiritual_attack_percentage: f64,
    pub spiritual_defense_percentage: f64,
    pub status_ailment_vulnerability: f32,
    pub same_attribute_resistance: f32,
    pub attribute: Attribute,
    pub weapon_type: WeaponType,
    pub max_turn_counter: i32,
    pub can_randomize_turn_counter: bool,
    pub movement_range: i32,
    pub skill_activation_rate_modifier: f32,
}

#[derive(Debug, Clone)]
pub struct Stats {
    pub unit_name: String,
    pub unit_type: String,
    pub health_percentage: f64,
    pub attack_percentage: f64,
    pub defense_percentage: f64,
    pub spiritual_attack_percentage: f64,
    pub spiritual_defense_percentage: f64,
    pub status_ailment_vulnerability: f32,
    pub status_ailment_vulnerabilities: HashMap<StatusEffectType, f32>,
    pub same_attribute_resistance: f32,
    pub attribute: Attribute,
    pub weapon_type: WeaponType,
    pub max_turn_counter: i32,
    pub can_randomize_turn_counter: bool,
    pub movement_range: i32,
    pub skill_activation_rate_modifier: f32,
    pub level: i32,
    pub health: i32,
    pub attack: i32,
    pub defense: i32,
    pub spiritual_attack: i32,
    pub spiritual_defense: i32,
}

impl Stats {
    pub fn from_template(template: &StatsTemplate, level: i32) -> Self {
        let mut s = Self {
            unit_name: template.unit_name.to_string(),
            unit_type: template.unit_type.to_string(),
            health_percentage: template.health_percentage,
            attack_percentage: template.attack_percentage,
            defense_percentage: template.defense_percentage,
            spiritual_attack_percentage: template.spiritual_attack_percentage,
            spiritual_defense_percentage: template.spiritual_defense_percentage,
            status_ailment_vulnerability: template.status_ailment_vulnerability,
            status_ailment_vulnerabilities: HashMap::new(),
            same_attribute_resistance: template.same_attribute_resistance,
            attribute: template.attribute,
            weapon_type: template.weapon_type,
            max_turn_counter: template.max_turn_counter,
            can_randomize_turn_counter: template.can_randomize_turn_counter,
            movement_range: template.movement_range,
            skill_activation_rate_modifier: template.skill_activation_rate_modifier,
            level,
            health: 0,
            attack: 0,
            defense: 0,
            spiritual_attack: 0,
            spiritual_defense: 0,
        };
        s.update_stats();
        s
    }

    pub fn set_level(&mut self, level: i32) {
        self.level = level;
        self.update_stats();
    }

    fn compute_stat(level: i32, base_value: i32, modifier: f64) -> i32 {
        (((level * base_value) as f64) * STAT_GROWTH_PER_LEVEL * modifier).round() as i32
    }

    pub fn update_stats(&mut self) {
        self.health = Self::compute_stat(self.level, DEFAULT_HP, self.health_percentage);
        self.attack = Self::compute_stat(self.level, DEFAULT_STAT, self.attack_percentage);
        self.defense = Self::compute_stat(self.level, DEFAULT_STAT, self.defense_percentage);
        self.spiritual_attack =
            Self::compute_stat(self.level, DEFAULT_STAT, self.spiritual_attack_percentage);
        self.spiritual_defense =
            Self::compute_stat(self.level, DEFAULT_STAT, self.spiritual_defense_percentage);
    }

    pub fn is_physical(&self) -> bool {
        self.weapon_type.is_physical()
    }

    pub fn get_vulnerability(&self, effect_type: StatusEffectType) -> f32 {
        self.status_ailment_vulnerabilities
            .get(&effect_type)
            .copied()
            .unwrap_or(self.status_ailment_vulnerability)
    }
}

/// Exact port of `SkillApplier.calculate_damage`.
pub fn calculate_damage(
    attacker_stats: &Stats,
    defender_stats: &Stats,
    power: f32,
    weapon_type: WeaponType,
    attribute: Attribute,
) -> i32 {
    let def = (defender_stats.defense.max(1)) as f64;
    let atk = attacker_stats.attack as f64;
    let power = power as f64;

    let damage = if !weapon_type.is_physical() {
        let base = weapon_type.damage_modifier() * power * atk * atk / def;
        let resistance =
            get_attribute_resistance(defender_stats, attribute, defender_stats.attribute);
        base * (1.0 - resistance as f64)
    } else {
        let base = weapon_type.damage_modifier() * power * atk * atk / def;
        let advantage = get_weapon_type_advantage(weapon_type, defender_stats.weapon_type);
        base * advantage
    };

    damage as i32
}

pub fn get_weapon_type_advantage(attacker: WeaponType, defender: WeaponType) -> f64 {
    if attacker == defender || !attacker.is_physical() {
        return 1.0;
    }
    if attacker.beats() == Some(defender) {
        attacker.advantage_multiplier()
    } else {
        attacker.disadvantage_multiplier()
    }
}

pub fn get_attribute_resistance(
    defender_stats: &Stats,
    attacker_attribute: Attribute,
    defender_attribute: Attribute,
) -> f32 {
    if attacker_attribute == defender_attribute {
        defender_stats.same_attribute_resistance
    } else if attacker_attribute.beats() == Some(defender_attribute) {
        -1.0
    } else {
        0.0
    }
}

// Exact `.tres` templates from `stats/`

pub const EAGLE_SPIRIT_STATS: StatsTemplate = StatsTemplate {
    unit_name: "EAGLE_SPIRIT",
    unit_type: "ANIMAL_SPIRIT",
    health_percentage: 0.88,
    attack_percentage: 1.04,
    defense_percentage: 0.86,
    spiritual_attack_percentage: 0.64,
    spiritual_defense_percentage: 0.8,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Sword,
    max_turn_counter: 1,
    can_randomize_turn_counter: false,
    movement_range: 5,
    skill_activation_rate_modifier: 0.0,
};

pub const OTTER_SPIRIT_STATS: StatsTemplate = StatsTemplate {
    unit_name: "OTTER_SPIRIT",
    unit_type: "ANIMAL_SPIRIT",
    health_percentage: 0.64,
    attack_percentage: 0.5,
    defense_percentage: 0.7,
    spiritual_attack_percentage: 1.25,
    spiritual_defense_percentage: 1.15,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Staff,
    max_turn_counter: 1,
    can_randomize_turn_counter: false,
    movement_range: 5,
    skill_activation_rate_modifier: 0.0,
};

pub const SAKI_STATS: StatsTemplate = StatsTemplate {
    unit_name: "SAKI",
    unit_type: "ANIMAL_SPIRIT",
    health_percentage: 1.0,
    attack_percentage: 1.4,
    defense_percentage: 0.9,
    spiritual_attack_percentage: 0.8,
    spiritual_defense_percentage: 0.9,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Gun,
    max_turn_counter: 1,
    can_randomize_turn_counter: false,
    movement_range: 5,
    skill_activation_rate_modifier: 0.0,
};

pub const WOLF_SPIRIT_STATS: StatsTemplate = StatsTemplate {
    unit_name: "WOLF_SPIRIT",
    unit_type: "ANIMAL_SPIRIT",
    health_percentage: 0.95,
    attack_percentage: 0.95,
    defense_percentage: 1.13,
    spiritual_attack_percentage: 0.72,
    spiritual_defense_percentage: 0.5,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Spear,
    max_turn_counter: 1,
    can_randomize_turn_counter: false,
    movement_range: 5,
    skill_activation_rate_modifier: 0.0,
};

pub const YACHIE_STATS: StatsTemplate = StatsTemplate {
    unit_name: "YACHIE",
    unit_type: "ANIMAL_SPIRIT",
    health_percentage: 0.9,
    attack_percentage: 1.3,
    defense_percentage: 1.0,
    spiritual_attack_percentage: 0.95,
    spiritual_defense_percentage: 0.85,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Sword,
    max_turn_counter: 1,
    can_randomize_turn_counter: false,
    movement_range: 5,
    skill_activation_rate_modifier: 0.0,
};

pub const YUUMA_STATS: StatsTemplate = StatsTemplate {
    unit_name: "YUUMA",
    unit_type: "ANIMAL_SPIRIT",
    health_percentage: 1.2,
    attack_percentage: 1.2,
    defense_percentage: 1.0,
    spiritual_attack_percentage: 0.9,
    spiritual_defense_percentage: 0.7,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Spear,
    max_turn_counter: 1,
    can_randomize_turn_counter: false,
    movement_range: 5,
    skill_activation_rate_modifier: 0.0,
};

pub const DRACORIN_STATS: StatsTemplate = StatsTemplate {
    unit_name: "DRACORIN",
    unit_type: "HANIWA",
    health_percentage: 1.08,
    attack_percentage: 1.44551,
    defense_percentage: 0.921067,
    spiritual_attack_percentage: 0.0321224,
    spiritual_defense_percentage: 2.87833,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Spear,
    max_turn_counter: 3,
    can_randomize_turn_counter: false,
    movement_range: 4,
    skill_activation_rate_modifier: 0.0,
};

pub const HANIWA_ORBLING_STATS: StatsTemplate = StatsTemplate {
    unit_name: "HANIWA_ORBLING",
    unit_type: "HANIWA",
    health_percentage: 0.792,
    attack_percentage: 1.18025,
    defense_percentage: 0.713636,
    spiritual_attack_percentage: 0.0131139,
    spiritual_defense_percentage: 1.98232,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Sword,
    max_turn_counter: 2,
    can_randomize_turn_counter: false,
    movement_range: 5,
    skill_activation_rate_modifier: 0.0,
};

pub const TRAINING_BOSS_STATS: StatsTemplate = StatsTemplate {
    unit_name: "TRAINING_BOSS",
    unit_type: "HANIWA",
    health_percentage: 10.0,
    attack_percentage: 1.0,
    defense_percentage: 0.8,
    spiritual_attack_percentage: 0.2,
    spiritual_defense_percentage: 1.2,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Sword,
    max_turn_counter: 1,
    can_randomize_turn_counter: false,
    movement_range: 6,
    skill_activation_rate_modifier: 0.0,
};

pub const TRAINING_ORBLING_STATS: StatsTemplate = StatsTemplate {
    unit_name: "TRAINING_ORBLING",
    unit_type: "HANIWA",
    health_percentage: 0.2,
    attack_percentage: 0.2,
    defense_percentage: 0.2,
    spiritual_attack_percentage: 0.2,
    spiritual_defense_percentage: 0.2,
    status_ailment_vulnerability: 1.0,
    same_attribute_resistance: 0.0,
    attribute: Attribute::None,
    weapon_type: WeaponType::Sword,
    max_turn_counter: 1,
    can_randomize_turn_counter: false,
    movement_range: 5,
    skill_activation_rate_modifier: 0.0,
};
