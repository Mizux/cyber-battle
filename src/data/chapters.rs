use bevy::prelude::IVec2;
use serde::{Deserialize, Serialize};

use super::enums::{AiBehavior, AiMode, AiPreference, MovementPreference, UnitSize};
use super::jobs::JobId;
use super::skills::SkillId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ChapterId {
    #[default]
    Tutorial,
    GreavesOfClay,
}

impl ChapterId {
    pub const ALL: [ChapterId; 2] = [ChapterId::Tutorial, ChapterId::GreavesOfClay];

    pub fn title_key(self) -> &'static str {
        match self {
            ChapterId::Tutorial => "TUTORIAL",
            ChapterId::GreavesOfClay => "GREAVES_OF_CLAY",
        }
    }

    pub fn from_title_key(key: &str) -> Option<Self> {
        match key {
            "TUTORIAL" => Some(ChapterId::Tutorial),
            "GREAVES_OF_CLAY" => Some(ChapterId::GreavesOfClay),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BattleInfo {
    pub sword_enemy_count: usize,
    pub gun_enemy_count: usize,
    pub spear_enemy_count: usize,
    pub staff_enemy_count: usize,
    pub phases_count: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct AiConditionSpec {
    pub max_hp_percentage: f32,
    pub minimum_hp_percentage: f32,
    pub is_one_shot: bool,
    pub can_check_turn_counter: bool,
    pub turn_offset: i32,
    pub turn_steps: i32,
    pub max_uses: i32,
}

impl Default for AiConditionSpec {
    fn default() -> Self {
        Self {
            max_hp_percentage: 1.0,
            minimum_hp_percentage: 0.0,
            is_one_shot: false,
            can_check_turn_counter: true,
            turn_offset: 1,
            turn_steps: 1,
            max_uses: -1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AiActionSpec {
    pub behavior: AiBehavior,
    pub skill: Option<SkillId>,
    pub preference: AiPreference,
    pub movement_preference: MovementPreference,
    pub target_cell: Option<IVec2>,
    pub can_move_when_using_skill: bool,
    pub weight: i32,
    pub can_ignore_weights: bool,
    pub conditions: Vec<AiConditionSpec>,
}

impl Default for AiActionSpec {
    fn default() -> Self {
        Self {
            behavior: AiBehavior::Move,
            skill: None,
            preference: AiPreference::DealDamage,
            movement_preference: MovementPreference::Random,
            target_cell: None,
            can_move_when_using_skill: true,
            weight: 1,
            can_ignore_weights: false,
            conditions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AiControllerSpec {
    pub mode: AiMode,
    pub max_turn_counter: i32,
    pub chance_to_select_random_top_result: f32,
    pub chance_to_move_after_using_skill: f32,
    pub max_number_of_random_top_results: usize,
    pub actions: Vec<AiActionSpec>,
}

impl Default for AiControllerSpec {
    fn default() -> Self {
        Self {
            mode: AiMode::WeightBased,
            max_turn_counter: -1,
            chance_to_select_random_top_result: 0.4,
            chance_to_move_after_using_skill: 0.2,
            max_number_of_random_top_results: 3,
            actions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyArchetype {
    HaniwaOrbling,
    Dracorin,
    TrainingOrbling,
    TrainingOrblingMoving,
    TestBoss,
    Fleer,
}

impl EnemyArchetype {
    pub fn job_id(self) -> JobId {
        match self {
            EnemyArchetype::HaniwaOrbling => JobId::HaniwaOrbling,
            EnemyArchetype::Dracorin => JobId::Dracorin,
            EnemyArchetype::TrainingOrbling | EnemyArchetype::TrainingOrblingMoving => {
                JobId::TrainingOrbling
            }
            EnemyArchetype::TestBoss => JobId::TrainingBoss,
            EnemyArchetype::Fleer => JobId::TrainingOrbling,
        }
    }

    pub fn size(self) -> UnitSize {
        match self {
            EnemyArchetype::TestBoss => UnitSize::Double2x2,
            _ => UnitSize::Single1x1,
        }
    }

    pub fn default_level(self) -> i32 {
        match self {
            EnemyArchetype::TrainingOrbling | EnemyArchetype::TrainingOrblingMoving => 5,
            _ => 10,
        }
    }

    pub fn ai_spec(self) -> AiControllerSpec {
        match self {
            EnemyArchetype::HaniwaOrbling => AiControllerSpec {
                chance_to_move_after_using_skill: 0.0,
                actions: vec![
                    AiActionSpec {
                        behavior: AiBehavior::UseSkill,
                        skill: Some(SkillId::PushingSlash),
                        preference: AiPreference::DealDamage,
                        can_move_when_using_skill: true,
                        weight: 1,
                        conditions: vec![AiConditionSpec::default()],
                        ..Default::default()
                    },
                    AiActionSpec {
                        behavior: AiBehavior::Pincer,
                        movement_preference: MovementPreference::Random,
                        weight: 3,
                        conditions: vec![AiConditionSpec::default()],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            EnemyArchetype::Dracorin => AiControllerSpec {
                chance_to_move_after_using_skill: 0.0,
                actions: vec![
                    AiActionSpec {
                        behavior: AiBehavior::UseSkill,
                        skill: Some(SkillId::VerticalStab),
                        preference: AiPreference::AffectUnits,
                        can_move_when_using_skill: true,
                        weight: 1,
                        conditions: vec![AiConditionSpec::default()],
                        ..Default::default()
                    },
                    AiActionSpec {
                        behavior: AiBehavior::Pincer,
                        movement_preference: MovementPreference::Random,
                        weight: 2,
                        conditions: vec![AiConditionSpec {
                            turn_offset: 1,
                            turn_steps: 2,
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            EnemyArchetype::TrainingOrbling => AiControllerSpec {
                actions: vec![AiActionSpec {
                    behavior: AiBehavior::Wait,
                    weight: 1,
                    ..Default::default()
                }],
                ..Default::default()
            },
            EnemyArchetype::TrainingOrblingMoving => AiControllerSpec {
                actions: vec![AiActionSpec {
                    behavior: AiBehavior::Move,
                    preference: AiPreference::Random,
                    movement_preference: MovementPreference::Random,
                    weight: 1,
                    ..Default::default()
                }],
                ..Default::default()
            },
            EnemyArchetype::TestBoss => AiControllerSpec {
                actions: vec![
                    AiActionSpec {
                        behavior: AiBehavior::UseSkill,
                        skill: Some(SkillId::PushingSlash),
                        preference: AiPreference::DealDamage,
                        can_move_when_using_skill: true,
                        weight: 3,
                        conditions: vec![AiConditionSpec::default()],
                        ..Default::default()
                    },
                    AiActionSpec {
                        behavior: AiBehavior::UseSkill,
                        skill: Some(SkillId::Sleep),
                        preference: AiPreference::AffectUnits,
                        can_move_when_using_skill: false,
                        weight: 2,
                        conditions: vec![AiConditionSpec {
                            turn_offset: 1,
                            turn_steps: 2,
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    AiActionSpec {
                        behavior: AiBehavior::Move,
                        movement_preference: MovementPreference::HugEnemies,
                        can_move_when_using_skill: false,
                        weight: 2,
                        conditions: vec![AiConditionSpec {
                            turn_offset: 1,
                            turn_steps: 3,
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    AiActionSpec {
                        behavior: AiBehavior::UseSkill,
                        skill: Some(SkillId::Summon),
                        preference: AiPreference::DealDamage,
                        can_move_when_using_skill: false,
                        weight: 3,
                        conditions: vec![AiConditionSpec {
                            max_uses: 2,
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            EnemyArchetype::Fleer => AiControllerSpec {
                actions: vec![AiActionSpec {
                    behavior: AiBehavior::Escape,
                    weight: 1,
                    ..Default::default()
                }],
                ..Default::default()
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct EnemySpawnSpec {
    pub archetype: EnemyArchetype,
    pub cell: IVec2,
    pub turn_counter: i32,
    pub level: i32,
}

impl EnemySpawnSpec {
    pub fn new(archetype: EnemyArchetype, x: i32, y: i32, turn_counter: i32) -> Self {
        Self {
            archetype,
            cell: IVec2::new(x, y),
            turn_counter,
            level: archetype.default_level(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BattleDef {
    pub chapter_id: ChapterId,
    pub player_units_count: usize,
    pub fixed_player_units_level: i32,
    pub player_spawn_cells: Vec<IVec2>,
    pub phases: Vec<Vec<EnemySpawnSpec>>,
    pub is_tutorial: bool,
    pub has_post_battle_cutscene: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ChapterDef {
    pub id: ChapterId,
    pub title_key: &'static str,
    pub battle_info: BattleInfo,
}

pub fn get_chapter_def(id: ChapterId) -> ChapterDef {
    match id {
        ChapterId::Tutorial => ChapterDef {
            id: ChapterId::Tutorial,
            title_key: "TUTORIAL",
            battle_info: BattleInfo {
                sword_enemy_count: 10,
                gun_enemy_count: 0,
                spear_enemy_count: 0,
                staff_enemy_count: 0,
                phases_count: 5,
            },
        },
        ChapterId::GreavesOfClay => ChapterDef {
            id: ChapterId::GreavesOfClay,
            title_key: "GREAVES_OF_CLAY",
            battle_info: BattleInfo {
                sword_enemy_count: 12,
                gun_enemy_count: 0,
                spear_enemy_count: 7,
                staff_enemy_count: 0,
                phases_count: 5,
            },
        },
    }
}

pub fn get_battle_def(id: ChapterId) -> BattleDef {
    match id {
        ChapterId::Tutorial => BattleDef {
            chapter_id: ChapterId::Tutorial,
            player_units_count: 3,
            fixed_player_units_level: 5,
            player_spawn_cells: vec![IVec2::new(2, 5), IVec2::new(2, 1), IVec2::new(4, 4)],
            phases: vec![
                // Phase 1
                vec![EnemySpawnSpec::new(EnemyArchetype::TrainingOrbling, 2, 3, 1)],
                // Phase 2
                vec![
                    EnemySpawnSpec::new(EnemyArchetype::TrainingOrbling, 4, 5, 1),
                    EnemySpawnSpec::new(EnemyArchetype::TrainingOrbling, 3, 5, 1),
                ],
                // Phase 3
                vec![EnemySpawnSpec::new(EnemyArchetype::TrainingOrbling, 0, 0, 1)],
                // Phase 4
                vec![
                    EnemySpawnSpec::new(EnemyArchetype::TrainingOrbling, 4, 6, 1),
                    EnemySpawnSpec::new(EnemyArchetype::TrainingOrbling, 0, 7, 1),
                    EnemySpawnSpec::new(EnemyArchetype::TrainingOrbling, 5, 0, 1),
                ],
                // Phase 5 (moving orblings)
                vec![
                    EnemySpawnSpec::new(EnemyArchetype::TrainingOrblingMoving, 4, 1, 1),
                    EnemySpawnSpec::new(EnemyArchetype::TrainingOrblingMoving, 1, 6, 1),
                    EnemySpawnSpec::new(EnemyArchetype::TrainingOrblingMoving, 2, 2, 1),
                ],
            ],
            is_tutorial: true,
            has_post_battle_cutscene: false,
        },
        ChapterId::GreavesOfClay => BattleDef {
            chapter_id: ChapterId::GreavesOfClay,
            player_units_count: 6,
            fixed_player_units_level: 10,
            player_spawn_cells: vec![
                IVec2::new(2, 4),
                IVec2::new(3, 4),
                IVec2::new(4, 5),
                IVec2::new(1, 5),
                IVec2::new(1, 6),
                IVec2::new(4, 6),
            ],
            phases: vec![
                // Phase 1 (2 enemies)
                vec![
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 3, 2, 2),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 2, 2, 1),
                ],
                // Phase 2 (4 enemies)
                vec![
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 1, 3, 1),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 4, 3, 2),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 4, 1, 1),
                    EnemySpawnSpec::new(EnemyArchetype::Dracorin, 1, 1, 2),
                ],
                // Phase 3 (4 enemies)
                vec![
                    EnemySpawnSpec::new(EnemyArchetype::Dracorin, 0, 3, 2),
                    EnemySpawnSpec::new(EnemyArchetype::Dracorin, 0, 4, 3),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 5, 4, 2),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 5, 5, 1),
                ],
                // Phase 4 (3 enemies)
                vec![
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 0, 0, 2),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 5, 0, 1),
                    EnemySpawnSpec::new(EnemyArchetype::Dracorin, 2, 2, 1),
                ],
                // Phase 5 (6 enemies)
                vec![
                    EnemySpawnSpec::new(EnemyArchetype::Dracorin, 1, 1, 2),
                    EnemySpawnSpec::new(EnemyArchetype::Dracorin, 3, 2, 1),
                    EnemySpawnSpec::new(EnemyArchetype::Dracorin, 2, 3, 1),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 2, 5, 2),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 3, 6, 2),
                    EnemySpawnSpec::new(EnemyArchetype::HaniwaOrbling, 2, 7, 3),
                ],
            ],
            is_tutorial: false,
            has_post_battle_cutscene: true,
        },
    }
}

/// Tutorial guide marker positions in grid coordinates per 1-indexed phase.
pub fn tutorial_guide_cells(phase: usize) -> &'static [IVec2] {
    const P1: &[IVec2] = &[IVec2::new(2, 4), IVec2::new(2, 2)];
    const P2: &[IVec2] = &[IVec2::new(2, 5), IVec2::new(5, 5)];
    const P3: &[IVec2] = &[IVec2::new(0, 1), IVec2::new(1, 0)];
    const P4: &[IVec2] = &[
        IVec2::new(3, 6),
        IVec2::new(5, 6),
        IVec2::new(4, 0),
        IVec2::new(5, 1),
        IVec2::new(0, 6),
        IVec2::new(1, 7),
    ];
    match phase {
        1 => P1,
        2 => P2,
        3 => P3,
        4 => P4,
        _ => &[],
    }
}
