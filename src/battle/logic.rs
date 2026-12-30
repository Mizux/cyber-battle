use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

use bevy::prelude::*;
use rand::Rng;
use rand::seq::SliceRandom;

use crate::data::battle::{Direction, Faction, PincerOrientation, UnitSize};
use crate::data::chapters::{AiActionSpec, AiControllerSpec, EnemyArchetype};
use crate::data::characters::{CharacterId, get_character_def};
use crate::data::skills::{AreaOfEffect, SkillDef, SkillId, SkillType, get_skill_def};
use crate::data::stats::{Stats, calculate_damage};
use crate::data::status_effects::{
    ActiveStatusEffect, StatusEffectId, StatusEffectType, get_status_effect_def,
};

use super::grid::{BattleGrid, GRID_HEIGHT, GRID_WIDTH, UnitId, cell_to_board_local};

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct UnitData {
    pub id: UnitId,
    pub entity: Option<Entity>,
    pub name: String,
    pub faction: Faction,
    pub character_id: CharacterId,
    pub level: i32,
    pub size: UnitSize,
    pub base_stats: Stats,
    pub current_stats: Stats,
    pub skills: Vec<SkillId>,
    pub status_effects: Vec<ActiveStatusEffect>,
    pub cell: IVec2,
    /// Board-local pixel position (synced to sprite transform).
    pub board_pos: Vec2,
    pub is_escaped: bool,
    pub removed_from_play: bool,
    pub death_animation_started: bool,
    pub can_flee_when_enemy_enters_nearby_cell: bool,
    pub selection_disabled_by_tutorial: bool,
    // Enemy-specific
    pub archetype: Option<EnemyArchetype>,
    pub turn_counter: i32,
    pub max_turn_counter: i32,
    pub has_active_delayed_skill: bool,
    pub delayed_skill: Option<(SkillId, Vec<IVec2>)>,
}

impl UnitData {
    pub fn new_player(id: UnitId, character_id: CharacterId, level: i32, cell: IVec2) -> Self {
        let def = get_character_def(character_id);
        let base_stats = def.compute_stats(level);
        let current_stats = base_stats.clone();
        let skills = def.skills.clone();
        let mut unit = Self {
            id,
            entity: None,
            name: def.name.clone(),
            faction: Faction::Player,
            character_id,
            level,
            size: UnitSize::Single1x1,
            base_stats,
            current_stats,
            skills,
            status_effects: Vec::new(),
            cell,
            board_pos: cell_to_board_local(cell),
            is_escaped: false,
            removed_from_play: false,
            death_animation_started: false,
            can_flee_when_enemy_enters_nearby_cell: false,
            selection_disabled_by_tutorial: false,
            archetype: None,
            turn_counter: 0,
            max_turn_counter: 1,
            has_active_delayed_skill: false,
            delayed_skill: None,
        };
        unit.apply_equip_skills();
        unit
    }

    pub fn new_enemy(
        id: UnitId,
        archetype: EnemyArchetype,
        level: i32,
        cell: IVec2,
        turn_counter: i32,
        ai_spec: &AiControllerSpec,
    ) -> Self {
        let character_id = archetype.character_id();
        let def = get_character_def(character_id);
        let base_stats = def.compute_stats(level);
        let max_turn_counter = base_stats.max_turn_counter;
        let current_stats = base_stats.clone();
        let mut skills = def.skills.clone();
        for action in &ai_spec.actions {
            if let Some(sk) = action.skill
                && !skills.contains(&sk)
            {
                skills.push(sk);
            }
        }
        let mut unit = Self {
            id,
            entity: None,
            name: def.name.clone(),
            faction: Faction::Enemy,
            character_id,
            level,
            size: archetype.size(),
            base_stats,
            current_stats,
            skills,
            status_effects: Vec::new(),
            cell,
            board_pos: cell_to_board_local(cell),
            is_escaped: false,
            removed_from_play: false,
            death_animation_started: false,
            can_flee_when_enemy_enters_nearby_cell: archetype.can_flee_when_nearby(),
            selection_disabled_by_tutorial: false,
            archetype: Some(archetype),
            turn_counter,
            max_turn_counter,
            has_active_delayed_skill: false,
            delayed_skill: None,
        };
        unit.apply_equip_skills();
        unit
    }

    pub fn is_2x2(&self) -> bool {
        self.size.is_2x2()
    }

    pub fn is_player(&self) -> bool {
        self.faction == Faction::Player
    }

