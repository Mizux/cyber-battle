use std::collections::HashMap;
use std::sync::OnceLock;

use bevy::prelude::IVec2;
use serde::{Deserialize, Serialize};

use super::ai::{AiBehavior, AiMode, AiPreference, MovementPreference};
use super::battle::UnitSize;
use super::characters::{get_character_def, CharacterId};
use super::skills::SkillId;
use super::weapons::WeaponType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ChapterId {
    #[default]
    Tutorial,
    GreavesOfClay,
    TestBattle,
}

impl ChapterId {
    pub const ALL: [ChapterId; 3] = [
        ChapterId::Tutorial,
        ChapterId::GreavesOfClay,
        ChapterId::TestBattle,
    ];

    pub fn title_key(self) -> &'static str {
        match self {
            ChapterId::Tutorial => "TUTORIAL",
            ChapterId::GreavesOfClay => "GREAVES_OF_CLAY",
            ChapterId::TestBattle => "TEST_BATTLE",
        }
    }

    pub fn from_title_key(key: &str) -> Option<Self> {
        match key {
            "TUTORIAL" => Some(ChapterId::Tutorial),
            "GREAVES_OF_CLAY" => Some(ChapterId::GreavesOfClay),
            "TEST_BATTLE" => Some(ChapterId::TestBattle),
            _ => None,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "tutorial" => Some(ChapterId::Tutorial),
            "greaves_of_clay" => Some(ChapterId::GreavesOfClay),
            "test_battle" => Some(ChapterId::TestBattle),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattleInfo {
    pub sword_enemy_count: usize,
    pub gun_enemy_count: usize,
    pub spear_enemy_count: usize,
    pub staff_enemy_count: usize,
    pub phases_count: usize,
}

impl BattleInfo {
    pub fn from_battle_def(def: &BattleDef) -> Self {
        let mut info = BattleInfo {
            sword_enemy_count: 0,
            gun_enemy_count: 0,
            spear_enemy_count: 0,
            staff_enemy_count: 0,
            phases_count: def.phases.len(),
        };

        for phase in &def.phases {
            for enemy in phase {
                let weapon = get_character_def(enemy.archetype.character_id()).weapon_type;
                match weapon {
                    WeaponType::Sword => info.sword_enemy_count += 1,
                    WeaponType::Gun => info.gun_enemy_count += 1,
                    WeaponType::Spear => info.spear_enemy_count += 1,
                    WeaponType::Staff => info.staff_enemy_count += 1,
                }
            }
        }

        info
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EnemyArchetype {
    HaniwaOrbling,
    Dracorin,
    TrainingOrbling,
    TrainingOrblingMoving,
    TestBoss,
    Fleer,
}

impl EnemyArchetype {
    pub fn character_id(self) -> CharacterId {
        match self {
            EnemyArchetype::HaniwaOrbling => CharacterId::HaniwaOrbling,
            EnemyArchetype::Dracorin => CharacterId::Dracorin,
            EnemyArchetype::TrainingOrbling | EnemyArchetype::TrainingOrblingMoving => {
                CharacterId::TrainingOrbling
            }
            EnemyArchetype::TestBoss => CharacterId::TrainingBoss,
            EnemyArchetype::Fleer => CharacterId::TrainingOrbling,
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

    pub fn can_flee_when_nearby(self) -> bool {
        matches!(self, EnemyArchetype::Fleer)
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

#[derive(Debug, Clone, PartialEq, Eq)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleDef {
    pub chapter_id: ChapterId,
    pub player_units_count: usize,
    pub fixed_player_units_level: i32,
    pub player_spawn_cells: Vec<IVec2>,
    pub phases: Vec<Vec<EnemySpawnSpec>>,
    pub is_tutorial: bool,
    pub has_post_battle_cutscene: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChapterDef {
    pub id: ChapterId,
    pub title_key: &'static str,
    pub battle_info: BattleInfo,
}

const CHAPTERS_TOML: &str = include_str!("../../assets/data/chapters.toml");

#[derive(Debug, Deserialize)]
struct ChapterToml {
    player_units_count: usize,
    #[serde(default)]
    fixed_player_units_level: i32,
    player_spawn_cells: Vec<[i32; 2]>,
    #[serde(default)]
    is_tutorial: bool,
    #[serde(default)]
    has_post_battle_cutscene: bool,
    phases: Vec<PhaseToml>,
}

#[derive(Debug, Deserialize)]
struct PhaseToml {
    enemies: Vec<EnemySpawnToml>,
}

#[derive(Debug, Deserialize)]
struct EnemySpawnToml {
    archetype: EnemyArchetype,
    x: i32,
    y: i32,
    turn_counter: i32,
    #[serde(default)]
    level: Option<i32>,
}

pub fn parse_chapters_toml(content: &str) -> Result<HashMap<ChapterId, BattleDef>, String> {
    let raw: HashMap<String, ChapterToml> =
        toml::from_str(content).map_err(|e| e.to_string())?;
    let mut defs = HashMap::new();

    for (key, ch) in raw {
        let Some(chapter_id) = ChapterId::from_key(&key) else {
            return Err(format!("Unknown chapter key in TOML: {key}"));
        };
        let player_spawn_cells = ch
            .player_spawn_cells
            .into_iter()
            .map(|[x, y]| IVec2::new(x, y))
            .collect();
        let phases = ch
            .phases
            .into_iter()
            .map(|phase| {
                phase
                    .enemies
                    .into_iter()
                    .map(|e| EnemySpawnSpec {
                        archetype: e.archetype,
                        cell: IVec2::new(e.x, e.y),
                        turn_counter: e.turn_counter,
                        level: e.level.unwrap_or_else(|| e.archetype.default_level()),
                    })
                    .collect()
            })
            .collect();

        defs.insert(
            chapter_id,
            BattleDef {
                chapter_id,
                player_units_count: ch.player_units_count,
                fixed_player_units_level: ch.fixed_player_units_level,
                player_spawn_cells,
                phases,
                is_tutorial: ch.is_tutorial,
                has_post_battle_cutscene: ch.has_post_battle_cutscene,
            },
        );
    }

    Ok(defs)
}

fn get_all_battle_defs() -> &'static HashMap<ChapterId, BattleDef> {
    static DEFS: OnceLock<HashMap<ChapterId, BattleDef>> = OnceLock::new();
    DEFS.get_or_init(|| {
        parse_chapters_toml(CHAPTERS_TOML)
            .expect("Failed to parse embedded assets/data/chapters.toml")
    })
}

pub fn get_chapter_def(id: ChapterId) -> ChapterDef {
    let battle_def = get_battle_def(id);
    ChapterDef {
        id,
        title_key: id.title_key(),
        battle_info: BattleInfo::from_battle_def(&battle_def),
    }
}

pub fn get_battle_def(id: ChapterId) -> BattleDef {
    get_all_battle_defs()
        .get(&id)
        .cloned()
        .unwrap_or_else(|| panic!("Missing BattleDef for chapter: {:?}", id))
}

/// Tutorial guide marker positions in grid coordinates (bottom-left origin, y == 0 at bottom) per 1-indexed phase.
pub fn tutorial_guide_cells(phase: usize) -> &'static [IVec2] {
    const P1: &[IVec2] = &[IVec2::new(2, 3), IVec2::new(2, 5)];
    const P2: &[IVec2] = &[IVec2::new(2, 2), IVec2::new(5, 2)];
    const P3: &[IVec2] = &[IVec2::new(0, 6), IVec2::new(1, 7)];
    const P4: &[IVec2] = &[
        IVec2::new(3, 1),
        IVec2::new(5, 1),
        IVec2::new(4, 7),
        IVec2::new(5, 6),
        IVec2::new(0, 1),
        IVec2::new(1, 0),
    ];
    match phase {
        1 => P1,
        2 => P2,
        3 => P3,
        4 => P4,
        _ => &[],
    }
}
