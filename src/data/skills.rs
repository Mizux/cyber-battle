use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::localization::Localization;

use super::stats::Attribute;
use super::status_effects::{StatusEffectId, StatusEffectType, get_status_effect_def};
use super::weapons::WeaponType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AreaOfEffect {
    #[default]
    None,
    Equip,
    Pincer,
    AreaX,
    CrossX,
    SelfOnly,
    HorizontalX,
    VerticalX,
    RowsX,
    ColumnsX,
    Chain,
    All,
    Remote,
    Random,
}

impl AreaOfEffect {
    pub fn is_targeted_individually(self) -> bool {
        matches!(
            self,
            AreaOfEffect::None
                | AreaOfEffect::Equip
                | AreaOfEffect::Pincer
                | AreaOfEffect::SelfOnly
                | AreaOfEffect::Chain
                | AreaOfEffect::All
        )
    }

    pub fn localization_key(self) -> &'static str {
        match self {
            AreaOfEffect::None => "NONE",
            AreaOfEffect::Equip => "EQUIP",
            AreaOfEffect::Pincer => "PINCER",
            AreaOfEffect::AreaX => "AREA_X",
            AreaOfEffect::CrossX => "CROSS_X",
            AreaOfEffect::SelfOnly => "SELF",
            AreaOfEffect::HorizontalX => "HORIZONTAL_X",
            AreaOfEffect::VerticalX => "VERTICAL_X",
            AreaOfEffect::RowsX => "ROWS_X",
            AreaOfEffect::ColumnsX => "COLUMNS_X",
            AreaOfEffect::Chain => "CHAIN",
            AreaOfEffect::All => "ALL",
            AreaOfEffect::Remote => "REMOTE",
            AreaOfEffect::Random => "RANDOM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SkillType {
    #[default]
    Attack,
    Heal,
    CureAilment,
    Buff,
    Debuff,
    Counter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillId {
    Antidote,
    Chomp,
    CircleSlash,
    Escape,
    Heal,
    HealChain,
    HealingAura,
    Morale,
    PassiveAttackBuff,
    PoisonedDagger,
    Punch,
    PushingSlash,
    QuickShot,
    Regenerate,
    Shoot,
    Sleep,
    Summon,
    SweepRow,
    TailSweep,
    VerticalStab,
    WideBite,
}

impl SkillId {
    pub const ALL: [SkillId; 21] = [
        SkillId::Antidote,
        SkillId::Chomp,
        SkillId::CircleSlash,
        SkillId::Escape,
        SkillId::Heal,
        SkillId::HealChain,
        SkillId::HealingAura,
        SkillId::Morale,
        SkillId::PassiveAttackBuff,
        SkillId::PoisonedDagger,
        SkillId::Punch,
        SkillId::PushingSlash,
        SkillId::QuickShot,
        SkillId::Regenerate,
        SkillId::Shoot,
        SkillId::Sleep,
        SkillId::Summon,
        SkillId::SweepRow,
        SkillId::TailSweep,
        SkillId::VerticalStab,
        SkillId::WideBite,
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "antidote" => Some(SkillId::Antidote),
            "chomp" => Some(SkillId::Chomp),
            "circle_slash" => Some(SkillId::CircleSlash),
            "escape" => Some(SkillId::Escape),
            "heal" => Some(SkillId::Heal),
            "heal_chain" => Some(SkillId::HealChain),
            "healing_aura" => Some(SkillId::HealingAura),
            "morale" => Some(SkillId::Morale),
            "passive_attack_buff" => Some(SkillId::PassiveAttackBuff),
            "poisoned_dagger" => Some(SkillId::PoisonedDagger),
            "punch" => Some(SkillId::Punch),
            "pushing_slash" => Some(SkillId::PushingSlash),
            "quick_shot" => Some(SkillId::QuickShot),
            "regenerate" => Some(SkillId::Regenerate),
            "shoot" => Some(SkillId::Shoot),
            "sleep" => Some(SkillId::Sleep),
            "summon" => Some(SkillId::Summon),
            "sweep_row" => Some(SkillId::SweepRow),
            "tail_sweep" => Some(SkillId::TailSweep),
            "vertical_stab" => Some(SkillId::VerticalStab),
            "wide_bite" => Some(SkillId::WideBite),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SkillEffectKind {
    #[default]
    None,
    Chomp,
    EmptyStatic,
    Shooting,
    SimpleHit,
    SimpleSpear,
    Sweep,
    HealMissile,
    AntidoteMissile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SummonEnemyKind {
    HaniwaOrbling,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkillDef {
    pub id: SkillId,
    pub skill_name: String,
    pub skill_type: SkillType,
    pub area_of_effect: AreaOfEffect,
    pub area_of_effect_size: i32,
    pub activation_rate: f32,
    pub is_pusher: bool,
    pub primary_power: f32,
    pub primary_weapon_type: WeaponType,
    pub primary_attribute: Attribute,
    pub secondary_power: f32,
    pub secondary_weapon_type: WeaponType,
    pub secondary_attribute: Attribute,
    pub absorb_rate: f32,
    pub max_heal: i32,
    pub status_effects: Vec<StatusEffectId>,
    pub status_effect_infliction_rate: f32,
    pub cured_status_effects: Vec<StatusEffectType>,
    pub effect_kind: SkillEffectKind,
    pub is_delayed: bool,
    pub summon_enemy: Option<SummonEnemyKind>,
    pub is_escape: bool,
}

impl SkillDef {
    pub fn is_physical(&self) -> bool {
        self.primary_weapon_type.is_physical()
    }

    pub fn is_attack(&self) -> bool {
        self.skill_type == SkillType::Attack
    }

    pub fn is_healing(&self) -> bool {
        self.skill_type == SkillType::Heal
    }

    pub fn is_buff(&self) -> bool {
        self.skill_type == SkillType::Buff
    }

    pub fn has_summon(&self) -> bool {
        self.summon_enemy.is_some()
    }

    pub fn has_status_effects(&self) -> bool {
        !self.status_effects.is_empty()
    }

    pub fn can_cure_status_effects(&self) -> bool {
        !self.cured_status_effects.is_empty()
    }

    pub fn is_enemy_targeted(&self) -> bool {
        matches!(
            self.skill_type,
            SkillType::Attack | SkillType::Debuff | SkillType::Counter
        )
    }

    pub fn is_targeted_individually(&self) -> bool {
        self.area_of_effect.is_targeted_individually()
    }

    pub fn is_equipped(&self) -> bool {
        self.area_of_effect == AreaOfEffect::Equip
    }

    /// Exact port of `SkillLabelContainer.initialize`.
    pub fn format_label(
        &self,
        loc: &Localization,
        full_data: bool,
        include_activation_rate: bool,
    ) -> String {
        let name = loc.tr(&self.skill_name);
        let aoe = loc.tr(self.area_of_effect.localization_key());
        let mut text = if full_data {
            format!("{name}: {aoe}")
        } else {
            format!("{name}, {}", aoe.to_lowercase())
        };

        if !self.is_targeted_individually() {
            text.push_str(&format!(" ({})", self.area_of_effect_size));
        }

        if !full_data {
            return text;
        }

        if include_activation_rate && !self.is_equipped() {
            text.push_str(&format!(", {:.0}%", self.activation_rate * 100.0));
        }

        if self.is_attack() && self.primary_power > 0.0 {
            let weapon = loc
                .tr(self.primary_weapon_type.localization_key())
                .to_lowercase();
            let desc = loc
                .tr("PRIMARY_WEAPON_DAMAGE_DESCRIPTION")
                .replacen("%.1f", &format!("{:.1}", self.primary_power), 1)
                .replacen("%s", &weapon, 1);
            text.push_str(", ");
            text.push_str(&desc);
        } else if self.is_healing() && self.primary_power > 0.0 {
            let heal_desc = loc.tr("HEAL_DESCRIPTION").replacen(
                "%.1f",
                &format!("{:.1}", self.primary_power),
                1,
            );
            let max_desc = loc.tr("MAX_HEAL_DESCRIPTION").to_lowercase().replacen(
                "%d",
                &self.max_heal.to_string(),
                1,
            );
            text.push_str(&format!(", {heal_desc} {max_desc}"));
        }

        if self.secondary_power > 0.0 {
            let weapon = loc
                .tr(self.secondary_weapon_type.localization_key())
                .to_lowercase();
            let desc = loc
                .tr("SECONDARY_WEAPON_DAMAGE_DESCRIPTION")
                .replacen("%.1f", &format!("{:.1}", self.secondary_power), 1)
                .replacen("%s", &weapon, 1);
            text.push(' ');
            text.push_str(&desc);
        }

        if self.absorb_rate > 0.0 {
            let abs_desc = loc.tr("ABSORB_DESCRIPTION").replacen(
                "%.0f%%",
                &format!("{:.0}%", self.absorb_rate * 100.0),
                1,
            );
            let max_desc = loc.tr("MAX_HEAL_DESCRIPTION").to_lowercase().replacen(
                "%d",
                &self.max_heal.to_string(),
                1,
            );
            text.push_str(&format!(", {abs_desc} {max_desc}"));
        }

        if self.has_status_effects() {
            text.push_str(", ");
            if !self.is_equipped() {
                let chance_desc = loc.tr("STATUS_EFFECT_CHANCE_DESCRIPTION").replacen(
                    "%.0f%%",
                    &format!("{:.0}%", self.status_effect_infliction_rate * 100.0),
                    1,
                );
                text.push_str(&chance_desc);
                text.push(' ');
            }
            let parts: Vec<String> = self
                .status_effects
                .iter()
                .map(|se_id| {
                    let def = get_status_effect_def(*se_id);
                    let base = def.format_description(loc, None);
                    if self.is_equipped() {
                        base
                    } else {
                        loc.tr("STATUS_EFFECT_DESCRIPTION")
                            .replacen("%s", &base, 1)
                            .replacen("%d", &def.duration_turns.to_string(), 1)
                    }
                })
                .collect();
            text.push_str(&parts.join(", "));
        }

        text
    }
}

const SKILLS_TOML: &str = include_str!("../../assets/data/skills.toml");

fn default_aoe_size() -> i32 {
    1
}

fn default_activation_rate() -> f32 {
    0.3
}

fn default_primary_weapon_type() -> WeaponType {
    WeaponType::Sword
}

fn default_secondary_weapon_type() -> WeaponType {
    WeaponType::Gun
}

fn default_max_heal() -> i32 {
    700
}

fn default_status_effect_infliction_rate() -> f32 {
    0.3
}

#[derive(Debug, Deserialize)]
struct SkillToml {
    skill_name: String,
    skill_type: SkillType,
    area_of_effect: AreaOfEffect,
    #[serde(default = "default_aoe_size")]
    area_of_effect_size: i32,
    #[serde(default = "default_activation_rate")]
    activation_rate: f32,
    #[serde(default)]
    is_pusher: bool,
    #[serde(default)]
    primary_power: f32,
    #[serde(default = "default_primary_weapon_type")]
    primary_weapon_type: WeaponType,
    #[serde(default)]
    primary_attribute: Attribute,
    #[serde(default)]
    secondary_power: f32,
    #[serde(default = "default_secondary_weapon_type")]
    secondary_weapon_type: WeaponType,
    #[serde(default)]
    secondary_attribute: Attribute,
    #[serde(default)]
    absorb_rate: f32,
    #[serde(default = "default_max_heal")]
    max_heal: i32,
    #[serde(default)]
    status_effects: Vec<StatusEffectId>,
    #[serde(default = "default_status_effect_infliction_rate")]
    status_effect_infliction_rate: f32,
    #[serde(default)]
    cured_status_effects: Vec<StatusEffectType>,
    #[serde(default)]
    effect_kind: SkillEffectKind,
    #[serde(default)]
    is_delayed: bool,
    #[serde(default)]
    summon_enemy: Option<SummonEnemyKind>,
    #[serde(default)]
    is_escape: bool,
}

pub fn parse_skills_toml(content: &str) -> Result<HashMap<SkillId, SkillDef>, String> {
    let raw: HashMap<String, SkillToml> = toml::from_str(content).map_err(|e| e.to_string())?;
    let mut defs = HashMap::new();

    for (key, sk) in raw {
        let Some(id) = SkillId::from_key(&key) else {
            return Err(format!("Unknown skill key in TOML: {key}"));
        };
        defs.insert(
            id,
            SkillDef {
                id,
                skill_name: sk.skill_name,
                skill_type: sk.skill_type,
                area_of_effect: sk.area_of_effect,
                area_of_effect_size: sk.area_of_effect_size,
                activation_rate: sk.activation_rate,
                is_pusher: sk.is_pusher,
                primary_power: sk.primary_power,
                primary_weapon_type: sk.primary_weapon_type,
                primary_attribute: sk.primary_attribute,
                secondary_power: sk.secondary_power,
                secondary_weapon_type: sk.secondary_weapon_type,
                secondary_attribute: sk.secondary_attribute,
                absorb_rate: sk.absorb_rate,
                max_heal: sk.max_heal,
                status_effects: sk.status_effects,
                status_effect_infliction_rate: sk.status_effect_infliction_rate,
                cured_status_effects: sk.cured_status_effects,
                effect_kind: sk.effect_kind,
                is_delayed: sk.is_delayed,
                summon_enemy: sk.summon_enemy,
                is_escape: sk.is_escape,
            },
        );
    }

    for skill_id in SkillId::ALL {
        if !defs.contains_key(&skill_id) {
            return Err(format!("Missing skill definition in TOML: {:?}", skill_id));
        }
    }

    Ok(defs)
}

fn get_all_skill_defs() -> &'static HashMap<SkillId, SkillDef> {
    static DEFS: OnceLock<HashMap<SkillId, SkillDef>> = OnceLock::new();
    DEFS.get_or_init(|| {
        parse_skills_toml(SKILLS_TOML).expect("Failed to parse embedded assets/data/skills.toml")
    })
}

pub fn get_skill_def(id: SkillId) -> &'static SkillDef {
    get_all_skill_defs()
        .get(&id)
        .unwrap_or_else(|| panic!("Missing SkillDef for skill: {:?}", id))
}