    pub fn is_alive(&self) -> bool {
        self.current_stats.health > 0 && !self.is_escaped && !self.removed_from_play
    }

    pub fn is_dead(&self) -> bool {
        !self.is_alive()
    }

    pub fn max_health(&self) -> i32 {
        self.base_stats.health
    }

    pub fn has_status_effect(&self, kind: StatusEffectType) -> bool {
        self.status_effects
            .iter()
            .any(|e| e.status_effect_type() == kind)
    }

    pub fn has_blocking_status(&self) -> bool {
        self.has_status_effect(StatusEffectType::Sleep)
            || self.has_status_effect(StatusEffectType::Paralyze)
            || self.has_status_effect(StatusEffectType::Confuse)
    }

    pub fn can_act(&self) -> bool {
        self.is_alive() && !self.has_blocking_status()
    }

    pub fn unlocked_skills(&self) -> Vec<SkillId> {
        if self.faction == Faction::Enemy {
            self.skills.clone()
        } else {
            get_character_def(self.character_id)
                .unlocked_skills(self.level)
                .to_vec()
        }
    }

    pub fn recalculate_stats(&mut self) {
        let current_hp = self.current_stats.health;
        self.current_stats = self.base_stats.clone();
        self.current_stats.health = current_hp.min(self.base_stats.health);
        for effect in &self.status_effects {
            effect.modify_stats(&self.base_stats, &mut self.current_stats);
        }
    }

    pub fn apply_equip_skills(&mut self) {
        let unlocked = self.unlocked_skills();
        let self_stats = self.current_stats.clone();
        let mut modified = false;
        for skill_id in unlocked {
            let skill = get_skill_def(skill_id);
            if skill.area_of_effect != AreaOfEffect::Equip {
                continue;
            }
            for &se_id in &skill.status_effects {
                self.status_effects
                    .push(ActiveStatusEffect::new(se_id, &self_stats, true));
                modified = true;
            }
        }
        if modified {
            self.recalculate_stats();
        }
    }

    /// Inflicts positive damage or negative healing, clamped to `[0, max_health]`.
    pub fn apply_damage(&mut self, damage: i32) {
        self.current_stats.health =
            (self.current_stats.health - damage).clamp(0, self.base_stats.health);
    }

    /// Wakes sleeping unit when hit by damage.
    pub fn on_attacked(&mut self) {
        let before = self.status_effects.len();
        self.status_effects
            .retain(|e| e.is_equipped || e.status_effect_type() != StatusEffectType::Sleep);
        if self.status_effects.len() != before {
            self.recalculate_stats();
        }
    }

    pub fn activate_skills(&self, rng: &mut impl Rng) -> Vec<SkillId> {
        let mut activated = Vec::new();
        for skill_id in self.unlocked_skills() {
            let skill = get_skill_def(skill_id);
            if skill.area_of_effect == AreaOfEffect::Equip || skill.skill_type == SkillType::Counter
            {
                continue;
            }
            let roll: f32 = rng.random::<f32>() + self.current_stats.skill_activation_rate_modifier;
            if roll < skill.activation_rate {
                activated.push(skill_id);
            }
        }
        activated
    }

    pub fn reset_turn_counter(&mut self, rng: &mut impl Rng) {
        if self.turn_counter <= 0 {
            if self.current_stats.can_randomize_turn_counter {
                self.turn_counter = rng.random_range(1..=self.max_turn_counter.max(1));
            } else {
                self.turn_counter = self.max_turn_counter;
            }
        }
    }
}

/// Result of applying a single skill to a single target unit.
#[derive(Debug, Clone, Default)]
pub struct SkillApplicationResult {
    pub damage_dealt: i32,
    pub absorbed_damage: i32,
    pub added_status_effects: Vec<StatusEffectId>,
    pub removed_status_types: Vec<StatusEffectType>,
}

