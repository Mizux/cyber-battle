use std::collections::{HashMap, VecDeque};

use bevy::prelude::*;

use crate::data::battle::{DragMode, Faction};
use crate::data::chapters::{BattleDef, ChapterId};
use crate::data::skills::SkillId;
use crate::data::status_effects::StatusEffectType;

use super::ai::EnemyAiState;
use super::grid::{BattleGrid, TILE_SCALE, UnitId};
use super::logic::{Pincer, UnitData};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnOwner {
    None,
    Player,
    Enemy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillPhaseKind {
    Buff,
    Attack,
    Heal,
}

#[derive(Debug, Clone)]
pub enum PostDeadNext {
    StartPlayerTurn { same_cell: bool },
    FindPincers { active_unit: UnitId },
    StartHealPhase,
    PincerNext,
    EnemyAfterSkill { enemy: UnitId, move_after: bool },
    EnemyActionDone { enemy: UnitId, used_skill: bool },
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct PendingSkillUse {
    pub caster: UnitId,
    pub skill_id: SkillId,
    pub target_cells: Vec<IVec2>,
    pub from_pincer: bool,
}

#[derive(Debug, Clone)]
pub struct QueuedBasicAttack {
    pub pincering_unit: UnitId,
    pub targeted_units: Vec<UnitId>,
}

#[derive(Debug, Clone)]
pub enum EnemyMoveAfter {
    ActionDone,
    CastSkill {
        skill: SkillId,
        target_cells: Vec<IVec2>,
        move_after: bool,
    },
    MoveAfterSkillDone,
}

#[derive(Debug, Clone)]
pub enum SkillExecStage {
    WaitingHitOrArc {
        timer: f32,
        hit_applied: bool,
        hit_trigger_time: f32,
        total_duration: f32,
        absorbed_damage: i32,
        is_missile: bool,
    },
    AbsorbDelay {
        timer: f32,
        absorbed_damage: i32,
    },
    PostDelay {
        timer: f32,
    },
}

#[derive(Debug, Clone)]
pub enum BattlePhase {
    EnemyWaveAppear {
        stage: WaveAppearStage,
        enemy_ids: Vec<UnitId>,
        revealed_count: usize,
        timer: f32,
        is_first_wave: bool,
    },
    PlayerAppear {
        timer: f32,
    },
    PlayerTurnStart {
        same_cell: bool,
    },
    PlayerSkipWait {
        timer: f32,
    },
    PlayerIdle,
    PlayerDragging {
        unit: UnitId,
        start_cell: IVec2,
        has_exited_cell: bool,
        drag_timer_started: bool,
        drag_time_left: f32,
        long_press_timer: f32,
        velocity: Vec2,
        /// `Some(touch_id)` when dragging via touchscreen, `None` when dragging via mouse.
        active_touch: Option<u64>,
    },
    PlayerSnapping {
        unit: UnitId,
        has_exited_cell: bool,
        start_pos: Vec2,
        target_pos: Vec2,
        elapsed: f32,
        duration: f32,
    },
    DeadCheck {
        queue: VecDeque<UnitId>,
        stagger_timer: f32,
        wait_finish_timer: f32,
        next: Box<PostDeadNext>,
    },
    PincerNext,
    PincerHighlightWait {
        timer: f32,
    },
    SkillActivation {
        unit_queue: VecDeque<UnitId>,
        timer: f32,
        waiting_end: bool,
        any_activated: bool,
        z_counter: i32,
    },
    SkillQueue {
        kind: SkillPhaseKind,
    },
    SkillExecuting {
        pending: PendingSkillUse,
        stage: SkillExecStage,
        next: SkillExecNext,
    },
    BasicAttackPhase {
        queue: VecDeque<QueuedBasicAttack>,
        timer: f32,
    },
    EnemyTurnStart,
    EnemyTurnNext,
    EnemyMoving {
        enemy: UnitId,
        path: VecDeque<IVec2>,
        from_pos: Vec2,
        to_pos: Vec2,
        elapsed: f32,
        duration: f32,
        after: EnemyMoveAfter,
    },
    EnemySkillBannerWait {
        enemy: UnitId,
        skill: SkillId,
        target_cells: Vec<IVec2>,
        move_after: bool,
        is_delayed_charge: bool,
        timer: f32,
    },
    StatusEffectPhase {
        type_index: usize,
        checking_players: bool,
        wait_timer: f32,
    },
    Victory,
    Defeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveAppearStage {
    InitialDelay,
    StaggerReveal,
    PostRevealPause,
}

#[derive(Debug, Clone)]
pub enum SkillExecNext {
    ContinueQueue(SkillPhaseKind),
    EnemySkillDone { enemy: UnitId, move_after: bool },
}

#[derive(Resource)]
pub struct BattleState {
    pub chapter_id: ChapterId,
    pub battle_def: BattleDef,
    pub grid: BattleGrid,
    pub units: HashMap<UnitId, UnitData>,
    pub ai_states: HashMap<UnitId, EnemyAiState>,
    pub player_unit_ids: Vec<UnitId>,
    pub current_wave_enemy_ids: Vec<UnitId>,
    pub next_unit_id: usize,

    pub current_wave: usize, // 1-indexed after loading wave 1
    pub total_waves: usize,
    pub current_turn: TurnOwner,
    pub phase: BattlePhase,
    pub drag_mode: DragMode,
    pub allow_diagonal_movement: bool,
    pub dissolve_animation_enabled: bool,
    pub unit_dissolve_duration: f32,
    pub boss_dissolve_duration: f32,

    pub player_turn_count: u32,
    pub total_drag_time_seconds: f32,
    pub money_earned: u32,
    pub exp_earned: u32,
    pub chests_earned: u32,
    pub drag_bar_percent: f32,
    pub drag_bar_resetting: bool,
    pub drag_bar_reset_elapsed: f32,
    pub drag_bar_reset_from: f32,

    // Active pincer execution buffers
    pub pincer_queue: VecDeque<Pincer>,
    pub active_pincer: Option<Pincer>,
    pub complete_chains: Vec<Vec<UnitId>>,
    pub buff_skills: VecDeque<(UnitId, SkillId)>,
    pub attack_skills: VecDeque<(UnitId, SkillId)>,
    pub heal_skills: VecDeque<(UnitId, SkillId)>,

    // Enemy turn buffers
    pub enemy_queue: VecDeque<UnitId>,
    pub completed_enemy_pincers: Vec<Pincer>,

    // Preview & UI state
    pub possible_chained_units: Vec<UnitId>,
    pub preview_lines: Vec<(IVec2, IVec2)>,
    pub trail_points: Vec<Vec2>,
    pub trail_is_player: bool,
    pub trail_fade_timer: f32,
    pub inspecting_unit: Option<UnitId>,
    pub inspect_tab: usize,
    pub hovered_unit: Option<UnitId>,
    pub last_click_unit: Option<(UnitId, f64)>,

    // Enemy phase banner animation
    pub banner_text: String,
    pub banner_alpha: f32,
    pub banner_target_alpha: f32,

    // Status effect icon pulse timer (1.0s repeating)
    pub status_icon_timer: f32,
    pub status_icon_indices: HashMap<UnitId, usize>,

    // Delayed skill highlighted cells per enemy
    pub delayed_highlights: HashMap<UnitId, Vec<IVec2>>,

    // Tutorial state
    pub tutorial_phase4_prompt_visible: bool,

    // Finish guard
    pub is_battle_finished: bool,
}

impl BattleState {
    pub fn alloc_unit_id(&mut self) -> UnitId {
        let id = UnitId(self.next_unit_id);
        self.next_unit_id += 1;
        id
    }

    pub fn alive_units_of(&self, faction: Faction) -> Vec<UnitId> {
        let list = match faction {
            Faction::Player => &self.player_unit_ids,
            Faction::Enemy => &self.current_wave_enemy_ids,
        };
        list.iter()
            .copied()
            .filter(|id| self.units.get(id).is_some_and(|u| u.is_alive()))
            .collect()
    }

    pub fn find_chain_for(&self, unit: UnitId) -> Vec<UnitId> {
        for ch in &self.complete_chains {
            if ch.contains(&unit) {
                return ch.clone();
            }
        }
        vec![unit]
    }
}

pub const DRAG_TIMER_SECONDS: f32 = 4.0;
pub const DRAG_KP: f32 = 1.4;
pub const DRAG_VELOCITY: f32 = 15.0;
pub const DRAG_MAX_VELOCITY: f32 = 2048.0 * TILE_SCALE;
pub const SNAP_VELOCITY: f32 = 200.0 * TILE_SCALE;
pub const PLAYER_SWAP_VELOCITY: f32 = 500.0 * TILE_SCALE;
pub const ENEMY_MOVE_VELOCITY: f32 = 700.0 * TILE_SCALE;
pub const LONG_PRESS_SECONDS: f32 = 0.5;
pub const DOUBLE_CLICK_SECONDS: f64 = 0.35;

pub fn status_effect_types_order() -> &'static [StatusEffectType] {
    &StatusEffectType::ALL
}
