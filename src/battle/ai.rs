use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use rand::Rng;
use rand::seq::SliceRandom;

use crate::data::ai::{AiBehavior, AiMode, AiPreference, MovementPreference};
use crate::data::battle::{Direction, Faction};
use crate::data::chapters::{AiActionSpec, AiConditionSpec, AiControllerSpec};
use crate::data::skills::{SkillId, get_skill_def};
use crate::data::stats::calculate_damage;

use super::grid::{BattleGrid, UnitId, cell_to_board_local};
use super::logic::{
    UnitData, build_navigation_graph, condition_counter_valid, find_aoe_target_cells, find_path,
    has_valid_action_cell,
};

#[derive(Debug, Clone)]
pub struct ConditionRuntime {
    pub spec: AiConditionSpec,
    pub is_activated: bool,
    pub counter: i32,
    pub usage_count: i32,
}

impl ConditionRuntime {
    pub fn new(spec: AiConditionSpec) -> Self {
        Self {
            spec,
            is_activated: false,
            counter: 0,
            usage_count: 0,
        }
    }

    pub fn is_true(
        &mut self,
        current_hp_percentage: f32,
        current_turn: i32,
        can_use_turn_counter: bool,
    ) -> bool {
        let counter_valid = condition_counter_valid(
            self.spec.turn_offset,
            self.spec.turn_steps,
            self.counter,
            current_turn,
        );
        if counter_valid {
            self.counter += 1;
        }
        if self.spec.max_uses != -1 {
            self.usage_count += 1;
            if self.usage_count >= self.spec.max_uses {
                return false;
            }
        }
        if current_hp_percentage < self.spec.minimum_hp_percentage
            || current_hp_percentage > self.spec.max_hp_percentage
        {
            return false;
        }
        if self.spec.is_one_shot && self.is_activated {
            return false;
        }
        if can_use_turn_counter && self.spec.can_check_turn_counter && !counter_valid {
            return false;
        }
        true
    }

    pub fn reset_turn_counter(&mut self) {
        self.counter = 0;
    }
}

#[derive(Debug, Clone)]
pub struct ActionRuntime {
    pub spec: AiActionSpec,
    pub conditions: Vec<ConditionRuntime>,
}

impl ActionRuntime {
    pub fn new(spec: AiActionSpec) -> Self {
        let conditions = spec
            .conditions
            .iter()
            .copied()
            .map(ConditionRuntime::new)
            .collect();
        Self { spec, conditions }
    }

    pub fn can_activate(
        &mut self,
        current_hp_percentage: f32,
        current_turn: i32,
        can_use_turn_counter: bool,
    ) -> bool {
        let mut all_true = true;
        for c in &mut self.conditions {
            all_true =
                all_true && c.is_true(current_hp_percentage, current_turn, can_use_turn_counter);
        }
        all_true
    }

    pub fn on_use(&mut self) {
        for c in &mut self.conditions {
            if c.spec.is_one_shot {
                c.is_activated = true;
            }
        }
    }

    pub fn reset_turn_counter(&mut self) {
        for c in &mut self.conditions {
            c.reset_turn_counter();
        }
    }
}

#[derive(Debug, Clone)]
pub struct CoordinatedPincerPlan {
    pub target_cell: IVec2,
    pub ally_cell: IVec2,
    pub excluded_cells: HashSet<IVec2>,
    pub pincered_cells: Vec<IVec2>,
}

#[derive(Debug, Clone)]
pub struct EnemyAiState {
    pub spec: AiControllerSpec,
    pub actions: Vec<ActionRuntime>,
    pub current_turn: i32,
    pub action_index: usize,
    pub selected_action: Option<usize>,
    pub coordinated_pincer: Option<CoordinatedPincerPlan>,
}

impl EnemyAiState {
    pub fn new(spec: AiControllerSpec) -> Self {
        let actions = spec
            .actions
            .iter()
            .cloned()
            .map(ActionRuntime::new)
            .collect();
        Self {
            spec,
            actions,
            current_turn: 0,
            action_index: 0,
            selected_action: None,
            coordinated_pincer: None,
        }
    }

    pub fn pick_next_action(&mut self, unit: &UnitData, rng: &mut impl Rng) {
        if unit.turn_counter > 1 {
            self.selected_action = None;
            return;
        }
        if unit.has_active_delayed_skill {
            return;
        }
        self.current_turn += 1;
        let hp_pct = unit.current_stats.health as f32 / unit.max_health().max(1) as f32;
        self.selected_action = match self.spec.mode {
            AiMode::WeightBased => self.pick_weighted_action(hp_pct, rng),
            AiMode::OrderBased => self.pick_ordered_action(hp_pct),
        };
        self.coordinated_pincer = None;

        if self.spec.max_turn_counter != -1 && self.current_turn >= self.spec.max_turn_counter {
            self.current_turn = 0;
            for a in &mut self.actions {
                a.reset_turn_counter();
            }
        }
    }