/// Exact port of `SkillApplier.apply_skill`.
pub fn apply_skill_to_unit(
    caster_stats: &Stats,
    target: &mut UnitData,
    skill: &SkillDef,
    rng: &mut impl Rng,
) -> SkillApplicationResult {
    let mut result = SkillApplicationResult::default();

    if (skill.is_attack() || skill.is_healing()) && skill.primary_power > 0.0 {
        let base_dmg = calculate_damage(
            caster_stats,
            &target.current_stats,
            skill.primary_power,
            skill.primary_weapon_type,
            skill.primary_attribute,
        );
        let variance: f32 = rng.random_range(0.9..=1.1);
        let mut dmg = (base_dmg as f32 * variance) as i32;
        if skill.is_healing() {
            dmg = -dmg * 3;
        }
        let absorbed = (skill.absorb_rate * dmg as f32) as i32;
        result.damage_dealt = dmg;
        result.absorbed_damage = absorbed.max(0);
        target.apply_damage(dmg);
        if dmg > 0 {
            target.on_attacked();
        }
    }

    let mut has_modified_stats = false;

    if skill.has_status_effects() {
        let can_inflict =
            skill.is_equipped() || rng.random::<f32>() < skill.status_effect_infliction_rate;
        if can_inflict {
            for &se_id in &skill.status_effects {
                let se_def = get_status_effect_def(se_id);
                let applies = se_def.is_buff()
                    || rng.random::<f32>()
                        < target
                            .current_stats
                            .get_vulnerability(se_def.status_effect_type);
                if applies {
                    target.status_effects.push(ActiveStatusEffect::new(
                        se_id,
                        caster_stats,
                        skill.is_equipped(),
                    ));
                    result.added_status_effects.push(se_id);
                    has_modified_stats = true;
                }
            }
        }
    }

    if skill.can_cure_status_effects() {
        let mut removed_types = Vec::new();
        target.status_effects.retain(|e| {
            if !e.is_equipped && skill.cured_status_effects.contains(&e.status_effect_type()) {
                removed_types.push(e.status_effect_type());
                false
            } else {
                true
            }
        });
        if !removed_types.is_empty() {
            result.removed_status_types = removed_types;
            has_modified_stats = true;
        }
    }

    if has_modified_stats {
        target.recalculate_stats();
    }

    result
}

/// Inflict end-of-turn status effects of a specific type on a unit (port of `SkillApplier.inflict`).
pub fn inflict_status_effect_type(
    target: &mut UnitData,
    effect_type: StatusEffectType,
    rng: &mut impl Rng,
) -> (i32, bool) {
    let mut accumulated_damage = 0;
    for effect in &mut target.status_effects {
        if effect.status_effect_type() == effect_type {
            accumulated_damage += effect.calculate_damage(rng);
            effect.tick();
        }
    }
    if accumulated_damage != 0 {
        target.apply_damage(accumulated_damage);
    }

    let before = target.status_effects.len();
    target
        .status_effects
        .retain(|e| !(e.status_effect_type() == effect_type && e.is_done()));
    let expired = target.status_effects.len() != before;
    if expired {
        target.recalculate_stats();
    }

    (accumulated_damage, expired)
}

#[derive(Debug, Clone)]
pub struct Pincer {
    pub pincering_units: [UnitId; 2],
    pub pincered_units: Vec<UnitId>,
    /// Map from pincering unit -> list of chain levels (each level is a list of chained units).
    pub chain_families: HashMap<UnitId, Vec<Vec<UnitId>>>,
    pub orientation: PincerOrientation,
    pub start_cell: IVec2,
    pub end_cell: IVec2,
}

impl Pincer {
    /// Exact port of `Pincer.size()`.
    pub fn size(&self, units: &HashMap<UnitId, UnitData>) -> usize {
        let mut modifier = 0usize;
        for &uid in &self.pincered_units {
            if units.get(&uid).is_some_and(|u| u.is_2x2()) {
                modifier += 1;
            }
        }
        2 + self.pincered_units.len() + modifier
    }

    pub fn is_valid(&self, units: &HashMap<UnitId, UnitData>) -> bool {
        let any_pincered_alive = self
            .pincered_units
            .iter()
            .any(|uid| units.get(uid).is_some_and(|u| u.is_alive()));
        let both_pincering_alive = self
            .pincering_units
            .iter()
            .all(|uid| units.get(uid).is_some_and(|u| u.is_alive()));
        any_pincered_alive && both_pincering_alive
    }

    pub fn complete_chains(&self) -> Vec<Vec<UnitId>> {
        let mut chains = Vec::with_capacity(2);
        for &pincering_unit in &self.pincering_units {
            let mut complete = vec![pincering_unit];
            if let Some(levels) = self.chain_families.get(&pincering_unit) {
                for level in levels {
                    complete.extend_from_slice(level);
                }
            }
            chains.push(complete);
        }
        chains
    }

    pub fn queued_skill_units(&self) -> Vec<UnitId> {
        let mut out = vec![self.pincering_units[0], self.pincering_units[1]];
        for &pincering_unit in &self.pincering_units {
            if let Some(levels) = self.chain_families.get(&pincering_unit) {
                for level in levels {
                    out.extend_from_slice(level);
                }
            }
        }
        out
    }

