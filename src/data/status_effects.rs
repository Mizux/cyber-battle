use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::localization::Localization;

use super::stats::{Stats, StatsType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum StatusEffectType {
    #[default]
    None,
    Poison,
    Burn,
    Sleep,
    Paralyze,
    Confuse,
    Demoralize,
    Regenerate,
    Buff,
    Debuff,
}

impl StatusEffectType {
    pub const ALL: [StatusEffectType; 10] = [
        StatusEffectType::None,
        StatusEffectType::Poison,
        StatusEffectType::Burn,
        StatusEffectType::Sleep,
        StatusEffectType::Paralyze,
        StatusEffectType::Confuse,
        StatusEffectType::Demoralize,
        StatusEffectType::Regenerate,
        StatusEffectType::Buff,
        StatusEffectType::Debuff,
    ];

    pub fn as_key(self) -> &'static str {
        match self {
            StatusEffectType::None => "NONE",
            StatusEffectType::Poison => "POISON",
            StatusEffectType::Burn => "BURN",
            StatusEffectType::Sleep => "SLEEP",
            StatusEffectType::Paralyze => "PARALYZE",
            StatusEffectType::Confuse => "CONFUSE",
            StatusEffectType::Demoralize => "DEMORALIZE",
            StatusEffectType::Regenerate => "REGENERATE",
            StatusEffectType::Buff => "BUFF",
            StatusEffectType::Debuff => "DEBUFF",
        }
    }

    pub fn has_turn_delay(self) -> bool {
        matches!(
            self,
            StatusEffectType::Poison | StatusEffectType::Burn | StatusEffectType::Regenerate
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatusEffectId {
    Burn,
    Demoralize,
    Paralyze,
    Poison,
    Regenerate,
    Sleep,
    AttackBonus,
    DefenseBonus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusEffectIcon {
    None,
    UiAtlas { x: u32, y: u32, w: u32, h: u32 },
    Texture(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusParticleKind {
    None,
    Burn,
    Poison,
    Paralyze,
    Regenerate,
    Sleep,
}

#[derive(Debug, Clone, Copy)]
pub struct StatusEffectDef {
    pub id: StatusEffectId,
    pub status_effect_type: StatusEffectType,
    pub duration_turns: i32,
    pub icon: StatusEffectIcon,
    pub particles: StatusParticleKind,
    // StatsModifier fields
    pub modified_stat: StatsType,
    pub modified_stat_percentage: f32,
    pub modified_status_effect: StatusEffectType,
    pub modified_status_effect_vulnerability: f32,
}

impl StatusEffectDef {
    pub fn is_buff(&self) -> bool {
        let base_buff = matches!(
            self.status_effect_type,
            StatusEffectType::Buff | StatusEffectType::Regenerate
        );
        if self.modified_stat != StatsType::None
            || self.modified_status_effect != StatusEffectType::None
        {
            base_buff
                && (self.modified_stat_percentage > 0.0
                    || self.modified_status_effect_vulnerability < 0.0)
        } else {
            base_buff
        }
    }

    pub fn format_description(&self, loc: &Localization, remaining_turns: Option<i32>) -> String {
        let mut s = if self.modified_stat != StatsType::None
            || self.modified_status_effect != StatusEffectType::None
        {
            let mut out = String::new();
            if self.modified_stat != StatsType::None {
                out.push_str(&format!(
                    "{} {:+.0}%",
                    loc.tr(self.modified_stat.localization_key()),
                    100.0 * self.modified_stat_percentage
                ));
                if self.modified_status_effect != StatusEffectType::None {
                    out.push_str(", ");
                }
            }
            if self.modified_status_effect != StatusEffectType::None {
                let tmpl = loc.tr("STATUS_EFFECT_RESISTANCE");
                let pct = format!("{:+.0}%", 100.0 * self.modified_status_effect_vulnerability);
                let eff = loc.tr(self.modified_status_effect.as_key());
                out.push_str(
                    &tmpl
                        .replacen("%+.0f%%", &pct, 1)
                        .replacen("%s", eff, 1),
                );
            }
            out
        } else {
            loc.tr(self.status_effect_type.as_key()).to_string()
        };

        if let Some(turns) = remaining_turns {
            let tmpl = loc.tr("TURNS_LEFT");
            let turns_str = tmpl.replacen("%d", &turns.to_string(), 1);
            s.push_str(", ");
            s.push_str(&turns_str);
        }
        s
    }
}

pub fn get_status_effect_def(id: StatusEffectId) -> &'static StatusEffectDef {
    match id {
        StatusEffectId::Burn => &BURN,
        StatusEffectId::Demoralize => &DEMORALIZE,
        StatusEffectId::Paralyze => &PARALYZE,
        StatusEffectId::Poison => &POISON,
        StatusEffectId::Regenerate => &REGENERATE,
        StatusEffectId::Sleep => &SLEEP,
        StatusEffectId::AttackBonus => &ATTACK_BONUS,
        StatusEffectId::DefenseBonus => &DEFENSE_BONUS,
    }
}

pub const BURN: StatusEffectDef = StatusEffectDef {
    id: StatusEffectId::Burn,
    status_effect_type: StatusEffectType::Burn,
    duration_turns: 3,
    icon: StatusEffectIcon::Texture("ui/icon_burn.png"),
    particles: StatusParticleKind::Burn,
    modified_stat: StatsType::None,
    modified_stat_percentage: 0.0,
    modified_status_effect: StatusEffectType::None,
    modified_status_effect_vulnerability: 0.0,
};

pub const DEMORALIZE: StatusEffectDef = StatusEffectDef {
    id: StatusEffectId::Demoralize,
    status_effect_type: StatusEffectType::Demoralize,
    duration_turns: 3,
    icon: StatusEffectIcon::None,
    particles: StatusParticleKind::Sleep,
    modified_stat: StatsType::None,
    modified_stat_percentage: 0.0,
    modified_status_effect: StatusEffectType::None,
    modified_status_effect_vulnerability: 0.0,
};

pub const PARALYZE: StatusEffectDef = StatusEffectDef {
    id: StatusEffectId::Paralyze,
    status_effect_type: StatusEffectType::Paralyze,
    duration_turns: 3,
    icon: StatusEffectIcon::UiAtlas {
        x: 128,
        y: 128,
        w: 64,
        h: 64,
    },
    particles: StatusParticleKind::Paralyze,
    modified_stat: StatsType::None,
    modified_stat_percentage: 0.0,
    modified_status_effect: StatusEffectType::None,
    modified_status_effect_vulnerability: 0.0,
};

pub const POISON: StatusEffectDef = StatusEffectDef {
    id: StatusEffectId::Poison,
    status_effect_type: StatusEffectType::Poison,
    duration_turns: 3,
    icon: StatusEffectIcon::UiAtlas {
        x: 64,
        y: 128,
        w: 64,
        h: 64,
    },
    particles: StatusParticleKind::Poison,
    modified_stat: StatsType::None,
    modified_stat_percentage: 0.0,
    modified_status_effect: StatusEffectType::None,
    modified_status_effect_vulnerability: 0.0,
};

pub const REGENERATE: StatusEffectDef = StatusEffectDef {
    id: StatusEffectId::Regenerate,
    status_effect_type: StatusEffectType::Regenerate,
    duration_turns: 3,
    icon: StatusEffectIcon::UiAtlas {
        x: 0,
        y: 128,
        w: 64,
        h: 64,
    },
    particles: StatusParticleKind::Regenerate,
    modified_stat: StatsType::None,
    modified_stat_percentage: 0.0,
    modified_status_effect: StatusEffectType::None,
    modified_status_effect_vulnerability: 0.0,
};

pub const SLEEP: StatusEffectDef = StatusEffectDef {
    id: StatusEffectId::Sleep,
    status_effect_type: StatusEffectType::Sleep,
    duration_turns: 3,
    icon: StatusEffectIcon::Texture("ui/icon_letter_z.png"),
    particles: StatusParticleKind::Sleep,
    modified_stat: StatsType::None,
    modified_stat_percentage: 0.0,
    modified_status_effect: StatusEffectType::None,
    modified_status_effect_vulnerability: 0.0,
};

pub const ATTACK_BONUS: StatusEffectDef = StatusEffectDef {
    id: StatusEffectId::AttackBonus,
    status_effect_type: StatusEffectType::Buff,
    duration_turns: 3,
    icon: StatusEffectIcon::UiAtlas {
        x: 128,
        y: 64,
        w: 64,
        h: 64,
    },
    particles: StatusParticleKind::None,
    modified_stat: StatsType::Attack,
    modified_stat_percentage: 0.2,
    modified_status_effect: StatusEffectType::None,
    modified_status_effect_vulnerability: 0.0,
};

pub const DEFENSE_BONUS: StatusEffectDef = StatusEffectDef {
    id: StatusEffectId::DefenseBonus,
    status_effect_type: StatusEffectType::Buff,
    duration_turns: 3,
    icon: StatusEffectIcon::UiAtlas {
        x: 0,
        y: 64,
        w: 64,
        h: 64,
    },
    particles: StatusParticleKind::None,
    modified_stat: StatsType::Defense,
    modified_stat_percentage: 0.2,
    modified_status_effect: StatusEffectType::None,
    modified_status_effect_vulnerability: 0.0,
};

#[derive(Debug, Clone)]
pub struct ActiveStatusEffect {
    pub id: StatusEffectId,
    pub base_damage: i32,
    pub turn_count: i32,
    pub is_equipped: bool,
}

impl ActiveStatusEffect {
    pub fn new(id: StatusEffectId, inflicting_stats: &Stats, is_equipped: bool) -> Self {
        let base_damage = match id {
            StatusEffectId::Poison | StatusEffectId::Burn => {
                (inflicting_stats.spiritual_attack as f32 * 1.5) as i32
            }
            StatusEffectId::Regenerate => -((inflicting_stats.spiritual_attack as f32 * 1.5) as i32),
            _ => 0,
        };
        let def = get_status_effect_def(id);
        Self {
            id,
            base_damage,
            turn_count: def.duration_turns,
            is_equipped,
        }
    }

    pub fn def(&self) -> &'static StatusEffectDef {
        get_status_effect_def(self.id)
    }

    pub fn status_effect_type(&self) -> StatusEffectType {
        self.def().status_effect_type
    }

    pub fn modify_stats(&self, base_stats: &Stats, modified_stats: &mut Stats) {
        let def = self.def();
        match self.id {
            StatusEffectId::Demoralize => {
                modified_stats.attack = 0;
                modified_stats.skill_activation_rate_modifier = -1.0;
            }
            _ => {
                match def.modified_stat {
                    StatsType::Attack => {
                        modified_stats.attack +=
                            (base_stats.attack as f32 * def.modified_stat_percentage) as i32;
                    }
                    StatsType::Defense => {
                        modified_stats.defense +=
                            (base_stats.defense as f32 * def.modified_stat_percentage) as i32;
                    }
                    StatsType::SpiritualAttack => {
                        modified_stats.spiritual_attack +=
                            (base_stats.spiritual_attack as f32 * def.modified_stat_percentage)
                                as i32;
                    }
                    StatsType::SpiritualDefense => {
                        modified_stats.spiritual_defense +=
                            (base_stats.spiritual_defense as f32 * def.modified_stat_percentage)
                                as i32;
                    }
                    StatsType::SkillActivationRateModifier => {
                        modified_stats.skill_activation_rate_modifier +=
                            def.modified_stat_percentage;
                    }
                    StatsType::StatusEffectVulnerability => {
                        let vul = modified_stats.get_vulnerability(def.modified_status_effect);
                        if vul.abs() > f32::EPSILON {
                            modified_stats.status_ailment_vulnerabilities.insert(
                                def.modified_status_effect,
                                vul + def.modified_status_effect_vulnerability,
                            );
                        }
                    }
                    StatsType::None => {}
                }
            }
        }
    }

    pub fn calculate_damage(&self, rng: &mut impl Rng) -> i32 {
        match self.id {
            StatusEffectId::Poison | StatusEffectId::Burn | StatusEffectId::Regenerate => {
                let factor: f32 = rng.random_range(0.9..=1.1);
                (self.base_damage as f32 * factor) as i32
            }
            _ => 0,
        }
    }

    pub fn tick(&mut self) {
        if self.is_equipped {
            return;
        }
        self.turn_count -= 1;
    }

    pub fn is_done(&self) -> bool {
        self.turn_count <= 0 && !self.is_equipped
    }

    pub fn description(&self, loc: &Localization) -> String {
        let turns = if self.is_equipped {
            None
        } else {
            Some(self.turn_count)
        };
        self.def().format_description(loc, turns)
    }
}