    fn pick_weighted_action(&mut self, hp_pct: f32, rng: &mut impl Rng) -> Option<usize> {
        let mut possible = Vec::new();
        let mut total_weight = 0i32;

        for (i, action) in self.actions.iter_mut().enumerate() {
            if action.can_activate(hp_pct, self.current_turn, true) {
                if action.spec.can_ignore_weights {
                    return Some(i);
                }
                possible.push((i, action.spec.weight));
                total_weight += action.spec.weight;
            }
        }
        if possible.is_empty() {
            return None;
        }

        let mut selection = rng.random_range(0..=total_weight);
        for &(idx, weight) in &possible {
            selection -= weight;
            if selection <= 0 {
                return Some(idx);
            }
        }
        possible.last().map(|&(idx, _)| idx)
    }

    fn pick_ordered_action(&mut self, hp_pct: f32) -> Option<usize> {
        if self.actions.is_empty() {
            return None;
        }
        if self.action_index >= self.actions.len() {
            self.action_index = 0;
        }
        let idx = self.action_index;
        self.action_index += 1;
        if self.actions[idx].can_activate(hp_pct, self.current_turn, false) {
            Some(idx)
        } else {
            None
        }
    }

    pub fn has_pincer_action(&self) -> bool {
        let Some(idx) = self.selected_action else {
            return false;
        };
        let spec = &self.actions[idx].spec;
        spec.behavior == AiBehavior::Pincer
            || (spec.behavior == AiBehavior::Move && !has_valid_action_cell(spec))
    }

    pub fn can_coordinate_pincer(&self) -> bool {
        self.has_pincer_action() && self.coordinated_pincer.is_none()
    }

    pub fn set_coordinated_pincer(
        &mut self,
        start_cell: IVec2,
        end_cell: IVec2,
        pincered_cells: Vec<IVec2>,
        is_2x2: bool,
    ) {
        let mut excluded = HashSet::new();
        excluded.insert(end_cell);
        if is_2x2 {
            for &c in &pincered_cells {
                excluded.insert(c);
            }
        }
        self.coordinated_pincer = Some(CoordinatedPincerPlan {
            target_cell: start_cell,
            ally_cell: end_cell,
            excluded_cells: excluded,
            pincered_cells,
        });
    }
}

#[derive(Debug, Clone)]
pub enum EnemyDecision {
    Wait,
    Move {
        path: Vec<IVec2>,
        coordinate: Option<(UnitId, IVec2, IVec2, Vec<IVec2>)>,
    },
    UseSkill {
        skill: SkillId,
        target_cells: Vec<IVec2>,
        path: Vec<IVec2>,
        move_after: bool,
    },
    TriggerDelayedSkill {
        skill: SkillId,
        target_cells: Vec<IVec2>,
    },
}

/// Decides what an enemy will do on its turn (exact port of `AIController.execute_action`).
pub fn decide_enemy_action(
    enemy_id: UnitId,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    ai_states: &mut HashMap<UnitId, EnemyAiState>,
    allies_alive: &[UnitId],
    enemies_alive: &[UnitId],
    allies_queue: &[UnitId],
    rng: &mut impl Rng,
) -> EnemyDecision {
    let Some(enemy) = units.get(&enemy_id) else {
        return EnemyDecision::Wait;
    };

    if enemy.has_active_delayed_skill
        && let Some((skill, cells)) = &enemy.delayed_skill
    {
        return EnemyDecision::TriggerDelayedSkill {
            skill: *skill,
            target_cells: cells.clone(),
        };
    }

    let (action_spec, controller_spec, coord_plan) = {
        let Some(ai) = ai_states.get_mut(&enemy_id) else {
            return EnemyDecision::Wait;
        };
        let Some(action_idx) = ai.selected_action else {
            return EnemyDecision::Wait;
        };
        ai.actions[action_idx].on_use();
        (
            ai.actions[action_idx].spec.clone(),
            ai.spec.clone(),
            ai.coordinated_pincer.clone(),
        )
    };

    let nav_graph = build_navigation_graph(grid, units, enemy, enemy.current_stats.movement_range);

    match action_spec.behavior {
        AiBehavior::Move => execute_move_decision(
            enemy,
            &action_spec,
            &controller_spec,
            coord_plan.as_ref(),
            grid,
            units,
            enemies_alive,
            &nav_graph,
            rng,
        ),
        AiBehavior::UseSkill => execute_skill_decision(
            enemy,
            &action_spec,
            &controller_spec,
            grid,
            units,
            allies_alive,
            enemies_alive,
            &nav_graph,
            rng,
        ),
        AiBehavior::Pincer => execute_pincer_decision(
            enemy,
            &action_spec,
            &controller_spec,
            coord_plan.as_ref(),
            grid,
            units,
            ai_states,
            allies_alive,
            enemies_alive,
            allies_queue,
            &nav_graph,
            rng,
        ),
        AiBehavior::Escape => execute_escape_decision(
            enemy,
            &action_spec,
            &controller_spec,
            grid,
            units,
            enemies_alive,
            &nav_graph,
            rng,
        ),
        AiBehavior::Wait => EnemyDecision::Wait,
    }
}