    pub fn has_same_pincering_pair(&self, other: &Pincer) -> bool {
        let [a1, a2] = self.pincering_units;
        let [b1, b2] = other.pincering_units;
        (a1 == b1 && a2 == b2) || (a1 == b2 && a2 == b1)
    }
}

/// Exact port of `Pincerer.find_pincers`.
pub fn find_pincers(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    active_unit: UnitId,
) -> Vec<Pincer> {
    let Some(active) = units.get(&active_unit) else {
        return Vec::new();
    };
    let faction = active.faction;
    let mut leading_pincers = Vec::new();
    let mut other_pincers = Vec::new();

    // Horizontal: bottom to top (y = 0..height), left to right
    for y in 0..GRID_HEIGHT {
        let mut x = 0;
        while x < GRID_WIDTH {
            if let Some(pincer) = check_neighbors_for_pincer(
                grid,
                units,
                IVec2::new(x, y),
                faction,
                Direction::Right,
                PincerOrientation::Horizontal,
            ) {
                x += (pincer.size(units) as i32) - 1;
                push_pincer(
                    active_unit,
                    &mut leading_pincers,
                    &mut other_pincers,
                    pincer,
                );
            } else {
                x += 1;
            }
        }
    }

    // Vertical: left to right (x = 0..width), bottom to top (y = 0..height)
    for x in 0..GRID_WIDTH {
        let mut y = 0;
        while y < GRID_HEIGHT {
            if let Some(pincer) = check_neighbors_for_pincer(
                grid,
                units,
                IVec2::new(x, y),
                faction,
                Direction::Up,
                PincerOrientation::Vertical,
            ) {
                y += (pincer.size(units) as i32) - 1;
                push_pincer(
                    active_unit,
                    &mut leading_pincers,
                    &mut other_pincers,
                    pincer,
                );
            } else {
                y += 1;
            }
        }
    }

    // Corners
    let corner_orientations = [
        (IVec2::new(0, 0), PincerOrientation::BottomLeftCorner),
        (
            IVec2::new(GRID_WIDTH - 1, 0),
            PincerOrientation::BottomRightCorner,
        ),
        (
            IVec2::new(0, GRID_HEIGHT - 1),
            PincerOrientation::TopLeftCorner,
        ),
        (
            IVec2::new(GRID_WIDTH - 1, GRID_HEIGHT - 1),
            PincerOrientation::TopRightCorner,
        ),
    ];

    for (corner, orientation) in corner_orientations {
        if let Some(pincer) = find_corner_pincer(grid, units, corner, faction, orientation) {
            push_pincer(
                active_unit,
                &mut leading_pincers,
                &mut other_pincers,
                pincer,
            );
        }
    }

    leading_pincers.extend(other_pincers);
    leading_pincers
}

fn push_pincer(
    active_unit: UnitId,
    leading: &mut Vec<Pincer>,
    others: &mut Vec<Pincer>,
    pincer: Pincer,
) {
    if pincer.pincering_units.contains(&active_unit) {
        leading.push(pincer);
    } else {
        others.push(pincer);
    }
}

fn check_neighbors_for_pincer(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    start: IVec2,
    faction: Faction,
    direction: Direction,
    orientation: PincerOrientation,
) -> Option<Pincer> {
    let start_uid = grid.unit_at(start)?;
    let start_unit = units.get(&start_uid)?;
    if !start_unit.can_act() || !start_unit.faction.is_ally(faction) {
        return None;
    }

    let mut pincered = Vec::new();
    let mut cursor = BattleGrid::neighbor(start, direction);

    while let Some(c) = cursor {
        let next_uid = grid.unit_at(c)?;
        let next_unit = units.get(&next_uid)?;

        if next_unit.faction.is_enemy(faction) {
            if !pincered.contains(&next_uid) {
                pincered.push(next_uid);
            }
            cursor = BattleGrid::neighbor(c, direction);
        } else {
            if !pincered.is_empty() && next_unit.can_act() {
                return Some(Pincer {
                    pincering_units: [start_uid, next_uid],
                    pincered_units: pincered,
                    chain_families: HashMap::new(),
                    orientation,
                    start_cell: start,
                    end_cell: c,
                });
            }
            return None;
        }
    }
    None
}

