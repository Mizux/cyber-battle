use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AiPreference {
    #[default]
    DealDamage,
    AffectUnits,
    KillUnits,
    Random,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum MovementPreference {
    HugEnemies,
    HugAllies,
    OrbitEnemies,
    OrbitAllies,
    Flee,
    #[default]
    Random,
    Border,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AiMode {
    #[default]
    WeightBased,
    OrderBased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AiBehavior {
    #[default]
    Move,
    UseSkill,
    Pincer,
    Wait,
    Escape,
}
