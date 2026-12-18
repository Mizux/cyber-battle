use super::enums::{AreaOfEffect, Attribute, SkillType, StatusEffectType, WeaponType};
use super::status_effects::{get_status_effect_def, StatusEffectId};
use crate::localization::Localization;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillEffectKind {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummonEnemyKind {
    HaniwaOrbling,
}

#[derive(Debug, Clone, Copy)]
pub struct SkillDef {
    pub id: SkillId,
    pub skill_name: &'static str,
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
    pub status_effects: &'static [StatusEffectId],
    pub status_effect_infliction_rate: f32,
    pub cured_status_effects: &'static [StatusEffectType],
    pub effect_kind: SkillEffectKind,
    pub is_delayed: bool,
    pub summon_enemy: Option<SummonEnemyKind>,
    pub is_escape: bool,
}

impl SkillDef {
    pub fn is_physical(&self) -> bool {
        self.primary_weapon_type != WeaponType::Staff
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
        let name = loc.tr(self.skill_name);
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
            let weapon = loc.tr(self.primary_weapon_type.localization_key()).to_lowercase();
            let desc = loc
                .tr("PRIMARY_WEAPON_DAMAGE_DESCRIPTION")
                .replacen("%.1f", &format!("{:.1}", self.primary_power), 1)
                .replacen("%s", &weapon, 1);
            text.push_str(", ");
            text.push_str(&desc);
        } else if self.is_healing() && self.primary_power > 0.0 {
            let heal_desc = loc
                .tr("HEAL_DESCRIPTION")
                .replacen("%.1f", &format!("{:.1}", self.primary_power), 1);
            let max_desc = loc
                .tr("MAX_HEAL_DESCRIPTION")
                .to_lowercase()
                .replacen("%d", &self.max_heal.to_string(), 1);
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
            let abs_desc = loc
                .tr("ABSORB_DESCRIPTION")
                .replacen("%.0f%%", &format!("{:.0}%", self.absorb_rate * 100.0), 1);
            let max_desc = loc
                .tr("MAX_HEAL_DESCRIPTION")
                .to_lowercase()
                .replacen("%d", &self.max_heal.to_string(), 1);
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

pub fn get_skill_def(id: SkillId) -> &'static SkillDef {
    match id {
        SkillId::Antidote => &SKILL_ANTIDOTE,
        SkillId::Chomp => &SKILL_CHOMP,
        SkillId::CircleSlash => &SKILL_CIRCLE_SLASH,
        SkillId::Escape => &SKILL_ESCAPE,
        SkillId::Heal => &SKILL_HEAL,
        SkillId::HealChain => &SKILL_HEAL_CHAIN,
        SkillId::HealingAura => &SKILL_HEALING_AURA,
        SkillId::Morale => &SKILL_MORALE,
        SkillId::PassiveAttackBuff => &SKILL_PASSIVE_ATTACK_BUFF,
        SkillId::PoisonedDagger => &SKILL_POISONED_DAGGER,
        SkillId::Punch => &SKILL_PUNCH,
        SkillId::PushingSlash => &SKILL_PUSHING_SLASH,
        SkillId::QuickShot => &SKILL_QUICK_SHOT,
        SkillId::Regenerate => &SKILL_REGENERATE,
        SkillId::Shoot => &SKILL_SHOOT,
        SkillId::Sleep => &SKILL_SLEEP,
        SkillId::Summon => &SKILL_SUMMON,
        SkillId::SweepRow => &SKILL_SWEEP_ROW,
        SkillId::TailSweep => &SKILL_TAIL_SWEEP,
        SkillId::VerticalStab => &SKILL_VERTICAL_STAB,
        SkillId::WideBite => &SKILL_WIDE_BITE,
    }
}

pub const SKILL_ANTIDOTE: SkillDef = SkillDef {
    id: SkillId::Antidote,
    skill_name: "ANTIDOTE",
    skill_type: SkillType::CureAilment,
    area_of_effect: AreaOfEffect::Chain,
    area_of_effect_size: 1,
    activation_rate: 1.0,
    is_pusher: false,
    primary_power: 1.0,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[StatusEffectType::Poison],
    effect_kind: SkillEffectKind::AntidoteMissile,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_CHOMP: SkillDef = SkillDef {
    id: SkillId::Chomp,
    skill_name: "CHOMP",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::Pincer,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.5,
    primary_weapon_type: WeaponType::Spear,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.6,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::Chomp,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_CIRCLE_SLASH: SkillDef = SkillDef {
    id: SkillId::CircleSlash,
    skill_name: "CIRCLE_SLASH",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::AreaX,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.5,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::SimpleHit,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_ESCAPE: SkillDef = SkillDef {
    id: SkillId::Escape,
    skill_name: "ESCAPE",
    skill_type: SkillType::Heal,
    area_of_effect: AreaOfEffect::SelfOnly,
    area_of_effect_size: 1,
    activation_rate: 1.0,
    is_pusher: false,
    primary_power: 0.0,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 0,
    status_effects: &[],
    status_effect_infliction_rate: 0.0,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::EmptyStatic,
    is_delayed: false,
    summon_enemy: None,
    is_escape: true,
};

pub const SKILL_HEAL: SkillDef = SkillDef {
    id: SkillId::Heal,
    skill_name: "HEAL",
    skill_type: SkillType::Heal,
    area_of_effect: AreaOfEffect::Chain,
    area_of_effect_size: 3,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.0,
    primary_weapon_type: WeaponType::Staff,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::HealMissile,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_HEAL_CHAIN: SkillDef = SkillDef {
    id: SkillId::HealChain,
    skill_name: "HEAL",
    skill_type: SkillType::Heal,
    area_of_effect: AreaOfEffect::Chain,
    area_of_effect_size: 1,
    activation_rate: 0.7,
    is_pusher: false,
    primary_power: 2.5,
    primary_weapon_type: WeaponType::Staff,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::HealMissile,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_HEALING_AURA: SkillDef = SkillDef {
    id: SkillId::HealingAura,
    skill_name: "HEALING_AURA",
    skill_type: SkillType::Heal,
    area_of_effect: AreaOfEffect::AreaX,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.0,
    primary_weapon_type: WeaponType::Staff,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::HealMissile,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_MORALE: SkillDef = SkillDef {
    id: SkillId::Morale,
    skill_name: "MORALE",
    skill_type: SkillType::Buff,
    area_of_effect: AreaOfEffect::AreaX,
    area_of_effect_size: 1,
    activation_rate: 1.0,
    is_pusher: false,
    primary_power: 1.0,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[StatusEffectId::AttackBonus, StatusEffectId::DefenseBonus],
    status_effect_infliction_rate: 1.0,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::AntidoteMissile,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_PASSIVE_ATTACK_BUFF: SkillDef = SkillDef {
    id: SkillId::PassiveAttackBuff,
    skill_name: "ATTACK_BUFF",
    skill_type: SkillType::Buff,
    area_of_effect: AreaOfEffect::Equip,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.0,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[StatusEffectId::AttackBonus],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::None,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_POISONED_DAGGER: SkillDef = SkillDef {
    id: SkillId::PoisonedDagger,
    skill_name: "POISONED_DAGGER",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::Pincer,
    area_of_effect_size: 1,
    activation_rate: 1.0,
    is_pusher: false,
    primary_power: 0.5,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[StatusEffectId::Poison],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::SimpleHit,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_PUNCH: SkillDef = SkillDef {
    id: SkillId::Punch,
    skill_name: "PUNCH",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::Pincer,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.5,
    primary_weapon_type: WeaponType::Gun,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::SimpleHit,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_PUSHING_SLASH: SkillDef = SkillDef {
    id: SkillId::PushingSlash,
    skill_name: "SLASH",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::HorizontalX,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: true,
    primary_power: 1.5,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::SimpleHit,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_QUICK_SHOT: SkillDef = SkillDef {
    id: SkillId::QuickShot,
    skill_name: "QUICK_SHOT",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::CrossX,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.5,
    primary_weapon_type: WeaponType::Gun,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::Shooting,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_REGENERATE: SkillDef = SkillDef {
    id: SkillId::Regenerate,
    skill_name: "REGENERATE",
    skill_type: SkillType::Heal,
    area_of_effect: AreaOfEffect::Chain,
    area_of_effect_size: 1,
    activation_rate: 1.0,
    is_pusher: false,
    primary_power: 0.0,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[StatusEffectId::Regenerate],
    status_effect_infliction_rate: 1.0,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::HealMissile,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_SHOOT: SkillDef = SkillDef {
    id: SkillId::Shoot,
    skill_name: "SHOOT",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::Pincer,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.5,
    primary_weapon_type: WeaponType::Gun,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::Shooting,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_SLEEP: SkillDef = SkillDef {
    id: SkillId::Sleep,
    skill_name: "SLEEP",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::AreaX,
    area_of_effect_size: 1,
    activation_rate: 1.0,
    is_pusher: false,
    primary_power: 3.0,
    primary_weapon_type: WeaponType::Staff,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[StatusEffectId::Sleep],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::SimpleHit,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_SUMMON: SkillDef = SkillDef {
    id: SkillId::Summon,
    skill_name: "SUMMON",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::Random,
    area_of_effect_size: 3,
    activation_rate: 1.0,
    is_pusher: false,
    primary_power: 0.0,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::HealMissile,
    is_delayed: false,
    summon_enemy: Some(SummonEnemyKind::HaniwaOrbling),
    is_escape: false,
};

pub const SKILL_SWEEP_ROW: SkillDef = SkillDef {
    id: SkillId::SweepRow,
    skill_name: "SWEEP",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::RowsX,
    area_of_effect_size: 1,
    activation_rate: 0.3,
    is_pusher: true,
    primary_power: 1.0,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::Sweep,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_TAIL_SWEEP: SkillDef = SkillDef {
    id: SkillId::TailSweep,
    skill_name: "TAIL_SWEEP",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::HorizontalX,
    area_of_effect_size: 2,
    activation_rate: 0.5,
    is_pusher: false,
    primary_power: 2.5,
    primary_weapon_type: WeaponType::Sword,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::Sweep,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_VERTICAL_STAB: SkillDef = SkillDef {
    id: SkillId::VerticalStab,
    skill_name: "VERTICAL_STAB",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::VerticalX,
    area_of_effect_size: 3,
    activation_rate: 0.3,
    is_pusher: true,
    primary_power: 1.0,
    primary_weapon_type: WeaponType::Spear,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::Sweep,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};

pub const SKILL_WIDE_BITE: SkillDef = SkillDef {
    id: SkillId::WideBite,
    skill_name: "WIDE_BITE",
    skill_type: SkillType::Attack,
    area_of_effect: AreaOfEffect::VerticalX,
    area_of_effect_size: 2,
    activation_rate: 0.3,
    is_pusher: false,
    primary_power: 1.5,
    primary_weapon_type: WeaponType::Spear,
    primary_attribute: Attribute::None,
    secondary_power: 0.0,
    secondary_weapon_type: WeaponType::Gun,
    secondary_attribute: Attribute::None,
    absorb_rate: 0.0,
    max_heal: 700,
    status_effects: &[],
    status_effect_infliction_rate: 0.3,
    cured_status_effects: &[],
    effect_kind: SkillEffectKind::SimpleSpear,
    is_delayed: false,
    summon_enemy: None,
    is_escape: false,
};