fn find_corner_pincer(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    corner: IVec2,
    faction: Faction,
    orientation: PincerOrientation,
) -> Option<Pincer> {
    let corner_uid = grid.unit_at(corner)?;
    let corner_unit = units.get(&corner_uid)?;
    if !corner_unit.faction.is_enemy(faction) {
        return None;
    }

    let neighbors = BattleGrid::neighbors(corner);
    if neighbors.len() != 2 {
        return None;
    }
    let u0 = grid.unit_at(neighbors[0])?;
    let u1 = grid.unit_at(neighbors[1])?;
    let d0 = units.get(&u0)?;
    let d1 = units.get(&u1)?;

    if d0.faction.is_ally(faction) && d0.can_act() && d1.faction.is_ally(faction) && d1.can_act() {
        Some(Pincer {
            pincering_units: [u0, u1],
            pincered_units: vec![corner_uid],
            chain_families: HashMap::new(),
            orientation,
            start_cell: neighbors[0],
            end_cell: neighbors[1],
        })
    } else {
        None
    }
}

/// Exact port of `Pincerer.find_chains`.
pub fn populate_chains(grid: &BattleGrid, units: &HashMap<UnitId, UnitData>, pincer: &mut Pincer) {
    let faction = units[&pincer.pincering_units[0]].faction;
    let mut chain_families: HashMap<UnitId, Vec<Vec<UnitId>>> = HashMap::new();
    for &u in &pincer.pincering_units {
        chain_families.insert(u, Vec::new());
    }

    for (cell, owner) in [
        (pincer.start_cell, pincer.pincering_units[0]),
        (pincer.end_cell, pincer.pincering_units[1]),
    ] {
        for dir in [
            Direction::Right,
            Direction::Left,
            Direction::Up,
            Direction::Down,
        ] {
            find_chain_ray(grid, units, cell, owner, dir, &mut chain_families, faction);
        }
    }

    pincer.chain_families = chain_families;
}

pub fn find_chain_ray(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    start_cell: IVec2,
    owner_unit: UnitId,
    direction: Direction,
    chain_families: &mut HashMap<UnitId, Vec<Vec<UnitId>>>,
    faction: Faction,
) {
    let mut cursor = BattleGrid::neighbor(start_cell, direction);
    let mut chain_level = 0usize;

    while let Some(c) = cursor {
        if let Some(uid) = grid.unit_at(c) {
            let Some(u) = units.get(&uid) else {
                break;
            };
            if u.faction.is_ally(faction) && u.can_act() {
                let already_chained = chain_families
                    .values()
                    .any(|chains| chains.iter().any(|ch| ch.contains(&uid)));
                let chains = chain_families.entry(owner_unit).or_default();
                if chains.len() <= chain_level {
                    chains.push(Vec::new());
                }
                if !already_chained && uid != owner_unit {
                    chains[chain_level].push(uid);
                    chain_level += 1;
                }
            } else {
                break;
            }
        }
        cursor = BattleGrid::neighbor(c, direction);
    }
}

/// Returns all chained units reachable in 4 cardinal rays from `(unit, cell)` for preview animations.
pub fn find_possible_chained_units(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    unit: UnitId,
    cell: IVec2,
) -> Vec<UnitId> {
    let Some(u) = units.get(&unit) else {
        return Vec::new();
    };
    if u.faction != Faction::Player {
        return Vec::new();
    }
    let mut families = HashMap::new();
    families.insert(unit, Vec::new());
    for dir in [
        Direction::Right,
        Direction::Left,
        Direction::Up,
        Direction::Down,
    ] {
        find_chain_ray(grid, units, cell, unit, dir, &mut families, u.faction);
    }
    let mut out = Vec::new();
    for chains in families.values() {
        for ch in chains {
            out.extend_from_slice(ch);
        }
    }
    out
}

/// Returns endpoints of chain preview lines from `cell` (port of `ChainPreviewer.update_preview`).
pub fn find_chain_preview_endpoints(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    unit: UnitId,
    cell: IVec2,
) -> Vec<IVec2> {
    let Some(u) = units.get(&unit) else {
        return Vec::new();
    };
    if u.faction != Faction::Player {
        return Vec::new();
    }
    let mut endpoints = Vec::new();
    for dir in Direction::ALL {
        let mut cursor = BattleGrid::neighbor(cell, dir);
        let mut last_ally = None;
        while let Some(c) = cursor {
            if let Some(other_id) = grid.unit_at(c)
                && let Some(other) = units.get(&other_id)
            {
                if other.faction.is_ally(u.faction) {
                    if other.can_act() && other_id != unit {
                        last_ally = Some(c);
                    }
                } else {
                    break;
                }
            }
            cursor = BattleGrid::neighbor(c, dir);
        }
        if let Some(end) = last_ally {
            endpoints.push(end);
        }
    }
    endpoints
}