pub fn decide_move_after_skill(
    enemy_id: UnitId,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    ai_states: &HashMap<UnitId, EnemyAiState>,
    enemies_alive: &[UnitId],
    rng: &mut impl Rng,
) -> Vec<IVec2> {
    let Some(enemy) = units.get(&enemy_id) else {
        return Vec::new();
    };
    let Some(ai) = ai_states.get(&enemy_id) else {
        return Vec::new();
    };
    let mov_pref = ai
        .selected_action
        .map(|i| ai.actions[i].spec.movement_preference)
        .unwrap_or(MovementPreference::Random);
    let nav_graph = build_navigation_graph(grid, units, enemy, enemy.current_stats.movement_range);
    choose_movement_path(
        enemy,
        mov_pref,
        &ai.spec,
        grid,
        units,
        enemies_alive,
        &nav_graph,
        rng,
    )
}

#[allow(clippy::too_many_arguments)]
fn execute_move_decision(
    enemy: &UnitData,
    action: &AiActionSpec,
    controller: &AiControllerSpec,
    coord_plan: Option<&CoordinatedPincerPlan>,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    enemies_alive: &[UnitId],
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    rng: &mut impl Rng,
) -> EnemyDecision {
    if let Some(target) = action.target_cell {
        let path = find_path(grid, units, nav_graph, enemy, target, &HashSet::new());
        if !path.is_empty() {
            return EnemyDecision::Move {
                path,
                coordinate: None,
            };
        }
    } else if let Some(plan) = coord_plan
        && is_coordinated_pincer_valid(plan, enemy.faction, grid, units)
    {
        let path = find_path(
            grid,
            units,
            nav_graph,
            enemy,
            plan.target_cell,
            &plan.excluded_cells,
        );
        if !path.is_empty() {
            return EnemyDecision::Move {
                path,
                coordinate: None,
            };
        }
    }

    let path = choose_movement_path(
        enemy,
        action.movement_preference,
        controller,
        grid,
        units,
        enemies_alive,
        nav_graph,
        rng,
    );
    EnemyDecision::Move {
        path,
        coordinate: None,
    }
}

