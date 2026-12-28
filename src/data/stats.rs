use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::characters::CharacterDef;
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
    pub fn from_character(def: &CharacterDef, level: i32) -> Self {
        let mut s = Self {
            unit_name: def.name.clone(),
            unit_type: def.unit_type.clone(),
            health_percentage: def.health_percentage,
            attack_percentage: def.attack_percentage,
            defense_percentage: def.defense_percentage,
            spiritual_attack_percentage: def.spiritual_attack_percentage,
            spiritual_defense_percentage: def.spiritual_defense_percentage,
            status_ailment_vulnerability: def.status_ailment_vulnerability,
            status_ailment_vulnerabilities: HashMap::new(),
            same_attribute_resistance: def.same_attribute_resistance,
            attribute: def.attribute,
            weapon_type: def.weapon_type,
            max_turn_counter: def.max_turn_counter,
            can_randomize_turn_counter: def.can_randomize_turn_counter,
            movement_range: def.movement_range,
            skill_activation_rate_modifier: def.skill_activation_rate_modifier,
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