/// Exact port of `BoardUtils.find_area_of_effect_target_cells`.
#[allow(clippy::too_many_arguments)]
pub fn find_aoe_target_cells(
    caster: &UnitData,
    start_cell: IVec2,
    skill: &SkillDef,
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    pincered_units: &[UnitId],
    chain: &[UnitId],
    allies: &[UnitId],
    enemies: &[UnitId],
    can_filter_cells: bool,
    rng: &mut impl Rng,
) -> Vec<IVec2> {
    let mut target_cells = Vec::new();
    if caster.is_2x2()
        && !skill.is_targeted_individually()
        && skill.area_of_effect != AreaOfEffect::Random
    {
        for area_cell in BattleGrid::cells_in_2x2_area(start_cell) {
            target_cells.extend(find_aoe_from_cell(
                area_cell,
                skill,
                units,
                pincered_units,
                chain,
                allies,
                enemies,
                rng,
            ));
        }
    } else {
        target_cells = find_aoe_from_cell(
            start_cell,
            skill,
            units,
            pincered_units,
            chain,
            allies,
            enemies,
            rng,
        );
    }

    if can_filter_cells {
        filter_cells(caster.faction, skill, &target_cells, grid, units)
    } else {
        dedup_cells(target_cells)
    }
}

#[allow(clippy::too_many_arguments)]
fn find_aoe_from_cell(
    cell: IVec2,
    skill: &SkillDef,
    units: &HashMap<UnitId, UnitData>,
    pincered_units: &[UnitId],
    chain: &[UnitId],
    allies: &[UnitId],
    enemies: &[UnitId],
    rng: &mut impl Rng,
) -> Vec<IVec2> {
    let size = skill.area_of_effect_size;
    match skill.area_of_effect {
        AreaOfEffect::None | AreaOfEffect::Pincer => units_to_cells(units, pincered_units),
        AreaOfEffect::AreaX => {
            let mut out = Vec::new();
            for x in (cell.x - size)..=(cell.x + size) {
                for y in (cell.y - size)..=(cell.y + size) {
                    let c = IVec2::new(x, y);
                    if BattleGrid::in_bounds(c) {
                        out.push(c);
                    }
                }
            }
            out
        }
        AreaOfEffect::CrossX => {
            let mut out = horizontal_x_cells(cell, size);
            out.extend(vertical_x_cells(cell, size));
            out
        }
        AreaOfEffect::SelfOnly => vec![cell],
        AreaOfEffect::HorizontalX => horizontal_x_cells(cell, size),
        AreaOfEffect::VerticalX => vertical_x_cells(cell, size),
        AreaOfEffect::RowsX => {
            let half = size / 2;
            let start = if size % 2 == 0 {
                cell.y - half + 1
            } else {
                cell.y - half
            };
            let end = cell.y + half;
            let mut out = Vec::new();
            for x in 0..GRID_WIDTH {
                for y in start..=end {
                    let c = IVec2::new(x, y);
                    if BattleGrid::in_bounds(c) {
                        out.push(c);
                    }
                }
            }
            out
        }
        AreaOfEffect::ColumnsX => {
            let half = size / 2;
            let start = if size % 2 == 0 {
                cell.x - half + 1
            } else {
                cell.x - half
            };
            let end = cell.x + half;
            let mut out = Vec::new();
            for x in start..=end {
                for y in 0..GRID_HEIGHT {
                    let c = IVec2::new(x, y);
                    if BattleGrid::in_bounds(c) {
                        out.push(c);
                    }
                }
            }
            out
        }
        AreaOfEffect::Chain => units_to_cells(units, chain),
        AreaOfEffect::All => {
            let mut all = Vec::with_capacity(allies.len() + enemies.len());
            all.extend_from_slice(allies);
            all.extend_from_slice(enemies);
            units_to_cells(units, &all)
        }
        AreaOfEffect::Remote => {
            let mut shuffled = enemies.to_vec();
            shuffled.shuffle(rng);
            let take = (size.max(1) as usize).min(shuffled.len());
            units_to_cells(units, &shuffled[..take])
        }
        AreaOfEffect::Random => {
            let mut all = BattleGrid::all_coords();
            all.shuffle(rng);
            let take = (size.max(1) as usize).min(all.len());
            all.truncate(take);
            all
        }
        AreaOfEffect::Equip => vec![cell],
    }
}

