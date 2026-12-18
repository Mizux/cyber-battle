use serde::{Deserialize, Serialize};

use super::skills::SkillId;
use super::stats::*;

pub const UNLOCK_SKILL_LEVEL_MULTIPLE: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JobId {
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

#[derive(Debug, Clone, Copy)]
pub struct JobDef {
    pub id: JobId,
    pub job_name: &'static str,
    pub stats: &'static StatsTemplate,
    pub skills: &'static [SkillId],
    pub portrait: &'static str,
    pub full_portrait: &'static str,
}

impl JobDef {
    pub fn unlocked_skills(&self, level: i32) -> &'static [SkillId] {
        let count = (level / UNLOCK_SKILL_LEVEL_MULTIPLE).max(0) as usize;
        let clamped = count.min(self.skills.len());
        &self.skills[..clamped]
    }
}

pub fn get_job_def(id: JobId) -> &'static JobDef {
    match id {
        JobId::EagleSpirit => &JOB_EAGLE_SPIRIT,
        JobId::OtterSpirit => &JOB_OTTER_SPIRIT,
        JobId::Saki => &JOB_SAKI,
        JobId::WolfSpirit => &JOB_WOLF_SPIRIT,
        JobId::Yachie => &JOB_YACHIE,
        JobId::Yuuma => &JOB_YUUMA,
        JobId::Dracorin => &JOB_DRACORIN,
        JobId::HaniwaOrbling => &JOB_HANIWA_ORBLING,
        JobId::TrainingBoss => &JOB_TRAINING_BOSS,
        JobId::TrainingOrbling => &JOB_TRAINING_ORBLING,
    }
}

pub const JOB_EAGLE_SPIRIT: JobDef = JobDef {
    id: JobId::EagleSpirit,
    job_name: "EAGLE_SPIRIT",
    stats: &EAGLE_SPIRIT_STATS,
    skills: &[SkillId::CircleSlash],
    portrait: "player/eagle_1.png",
    full_portrait: "player/eagle_1_full.png",
};

pub const JOB_OTTER_SPIRIT: JobDef = JobDef {
    id: JobId::OtterSpirit,
    job_name: "OTTER_SPIRIT",
    stats: &OTTER_SPIRIT_STATS,
    skills: &[SkillId::HealChain],
    portrait: "player/otter_1.png",
    full_portrait: "player/otter_1_full.png",
};

pub const JOB_SAKI: JobDef = JobDef {
    id: JobId::Saki,
    job_name: "SAKI",
    stats: &SAKI_STATS,
    skills: &[SkillId::Shoot],
    portrait: "player/saki.png",
    full_portrait: "player/saki_full.png",
};

pub const JOB_WOLF_SPIRIT: JobDef = JobDef {
    id: JobId::WolfSpirit,
    job_name: "WOLF_SPIRIT",
    stats: &WOLF_SPIRIT_STATS,
    skills: &[SkillId::WideBite],
    portrait: "player/wolf_1.png",
    full_portrait: "player/wolf_1_full.png",
};

pub const JOB_YACHIE: JobDef = JobDef {
    id: JobId::Yachie,
    job_name: "YACHIE",
    stats: &YACHIE_STATS,
    skills: &[SkillId::TailSweep],
    portrait: "player/yachie.png",
    full_portrait: "player/yachie_full.png",
};

pub const JOB_YUUMA: JobDef = JobDef {
    id: JobId::Yuuma,
    job_name: "YUUMA",
    stats: &YUUMA_STATS,
    skills: &[SkillId::Chomp],
    portrait: "player/yuuma.png",
    full_portrait: "player/yuuma_full.png",
};

pub const JOB_DRACORIN: JobDef = JobDef {
    id: JobId::Dracorin,
    job_name: "DRACORIN",
    stats: &DRACORIN_STATS,
    skills: &[],
    portrait: "enemies/orbling_dracorin.png",
    full_portrait: "enemies/orbling_dracorin_full.png",
};

pub const JOB_HANIWA_ORBLING: JobDef = JobDef {
    id: JobId::HaniwaOrbling,
    job_name: "HANIWA_ORBLING",
    stats: &HANIWA_ORBLING_STATS,
    skills: &[],
    portrait: "enemies/orbling_haniwa.png",
    full_portrait: "enemies/orbling_haniwa_full.png",
};

pub const JOB_TRAINING_BOSS: JobDef = JobDef {
    id: JobId::TrainingBoss,
    job_name: "TRAINING_BOSS",
    stats: &TRAINING_BOSS_STATS,
    skills: &[],
    portrait: "enemies/big_mayumi.png",
    full_portrait: "enemies/big_mayumi.png",
};

pub const JOB_TRAINING_ORBLING: JobDef = JobDef {
    id: JobId::TrainingOrbling,
    job_name: "TRAINING_ORBLING",
    stats: &TRAINING_ORBLING_STATS,
    skills: &[],
    portrait: "enemies/orbling_haniwa.png",
    full_portrait: "enemies/orbling_haniwa_full.png",
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnedJob {
    pub job_id: JobId,
    pub level: i32,
}

impl OwnedJob {
    pub fn new(job_id: JobId, level: i32) -> Self {
        Self { job_id, level }
    }

    pub fn def(&self) -> &'static JobDef {
        get_job_def(self.job_id)
    }

    pub fn compute_stats(&self) -> Stats {
        Stats::from_template(self.def().stats, self.level)
    }
}