fn is_coordinated_pincer_valid(
    plan: &CoordinatedPincerPlan,
    faction: Faction,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
) -> bool {
    let Some(ally_id) = grid.unit_at(plan.ally_cell) else {
        return false;
    };
    let Some(ally) = units.get(&ally_id) else {
        return false;
    };
    if ally.faction.is_enemy(faction) {
        return false;
    }
    for &c in &plan.pincered_cells {
        let Some(uid) = grid.unit_at(c) else {
            return false;
        };
        let Some(u) = units.get(&uid) else {
            return false;
        };
        if u.is_dead() || u.faction.is_ally(faction) {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn choose_movement_path(
    enemy: &UnitData,
    pref: MovementPreference,
    controller: &AiControllerSpec,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    enemies_alive: &[UnitId],
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    rng: &mut impl Rng,
) -> Vec<IVec2> {
    let results = evaluate_movement_cells(enemy, pref, grid, units, enemies_alive, nav_graph, rng);
    if results.is_empty() {
        return Vec::new();
    }
    let mut chosen = &results[0];
    if results.len() > controller.max_number_of_random_top_results
        && rng.random::<f32>() < controller.chance_to_select_random_top_result
    {
        let idx = rng.random_range(
            0..=controller
                .max_number_of_random_top_results
                .min(results.len() - 1),
        );
        chosen = &results[idx];
    }
    find_path(grid, units, nav_graph, enemy, chosen.cell, &HashSet::new())
}

#[derive(Debug, Clone)]
struct MovementEvalResult {
    cell: IVec2,
    is_empty: bool,
    neighboring_enemies: i32,
    neighboring_allies: i32,
    sq_dist_to_enemies: f32,
    distance_to_border: i32,
}

fn evaluate_movement_cells(
    unit: &UnitData,
    pref: MovementPreference,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    enemies_alive: &[UnitId],
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    rng: &mut impl Rng,
) -> Vec<MovementEvalResult> {
    let mut results = Vec::with_capacity(nav_graph.len());
    for &cell in nav_graph.keys() {
        let mut r = MovementEvalResult {
            cell,
            is_empty: grid.unit_at(cell).is_none(),
            neighboring_enemies: 0,
            neighboring_allies: 0,
            sq_dist_to_enemies: 0.0,
            distance_to_border: BattleGrid::distance_to_border(cell),
        };
        match pref {
            MovementPreference::HugEnemies => {
                r.neighboring_enemies = count_neighboring(
                    unit.faction,
                    &BattleGrid::neighbors(cell),
                    true,
                    grid,
                    units,
                );
            }
            MovementPreference::HugAllies => {
                r.neighboring_allies = count_neighboring(
                    unit.faction,
                    &BattleGrid::neighbors(cell),
                    false,
                    grid,
                    units,
                );
            }
            MovementPreference::OrbitEnemies => {
                r.neighboring_enemies = count_neighboring(
                    unit.faction,
                    &BattleGrid::diagonal_neighbors(cell),
                    true,
                    grid,
                    units,
                ) - count_neighboring(
                    unit.faction,
                    &BattleGrid::neighbors(cell),
                    true,
                    grid,
                    units,
                );
            }
            MovementPreference::OrbitAllies => {
                r.neighboring_allies = count_neighboring(
                    unit.faction,
                    &BattleGrid::diagonal_neighbors(cell),
                    false,
                    grid,
                    units,
                );
            }
            MovementPreference::Flee => {
                let p = cell_to_board_local(cell);
                r.sq_dist_to_enemies = enemies_alive
                    .iter()
                    .filter_map(|id| units.get(id))
                    .map(|e| p.distance_squared(cell_to_board_local(e.cell)))
                    .sum();
            }
            MovementPreference::Random | MovementPreference::Border => {}
        }
        results.push(r);
    }

    match pref {
        MovementPreference::HugEnemies | MovementPreference::OrbitEnemies => {
            results.sort_by(|a, b| {
                b.is_empty
                    .cmp(&a.is_empty)
                    .then_with(|| b.neighboring_enemies.cmp(&a.neighboring_enemies))
            });
        }
        MovementPreference::HugAllies | MovementPreference::OrbitAllies => {
            results.sort_by(|a, b| {
                b.is_empty
                    .cmp(&a.is_empty)
                    .then_with(|| b.neighboring_allies.cmp(&a.neighboring_allies))
            });
        }
        MovementPreference::Flee => {
            results.sort_by(|a, b| {
                b.is_empty.cmp(&a.is_empty).then_with(|| {
                    b.sq_dist_to_enemies
                        .partial_cmp(&a.sq_dist_to_enemies)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            });
        }
        MovementPreference::Random => {
            results.shuffle(rng);
        }
        MovementPreference::Border => {
            results.sort_by_key(|a| a.distance_to_border);
        }
    }
    results
}

fn count_neighboring(
    faction: Faction,
    cells: &[IVec2],
    count_enemies: bool,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
) -> i32 {
    let mut count = 0;
    for &c in cells {
        if let Some(uid) = grid.unit_at(c)
            && let Some(u) = units.get(&uid)
            && ((count_enemies && u.faction.is_enemy(faction))
                || (!count_enemies && u.faction.is_ally(faction)))
        {
            count += 1;
        }
    }
    count
}

#[allow(clippy::too_many_arguments)]
fn execute_skill_decision(
    enemy: &UnitData,
    action: &AiActionSpec,
    controller: &AiControllerSpec,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    allies_alive: &[UnitId],
    enemies_alive: &[UnitId],
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    rng: &mut impl Rng,
) -> EnemyDecision {
    let Some(skill_id) = action.skill else {
        return EnemyDecision::Wait;
    };
    let skill = get_skill_def(skill_id);

    if !action.can_move_when_using_skill {
        let targets = find_aoe_target_cells(
            enemy,
            enemy.cell,
            skill,
            grid,
            units,
            &[],
            &[],
            allies_alive,
            enemies_alive,
            false,
            rng,
        );
        return EnemyDecision::UseSkill {
            skill: skill_id,
            target_cells: targets,
            path: Vec::new(),
            move_after: false,
        };
    }

    struct SkillEval {
        cell: IVec2,
        is_empty: bool,
        damage_dealt: i32,
        units_affected: i32,
        units_killed: i32,
        target_cells: Vec<IVec2>,
    }

    let mut results = Vec::with_capacity(nav_graph.len());
    for &cell in nav_graph.keys() {
        let target_cells = find_aoe_target_cells(
            enemy,
            cell,
            skill,
            grid,
            units,
            &[],
            &[],
            allies_alive,
            enemies_alive,
            false,
            rng,
        );
        let mut damage_dealt = 0;
        let mut units_affected = 0;
        let mut units_killed = 0;
        for &tc in &target_cells {
            if let Some(tid) = grid.unit_at(tc)
                && let Some(tu) = units.get(&tid)
            {
                if tu.faction.is_enemy(enemy.faction) && skill.is_attack() {
                    let est = calculate_damage(
                        &enemy.current_stats,
                        &tu.current_stats,
                        skill.primary_power,
                        skill.primary_weapon_type,
                        skill.primary_attribute,
                    );
                    units_affected += 1;
                    if tu.current_stats.health - est <= 0 {
                        units_killed += 1;
                    }
                    damage_dealt += est;
                } else if tu.faction.is_ally(enemy.faction) && skill.is_healing() {
                    let est = calculate_damage(
                        &enemy.current_stats,
                        &tu.current_stats,
                        skill.primary_power,
                        skill.primary_weapon_type,
                        skill.primary_attribute,
                    )
                    .abs();
                    units_affected += 1;
                    damage_dealt += est;
                }
            }
        }
        results.push(SkillEval {
            cell,
            is_empty: grid.unit_at(cell).is_none(),
            damage_dealt,
            units_affected,
            units_killed,
            target_cells,
        });
    }

    if results.is_empty() {
        return EnemyDecision::Wait;
    }

    match action.preference {
        AiPreference::DealDamage => {
            results.sort_by(|a, b| {
                b.is_empty
                    .cmp(&a.is_empty)
                    .then_with(|| b.damage_dealt.cmp(&a.damage_dealt))
            });
        }
        AiPreference::AffectUnits => {
            results.sort_by(|a, b| {
                b.units_affected
                    .cmp(&a.units_affected)
                    .then_with(|| b.damage_dealt.cmp(&a.damage_dealt))
            });
        }
        AiPreference::Random => {
            results.shuffle(rng);
        }
        AiPreference::KillUnits => {
            results.sort_by(|a, b| {
                b.units_killed
                    .cmp(&a.units_killed)
                    .then_with(|| b.damage_dealt.cmp(&a.damage_dealt))
            });
        }
    }

    let mut chosen = &results[0];
    if results.len() > controller.max_number_of_random_top_results
        && rng.random::<f32>() < controller.chance_to_select_random_top_result
    {
        let idx = rng.random_range(
            0..=controller
                .max_number_of_random_top_results
                .min(results.len() - 1),
        );
        chosen = &results[idx];
    }

    let path = find_path(grid, units, nav_graph, enemy, chosen.cell, &HashSet::new());
    let move_after = rng.random::<f32>() < controller.chance_to_move_after_using_skill;

    EnemyDecision::UseSkill {
        skill: skill_id,
        target_cells: chosen.target_cells.clone(),
        path,
        move_after,
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_pincer_decision(
    enemy: &UnitData,
    action: &AiActionSpec,
    controller: &AiControllerSpec,
    coord_plan: Option<&CoordinatedPincerPlan>,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    ai_states: &HashMap<UnitId, EnemyAiState>,
    allies_alive: &[UnitId],
    enemies_alive: &[UnitId],
    allies_queue: &[UnitId],
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    rng: &mut impl Rng,
) -> EnemyDecision {
    if allies_alive.len() <= 1 {
        return execute_move_decision(
            enemy,
            action,
            controller,
            coord_plan,
            grid,
            units,
            enemies_alive,
            nav_graph,
            rng,
        );
    }

    if let Some(plan) = coord_plan
        && is_coordinated_pincer_valid(plan, enemy.faction, grid, units)
    {
        let path = find_path(
            grid,
            units,
            nav_graph,
            enemy,
            plan.target_cell,
            &plan.excluded_cells,
        );
        if !path.is_empty() {
            return EnemyDecision::Move {
                path,
                coordinate: None,
            };
        }
    }

    let possible = find_possible_pincers(
        enemy,
        grid,
        units,
        ai_states,
        allies_alive,
        enemies_alive,
        nav_graph,
        allies_queue,
    );

    if possible.is_empty() {
        return execute_move_decision(
            enemy,
            action,
            controller,
            coord_plan,
            grid,
            units,
            enemies_alive,
            nav_graph,
            rng,
        );
    }

    let pick_idx = rng.random_range(0..=3).min(possible.len() - 1);
    let chosen = &possible[pick_idx];
    let coordinate = if chosen.is_coordinated {
        chosen.ally.map(|ally_id| {
            (
                ally_id,
                chosen.start_cell,
                chosen.end_cell,
                chosen.pincered_cells.clone(),
            )
        })
    } else {
        None
    };

    EnemyDecision::Move {
        path: chosen.path_to_end_cell.clone(),
        coordinate,
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_escape_decision(
    enemy: &UnitData,
    action: &AiActionSpec,
    controller: &AiControllerSpec,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    enemies_alive: &[UnitId],
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    rng: &mut impl Rng,
) -> EnemyDecision {
    let mut border_cells: Vec<IVec2> = nav_graph
        .keys()
        .copied()
        .filter(|&c| BattleGrid::is_border(c))
        .collect();
    if border_cells.is_empty() {
        let mut flee_action = action.clone();
        flee_action.movement_preference = MovementPreference::Flee;
        return execute_move_decision(
            enemy,
            &flee_action,
            controller,
            None,
            grid,
            units,
            enemies_alive,
            nav_graph,
            rng,
        );
    }
    border_cells.sort_by_key(|&c| BattleGrid::distance_to_border(c));
    let mut chosen = border_cells[0];
    if border_cells.len() > controller.max_number_of_random_top_results
        && rng.random::<f32>() < controller.chance_to_select_random_top_result
    {
        let idx = rng.random_range(
            0..=controller
                .max_number_of_random_top_results
                .min(border_cells.len() - 1),
        );
        chosen = border_cells[idx];
    }
    let path = find_path(grid, units, nav_graph, enemy, chosen, &HashSet::new());
    EnemyDecision::UseSkill {
        skill: SkillId::Escape,
        target_cells: vec![chosen],
        path,
        move_after: false,
    }
}

#[derive(Debug, Clone)]
struct PossiblePincer {
    start_cell: IVec2,
    end_cell: IVec2,
    units_pincered_count: usize,
    ally: Option<UnitId>,
    start_cell_path_len: usize,
    end_cell_path_len: usize,
    path_to_end_cell: Vec<IVec2>,
    pincered_cells: Vec<IVec2>,
    is_coordinated: bool,
}

impl PossiblePincer {
    fn same_endpoints(&self, other: &Self) -> bool {
        (self.start_cell == other.start_cell && self.end_cell == other.end_cell)
            || (self.start_cell == other.end_cell && self.end_cell == other.start_cell)
    }
}

#[allow(clippy::too_many_arguments)]
fn find_possible_pincers(
    unit: &UnitData,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    ai_states: &HashMap<UnitId, EnemyAiState>,
    allies: &[UnitId],
    enemies: &[UnitId],
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    allies_queue: &[UnitId],
) -> Vec<PossiblePincer> {
    let mut reachable = find_reachable_direct_pincers(unit, grid, units, nav_graph, allies);
    let coordinated = find_reachable_coordinated_pincers(
        unit,
        grid,
        units,
        ai_states,
        enemies,
        nav_graph,
        allies_queue,
    );
    reachable.extend(coordinated);

    reachable.sort_by(|a, b| {
        let a_empty = grid.unit_at(a.end_cell).is_none();
        let b_empty = grid.unit_at(b.end_cell).is_none();
        b_empty
            .cmp(&a_empty)
            .then_with(|| b.units_pincered_count.cmp(&a.units_pincered_count))
            .then_with(|| {
                (a.start_cell_path_len + a.end_cell_path_len)
                    .cmp(&(b.start_cell_path_len + b.end_cell_path_len))
            })
    });
    reachable
}

fn find_reachable_direct_pincers(
    unit: &UnitData,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    allies: &[UnitId],
) -> Vec<PossiblePincer> {
    let mut candidates = Vec::new();
    for &ally_id in allies {
        if ally_id == unit.id {
            continue;
        }
        let Some(ally) = units.get(&ally_id) else {
            continue;
        };
        if !ally.can_act() {
            continue;
        }
        if ally.is_2x2() {
            for area_cell in BattleGrid::cells_in_2x2_area(ally.cell) {
                candidates.extend(find_pincers_from_cell(area_cell, unit.faction, grid, units));
            }
        } else {
            candidates.extend(find_pincers_from_cell(ally.cell, unit.faction, grid, units));
        }
    }

    for corner in BattleGrid::corners() {
        if let Some(p) = find_possible_corner_pincer(corner, unit.faction, false, grid, units) {
            candidates.push(p);
        }
    }

    let mut out = Vec::new();
    for mut p in candidates {
        let mut excluded = HashSet::new();
        excluded.insert(p.start_cell);
        if unit.is_2x2() {
            for &c in &p.pincered_cells {
                excluded.insert(c);
            }
        }
        let path = find_path(grid, units, nav_graph, unit, p.end_cell, &excluded);
        if !path.is_empty() {
            p.start_cell_path_len = 0;
            p.end_cell_path_len = path.len();
            p.path_to_end_cell = path;
            out.push(p);
        }
    }
    out
}

fn find_pincers_from_cell(
    start_cell: IVec2,
    faction: Faction,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
) -> Vec<PossiblePincer> {
    let mut out = Vec::new();
    for dir in [
        Direction::Right,
        Direction::Left,
        Direction::Up,
        Direction::Down,
    ] {
        let mut cursor = BattleGrid::neighbor(start_cell, dir);
        let mut pincered_cells = Vec::new();
        let mut found_enemy = false;
        let mut candidate_end = None;

        while let Some(c) = cursor {
            match grid.unit_at(c).and_then(|id| units.get(&id)) {
                None => {
                    if found_enemy {
                        candidate_end = Some(c);
                    }
                    break;
                }
                Some(u) if u.faction.is_ally(faction) && !u.is_2x2() => {
                    if found_enemy {
                        candidate_end = Some(c);
                    }
                    break;
                }
                Some(u) if u.faction.is_enemy(faction) => {
                    found_enemy = true;
                    pincered_cells.push(c);
                    cursor = BattleGrid::neighbor(c, dir);
                }
                _ => break,
            }
        }

        if let Some(end_cell) = candidate_end {
            out.push(PossiblePincer {
                start_cell,
                end_cell,
                units_pincered_count: pincered_cells.len(),
                ally: None,
                start_cell_path_len: 0,
                end_cell_path_len: 0,
                path_to_end_cell: Vec::new(),
                pincered_cells,
                is_coordinated: false,
            });
        }
    }
    out
}

fn find_possible_corner_pincer(
    corner: IVec2,
    faction: Faction,
    is_coordinated: bool,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
) -> Option<PossiblePincer> {
    let corner_u = grid.unit_at(corner).and_then(|id| units.get(&id))?;
    if corner_u.faction.is_ally(faction) {
        return None;
    }
    let neighbors = BattleGrid::neighbors(corner);
    if neighbors.len() != 2 {
        return None;
    }
    let n1 = neighbors[0];
    let n2 = neighbors[1];

    let is_possible = |s: IVec2, e: IVec2| -> bool {
        let s_ally = grid
            .unit_at(s)
            .and_then(|id| units.get(&id))
            .is_some_and(|u| u.faction.is_ally(faction));
        let e_ok = grid
            .unit_at(e)
            .and_then(|id| units.get(&id))
            .is_none_or(|u| u.faction.is_ally(faction));
        s_ally && e_ok
    };

    let (start_cell, end_cell) =
        if (is_coordinated && grid.unit_at(n1).is_none() && grid.unit_at(n2).is_none())
            || is_possible(n1, n2)
        {
            (n1, n2)
        } else if is_possible(n2, n1) {
            (n2, n1)
        } else {
            return None;
        };

    Some(PossiblePincer {
        start_cell,
        end_cell,
        units_pincered_count: 1,
        ally: None,
        start_cell_path_len: 0,
        end_cell_path_len: 0,
        path_to_end_cell: Vec::new(),
        pincered_cells: vec![corner],
        is_coordinated,
    })
}

fn find_reachable_coordinated_pincers(
    unit: &UnitData,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    ai_states: &HashMap<UnitId, EnemyAiState>,
    enemies: &[UnitId],
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    allies_queue: &[UnitId],
) -> Vec<PossiblePincer> {
    let mut raw = Vec::new();
    for &eid in enemies {
        if let Some(eu) = units.get(&eid) {
            for n in BattleGrid::neighbors(eu.cell) {
                if grid.unit_at(n).is_none() {
                    raw.extend(find_pincers_from_cell(n, unit.faction, grid, units));
                }
            }
        }
    }
    if unit.is_2x2() {
        for area in BattleGrid::cells_in_2x2_area(unit.cell) {
            raw.extend(find_pincers_from_cell(area, unit.faction, grid, units));
        }
    } else {
        raw.extend(find_pincers_from_cell(unit.cell, unit.faction, grid, units));
    }
    for corner in BattleGrid::corners() {
        if let Some(p) = find_possible_corner_pincer(corner, unit.faction, true, grid, units) {
            raw.push(p);
        }
    }

    let mut deduped: Vec<PossiblePincer> = Vec::new();
    for p in raw {
        if !deduped.iter().any(|existing| existing.same_endpoints(&p)) {
            deduped.push(p);
        }
    }

    let mut coordinated = Vec::new();
    for &ally_id in allies_queue {
        let Some(ally) = units.get(&ally_id) else {
            continue;
        };
        let can_coord = ai_states
            .get(&ally_id)
            .is_some_and(|st| st.can_coordinate_pincer());
        if !can_coord || !ally.is_alive() {
            continue;
        }
        let ally_nav = build_navigation_graph(grid, units, ally, ally.current_stats.movement_range);
        for candidate in &deduped {
            if let Some(resolved) = resolve_coordinated_pincer(
                unit,
                ally,
                grid,
                units,
                nav_graph,
                &ally_nav,
                candidate.clone(),
            ) {
                coordinated.push(resolved);
            }
        }
        if !coordinated.is_empty() {
            break;
        }
    }
    coordinated
}

fn resolve_coordinated_pincer(
    unit: &UnitData,
    ally: &UnitData,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    ally_nav: &HashMap<IVec2, Vec<IVec2>>,
    mut pincer: PossiblePincer,
) -> Option<PossiblePincer> {
    let build_excluded =
        |mover: &UnitData, partner_cell: IVec2| -> (HashSet<IVec2>, HashSet<IVec2>) {
            let mut ex_start = HashSet::new();
            let mut ex_end = HashSet::new();
            ex_start.insert(pincer.start_cell);
            ex_end.insert(pincer.end_cell);
            if mover.is_2x2() {
                for &c in &pincer.pincered_cells {
                    ex_start.insert(c);
                    ex_end.insert(c);
                }
                ex_start.insert(partner_cell);
                ex_end.insert(partner_cell);
            }
            (ex_start, ex_end)
        };

    let (u_ex_start, u_ex_end) = build_excluded(unit, ally.cell);
    let u_to_end = find_path(grid, units, nav_graph, unit, pincer.end_cell, &u_ex_start);
    let u_to_start = find_path(grid, units, nav_graph, unit, pincer.start_cell, &u_ex_end);
    if u_to_end.is_empty() && u_to_start.is_empty() {
        return None;
    }

    let (a_ex_start, a_ex_end) = build_excluded(ally, unit.cell);
    let a_to_start = find_path(grid, units, ally_nav, ally, pincer.start_cell, &a_ex_end);
    let a_to_end = find_path(grid, units, ally_nav, ally, pincer.end_cell, &a_ex_start);

    let a_valid = !a_to_start.is_empty() && !u_to_end.is_empty();
    let b_valid = !u_to_start.is_empty() && !a_to_end.is_empty();
    if !a_valid && !b_valid {
        return None;
    }

    let pick_a = if a_valid && !b_valid {
        true
    } else if !a_valid && b_valid {
        false
    } else {
        let sum_a = a_to_start.len() + u_to_end.len();
        let sum_b = u_to_start.len() + a_to_end.len();
        if sum_a < sum_b {
            true
        } else if sum_a > sum_b {
            false
        } else {
            let u_pos = cell_to_board_local(unit.cell);
            u_pos.distance_squared(cell_to_board_local(pincer.end_cell))
                < u_pos.distance_squared(cell_to_board_local(pincer.start_cell))
        }
    };

    pincer.ally = Some(ally.id);
    pincer.is_coordinated = true;
    if pick_a {
        pincer.start_cell_path_len = a_to_start.len();
        pincer.end_cell_path_len = u_to_end.len();
        pincer.path_to_end_cell = u_to_end;
    } else {
        std::mem::swap(&mut pincer.start_cell, &mut pincer.end_cell);
        pincer.start_cell_path_len = a_to_end.len();
        pincer.end_cell_path_len = u_to_start.len();
        pincer.path_to_end_cell = u_to_start;
    }
    Some(pincer)
}