fn horizontal_x_cells(start: IVec2, size: i32) -> Vec<IVec2> {
    let mut out = Vec::new();
    for x in (start.x - size)..=(start.x + size) {
        let c = IVec2::new(x, start.y);
        if BattleGrid::in_bounds(c) {
            out.push(c);
        }
    }
    out
}

fn vertical_x_cells(start: IVec2, size: i32) -> Vec<IVec2> {
    let mut out = Vec::new();
    for y in (start.y - size)..=(start.y + size) {
        let c = IVec2::new(start.x, y);
        if BattleGrid::in_bounds(c) {
            out.push(c);
        }
    }
    out
}

fn units_to_cells(units: &HashMap<UnitId, UnitData>, list: &[UnitId]) -> Vec<IVec2> {
    list.iter()
        .filter_map(|id| units.get(id).map(|u| u.cell))
        .collect()
}

pub fn filter_cells(
    caster_faction: Faction,
    skill: &SkillDef,
    target_cells: &[IVec2],
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
) -> Vec<IVec2> {
    let mut out = Vec::new();
    for &c in target_cells {
        let keep = match grid.unit_at(c).and_then(|uid| units.get(&uid)) {
            None => true,
            Some(u) => {
                if skill.is_enemy_targeted() {
                    u.faction.is_enemy(caster_faction)
                } else {
                    u.faction.is_ally(caster_faction)
                }
            }
        };
        if keep && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

fn dedup_cells(cells: Vec<IVec2>) -> Vec<IVec2> {
    let mut out = Vec::new();
    for c in cells {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Exact port of `Pusher.push_unit`: computes destination cell and updates grid + unit cell.
/// Returns `Some((pushed_unit_id, destination_cell))` if a unit was pushed.
pub fn push_unit_from_cell(
    grid: &mut BattleGrid,
    units: &mut HashMap<UnitId, UnitData>,
    incoming_cell: IVec2,
    pushed_cell: IVec2,
) -> Option<(UnitId, IVec2)> {
    let uid = grid.unit_at(pushed_cell)?;
    if units.get(&uid)?.is_2x2() {
        return None;
    }

    let delta = (pushed_cell - incoming_cell).as_vec2();
    let initial_dir = Direction::from_grid_delta(delta.x, delta.y);
    let mut dir = initial_dir;

    let mut dest = BattleGrid::neighbor(pushed_cell, dir).filter(|&c| grid.unit_at(c).is_none());
    while dest.is_none() {
        dir = dir.next_clockwise();
        if dir == initial_dir {
            break;
        }
        dest = BattleGrid::neighbor(pushed_cell, dir).filter(|&c| grid.unit_at(c).is_none());
    }

    if dest.is_none() {
        dest = find_closest_free_cell(grid, pushed_cell);
    }

    let target = dest?;
    grid.set_unit(pushed_cell, None);
    grid.set_unit(target, Some(uid));
    if let Some(u) = units.get_mut(&uid) {
        u.cell = target;
    }
    Some((uid, target))
}

pub fn find_closest_free_cell(grid: &BattleGrid, start: IVec2) -> Option<IVec2> {
    let mut queue = VecDeque::new();
    let mut visited = HashSet::new();
    queue.push_back(start);
    visited.insert(start);

    while let Some(node) = queue.pop_front() {
        for n in BattleGrid::neighbors(node) {
            if visited.insert(n) {
                if grid.unit_at(n).is_none() {
                    return Some(n);
                }
                queue.push_back(n);
            }
        }
    }
    None
}

/// Exact port of `BoardUtils.build_navigation_graph`.
pub fn build_navigation_graph(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    unit: &UnitData,
    movement_range: i32,
) -> HashMap<IVec2, Vec<IVec2>> {
    let start_cell = if grid.unit_at(unit.cell) == Some(unit.id) {
        unit.cell
    } else {
        grid.find_unit_anchor(unit.id).unwrap_or(unit.cell)
    };

    let mut queue = VecDeque::new();
    let mut discovered: HashMap<IVec2, i32> = HashMap::new();
    let mut graph: HashMap<IVec2, Vec<IVec2>> = HashMap::new();

    queue.push_back(start_cell);
    discovered.insert(start_cell, 0);

    while let Some(node) = queue.pop_front() {
        graph.entry(node).or_default();
        let node_dist = discovered[&node];
        for neighbor in BattleGrid::neighbors(node) {
            let dist = node_dist + 1;
            let reachable = can_reach_cell(grid, units, neighbor, dist, movement_range, unit);
            if let std::collections::hash_map::Entry::Vacant(e) = discovered.entry(neighbor) {
                e.insert(dist);
                if reachable {
                    graph.entry(node).or_default().push(neighbor);
                    queue.push_back(neighbor);
                }
            } else if reachable {
                graph.entry(node).or_default().push(neighbor);
            }
        }
    }
    graph
}

fn can_reach_cell(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    cell: IVec2,
    distance: i32,
    movement_range: i32,
    unit: &UnitData,
) -> bool {
    if distance > movement_range {
        return false;
    }
    if unit.is_2x2() && BattleGrid::cells_in_2x2_area(cell).is_empty() {
        return false;
    }
    match grid.unit_at(cell) {
        None => true,
        Some(other_id) => {
            if unit.is_2x2() {
                true
            } else if let Some(other) = units.get(&other_id) {
                other.faction.is_ally(unit.faction) && !other.is_2x2()
            } else {
                false
            }
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct AStarNode {
    priority: i32,
    cell: IVec2,
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.priority.cmp(&self.priority)
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Exact port of `BoardUtils.find_path` (returns cell coordinates from start to target inclusive).
pub fn find_path(
    grid: &BattleGrid,
    units: &HashMap<UnitId, UnitData>,
    nav_graph: &HashMap<IVec2, Vec<IVec2>>,
    unit: &UnitData,
    mut target_cell: IVec2,
    excluded_cells: &HashSet<IVec2>,
) -> Vec<IVec2> {
    let start_cell = if grid.unit_at(unit.cell) == Some(unit.id) {
        unit.cell
    } else {
        grid.find_unit_anchor(unit.id).unwrap_or(unit.cell)
    };

    if !unit.is_2x2() && !nav_graph.contains_key(&target_cell) {
        return Vec::new();
    }

    let mut discovered: HashMap<IVec2, i32> = HashMap::new();
    let mut parent: HashMap<IVec2, Option<IVec2>> = HashMap::new();
    let mut heap = BinaryHeap::new();

    discovered.insert(start_cell, 0);
    parent.insert(start_cell, None);
    heap.push(AStarNode {
        priority: 0,
        cell: start_cell,
    });

    while let Some(AStarNode { cell: node, .. }) = heap.pop() {
        if node == target_cell {
            break;
        }
        if unit.is_2x2()
            && BattleGrid::cells_in_2x2_area(node).contains(&target_cell)
            && (is_cell_excluded(target_cell, unit, excluded_cells)
                || !nav_graph.contains_key(&target_cell))
        {
            target_cell = node;
            break;
        }

        if let Some(neighbors) = nav_graph.get(&node) {
            for &neighbor in neighbors {
                let mut dist = discovered[&node] + 1;
                if let Some(other_id) = grid.unit_at(neighbor)
                    && let Some(other) = units.get(&other_id)
                    && other.faction.is_ally(unit.faction)
                {
                    dist += 2; // Discourage swapping
                }
                let better = discovered.get(&neighbor).is_none_or(|&prev| dist < prev);
                if better && !is_cell_excluded(neighbor, unit, excluded_cells) {
                    discovered.insert(neighbor, dist);
                    let h = BattleGrid::manhattan(target_cell, neighbor) * 100;
                    heap.push(AStarNode {
                        priority: dist + h,
                        cell: neighbor,
                    });
                    parent.insert(neighbor, Some(node));
                }
            }
        }
    }

    if !parent.contains_key(&target_cell) {
        return Vec::new();
    }

    let mut path = Vec::new();
    let mut cur = Some(target_cell);
    while let Some(c) = cur {
        path.push(c);
        cur = parent.get(&c).copied().flatten();
    }
    path.reverse();
    path
}

fn is_cell_excluded(cell: IVec2, unit: &UnitData, excluded: &HashSet<IVec2>) -> bool {
    if !unit.is_2x2() {
        excluded.contains(&cell)
    } else {
        BattleGrid::cells_in_2x2_area(cell)
            .iter()
            .any(|c| excluded.contains(c))
    }
}

/// Checks if a single action's conditions pass (used by `ai.rs`).
pub fn condition_counter_valid(
    turn_offset: i32,
    turn_steps: i32,
    counter: i32,
    current_turn: i32,
) -> bool {
    turn_offset + counter * turn_steps == current_turn
}

pub fn has_valid_action_cell(action: &AiActionSpec) -> bool {
    action.target_cell.is_some()
}
