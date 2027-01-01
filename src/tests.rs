use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use bevy::prelude::*;
use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::battle::ai::{EnemyAiState, EnemyDecision, decide_enemy_action};
use crate::battle::grid::{
    BattleGrid, UnitId, board_local_to_cell, board_local_to_world, cell_to_board_local,
    cell_to_world, world_to_board_local,
};
use crate::battle::logic::{
    UnitData, apply_skill_to_unit, build_navigation_graph, find_aoe_target_cells, find_path,
    find_pincers, inflict_status_effect_type, populate_chains, push_unit_from_cell,
};
use crate::data::battle::{Direction, PincerOrientation};
use crate::data::chapters::{ChapterId, EnemyArchetype, get_battle_def};
use crate::data::characters::{CharacterId, get_character_def};
use crate::data::skills::{SkillId, get_skill_def};
use crate::data::stats::{Attribute, Stats, calculate_damage, get_weapon_type_advantage};
use crate::data::status_effects::{StatusEffectId, StatusEffectType};
use crate::data::weapons::WeaponType;
use crate::localization::{Locale, Localization};
use crate::save_data::SaveData;

#[test]
fn stats_match_godot_formulas_exactly() {
    let orbling = get_character_def(CharacterId::HaniwaOrbling).compute_stats(10);
    assert_eq!(orbling.health, 1188);
    assert_eq!(orbling.attack, 59);
    assert_eq!(orbling.defense, 36);
    assert_eq!(orbling.spiritual_attack, 1);
    assert_eq!(orbling.spiritual_defense, 99);

    let dracorin = get_character_def(CharacterId::Dracorin).compute_stats(10);
    assert_eq!(dracorin.health, 1620);
    assert_eq!(dracorin.attack, 72);
    assert_eq!(dracorin.defense, 46);
    assert_eq!(dracorin.spiritual_attack, 2);
    assert_eq!(dracorin.spiritual_defense, 144);

    let training = get_character_def(CharacterId::TrainingOrbling).compute_stats(5);
    assert_eq!(training.health, 150);
    assert_eq!(training.attack, 5);
    assert_eq!(training.defense, 5);

    let boss = get_character_def(CharacterId::TrainingBoss).compute_stats(10);
    assert_eq!(boss.health, 15000);
    assert_eq!(boss.attack, 50);
    assert_eq!(boss.defense, 40);
    assert_eq!(boss.spiritual_attack, 10);
    assert_eq!(boss.spiritual_defense, 60);
}

#[test]
fn weapon_triangle_and_damage_formula() {
    assert_eq!(
        get_weapon_type_advantage(WeaponType::Sword, WeaponType::Gun),
        2.0
    );
    assert_eq!(
        get_weapon_type_advantage(WeaponType::Gun, WeaponType::Spear),
        2.0
    );
    assert_eq!(
        get_weapon_type_advantage(WeaponType::Spear, WeaponType::Sword),
        2.0
    );
    assert_eq!(
        get_weapon_type_advantage(WeaponType::Sword, WeaponType::Spear),
        0.8
    );
    assert_eq!(
        get_weapon_type_advantage(WeaponType::Sword, WeaponType::Sword),
        1.0
    );
    assert_eq!(
        get_weapon_type_advantage(WeaponType::Staff, WeaponType::Sword),
        1.0
    );

    let saki = Stats::from_character(get_character_def(CharacterId::Saki), 10); // Gun, ATK=70
    let dracorin = Stats::from_character(get_character_def(CharacterId::Dracorin), 10); // Spear, DEF=46
    // Gun beats Spear -> 2.0x: int(1.57 * 1.0 * 70 * 70 / 46 * 2.0) = int(334.478) = 334
    let dmg = calculate_damage(&saki, &dracorin, 1.0, WeaponType::Gun, Attribute::None);
    assert_eq!(dmg, 334);
}

#[test]
fn coordinate_roundtrip() {
    for y in 0..8 {
        for x in 0..6 {
            let c = IVec2::new(x, y);
            let world = cell_to_world(c);
            let local = world_to_board_local(world);
            assert!((local - cell_to_board_local(c)).length() < 0.001);
            assert_eq!(board_local_to_cell(local), c);
            assert!((board_local_to_world(local) - world).length() < 0.001);
            assert_eq!(crate::battle::grid::world_to_cell_checked(world), Some(c));
        }
    }

    // Verify bottom-to-top y axis: y == 0 is at the bottom, y == 7 is at the top.
    assert!(cell_to_world(IVec2::new(0, 0)).y < cell_to_world(IVec2::new(0, 7)).y);
    assert!(cell_to_board_local(IVec2::new(0, 0)).y < cell_to_board_local(IVec2::new(0, 7)).y);
    assert_eq!(Direction::Up.grid_delta(), (0, 1));
    assert_eq!(Direction::Down.grid_delta(), (0, -1));
    assert_eq!(Direction::from_grid_delta(0.0, 1.0), Direction::Up);
    assert_eq!(Direction::from_grid_delta(0.0, -1.0), Direction::Down);
    assert_eq!(
        BattleGrid::corners(),
        [
            IVec2::new(0, 0),
            IVec2::new(5, 0),
            IVec2::new(0, 7),
            IVec2::new(5, 7),
        ]
    );
}

#[test]
fn horizontal_vertical_corner_and_2x2_pincers_with_chains() {
    let mut grid = BattleGrid::new();
    let mut units = HashMap::new();

    // Horizontal pincer: P1 at (1,3), E1 at (2,3), E2 at (3,3), P2 at (4,3), chained P3 at (4,1)
    let p1 = UnitId(1);
    let p2 = UnitId(2);
    let p3 = UnitId(3);
    let e1 = UnitId(10);
    let e2 = UnitId(11);

    let u_p1 = UnitData::new_player(p1, CharacterId::Yachie, 10, IVec2::new(1, 3));
    let u_p2 = UnitData::new_player(p2, CharacterId::Saki, 10, IVec2::new(4, 3));
    let u_p3 = UnitData::new_player(p3, CharacterId::OtterSpirit, 10, IVec2::new(4, 1));
    let ai_spec = EnemyArchetype::HaniwaOrbling.ai_spec();
    let u_e1 = UnitData::new_enemy(
        e1,
        EnemyArchetype::HaniwaOrbling,
        10,
        IVec2::new(2, 3),
        1,
        &ai_spec,
    );
    let u_e2 = UnitData::new_enemy(
        e2,
        EnemyArchetype::HaniwaOrbling,
        10,
        IVec2::new(3, 3),
        1,
        &ai_spec,
    );

    for u in [&u_p1, &u_p2, &u_p3, &u_e1, &u_e2] {
        grid.set_unit(u.cell, Some(u.id));
        units.insert(u.id, u.clone());
    }

    let mut pincers = find_pincers(&grid, &units, p1);
    assert_eq!(pincers.len(), 1);
    assert_eq!(pincers[0].orientation, PincerOrientation::Horizontal);
    assert_eq!(pincers[0].pincering_units, [p1, p2]);
    assert_eq!(pincers[0].pincered_units, vec![e1, e2]);
    assert_eq!(pincers[0].size(&units), 4);

    populate_chains(&grid, &units, &mut pincers[0]);
    let chains = pincers[0].complete_chains();
    assert!(
        chains[1].contains(&p3),
        "P3 at (4,1) should chain vertically with P2 at (4,3)"
    );

    // Bottom-left corner pincer: E3 at (0,0), P4 at (1,0), P5 at (0,1)
    let p4 = UnitId(4);
    let p5 = UnitId(5);
    let e3 = UnitId(12);
    for u in [
        UnitData::new_player(p4, CharacterId::Yuuma, 10, IVec2::new(1, 0)),
        UnitData::new_player(p5, CharacterId::WolfSpirit, 10, IVec2::new(0, 1)),
        UnitData::new_enemy(
            e3,
            EnemyArchetype::HaniwaOrbling,
            10,
            IVec2::new(0, 0),
            1,
            &ai_spec,
        ),
    ] {
        grid.set_unit(u.cell, Some(u.id));
        units.insert(u.id, u);
    }

    let corner_pincers = find_pincers(&grid, &units, p4);
    assert_eq!(corner_pincers.len(), 2);
    // Leading pincer (containing active_unit p4) must come FIRST!
    assert_eq!(
        corner_pincers[0].orientation,
        PincerOrientation::BottomLeftCorner
    );
    assert_eq!(corner_pincers[0].pincered_units, vec![e3]);

    // Vertical pincer (bottom to top) and top-left corner pincer at (0,7)
    let mut vgrid = BattleGrid::new();
    let mut vunits = HashMap::new();
    let vp1 = UnitId(21);
    let vp2 = UnitId(22);
    let ve1 = UnitId(23);
    let tp1 = UnitId(24);
    let tp2 = UnitId(25);
    let te1 = UnitId(26);
    for u in [
        UnitData::new_player(vp1, CharacterId::Yachie, 10, IVec2::new(2, 1)),
        UnitData::new_enemy(
            ve1,
            EnemyArchetype::HaniwaOrbling,
            10,
            IVec2::new(2, 2),
            1,
            &ai_spec,
        ),
        UnitData::new_player(vp2, CharacterId::Saki, 10, IVec2::new(2, 3)),
        UnitData::new_enemy(
            te1,
            EnemyArchetype::HaniwaOrbling,
            10,
            IVec2::new(0, 7),
            1,
            &ai_spec,
        ),
        UnitData::new_player(tp1, CharacterId::Yuuma, 10, IVec2::new(1, 7)),
        UnitData::new_player(tp2, CharacterId::WolfSpirit, 10, IVec2::new(0, 6)),
    ] {
        vgrid.set_unit(u.cell, Some(u.id));
        vunits.insert(u.id, u);
    }
    let vpincers = find_pincers(&vgrid, &vunits, vp1);
    assert_eq!(vpincers.len(), 2);
    assert_eq!(vpincers[0].orientation, PincerOrientation::Vertical);
    assert_eq!(vpincers[0].start_cell, IVec2::new(2, 1));
    assert_eq!(vpincers[0].end_cell, IVec2::new(2, 3));
    assert_eq!(vpincers[0].pincered_units, vec![ve1]);
    assert_eq!(vpincers[1].orientation, PincerOrientation::TopLeftCorner);
    assert_eq!(vpincers[1].pincered_units, vec![te1]);

    // 2x2 Boss pincer test: Boss anchored at bottom-left (2,5) occupies (2,5),(3,5),(2,6),(3,6),
    // players at (1,5) and (4,5)
    let mut bgrid = BattleGrid::new();
    let mut bunits = HashMap::new();
    let bp1 = UnitId(1);
    let bp2 = UnitId(2);
    let boss_id = UnitId(99);
    let boss_ai = EnemyArchetype::TestBoss.ai_spec();
    let boss = UnitData::new_enemy(
        boss_id,
        EnemyArchetype::TestBoss,
        10,
        IVec2::new(2, 5),
        1,
        &boss_ai,
    );
    for c in BattleGrid::cells_in_2x2_area(boss.cell) {
        bgrid.set_unit(c, Some(boss_id));
    }
    let up1 = UnitData::new_player(bp1, CharacterId::Yachie, 10, IVec2::new(1, 5));
    let up2 = UnitData::new_player(bp2, CharacterId::Saki, 10, IVec2::new(4, 5));
    bgrid.set_unit(up1.cell, Some(bp1));
    bgrid.set_unit(up2.cell, Some(bp2));
    bunits.insert(bp1, up1);
    bunits.insert(bp2, up2);
    bunits.insert(boss_id, boss);

    let bpincers = find_pincers(&bgrid, &bunits, bp1);
    assert_eq!(bpincers.len(), 1);
    assert_eq!(bpincers[0].pincered_units, vec![boss_id]);
    assert_eq!(bpincers[0].size(&bunits), 4); // 2 players + 1 boss + 1 size_modifier for 2x2!
}

#[test]
fn aoe_shapes_and_pusher() {
    let mut grid = BattleGrid::new();
    let mut units = HashMap::new();
    let mut rng = StdRng::seed_from_u64(42);

    let p1 = UnitId(1);
    let u1 = UnitData::new_player(p1, CharacterId::Yachie, 10, IVec2::new(2, 3));
    grid.set_unit(u1.cell, Some(p1));
    units.insert(p1, u1.clone());

    // AreaX(1) around (2,3) => 3x3 = 9 cells (without filtering)
    let circle = find_aoe_target_cells(
        &u1,
        u1.cell,
        get_skill_def(SkillId::CircleSlash),
        &grid,
        &units,
        &[],
        &[],
        &[p1],
        &[],
        false,
        &mut rng,
    );
    assert_eq!(circle.len(), 9);

    // RowsX(1) at y=3 => full 6-wide row
    let row = find_aoe_target_cells(
        &u1,
        u1.cell,
        get_skill_def(SkillId::SweepRow),
        &grid,
        &units,
        &[],
        &[],
        &[p1],
        &[],
        false,
        &mut rng,
    );
    assert_eq!(row.len(), 6);

    // Pusher test: push unit at (2,3) coming from (1,3) -> moves right to (3,3)
    let pushed = push_unit_from_cell(&mut grid, &mut units, IVec2::new(1, 3), IVec2::new(2, 3));
    assert_eq!(pushed, Some((p1, IVec2::new(3, 3))));
    assert_eq!(grid.unit_at(IVec2::new(2, 3)), None);
    assert_eq!(grid.unit_at(IVec2::new(3, 3)), Some(p1));

    // Vertical pusher test (bottom-up): push unit at (3,3) coming from below (3,2) -> moves up to (3,4)
    let pushed_up = push_unit_from_cell(&mut grid, &mut units, IVec2::new(3, 2), IVec2::new(3, 3));
    assert_eq!(pushed_up, Some((p1, IVec2::new(3, 4))));
    assert_eq!(grid.unit_at(IVec2::new(3, 3)), None);
    assert_eq!(grid.unit_at(IVec2::new(3, 4)), Some(p1));
}

#[test]
fn status_effects_buffs_poison_sleep_and_cure() {
    let mut rng = StdRng::seed_from_u64(7);
    let caster = UnitData::new_player(UnitId(1), CharacterId::OtterSpirit, 10, IVec2::new(0, 0));
    let mut target = UnitData::new_player(UnitId(2), CharacterId::Yachie, 10, IVec2::new(1, 0));
    let base_atk = target.base_stats.attack;
    let base_def = target.base_stats.defense;

    // Apply Morale (+20% ATK & +20% DEF for 3 turns)
    let res = apply_skill_to_unit(
        &caster.current_stats,
        &mut target,
        get_skill_def(SkillId::Morale),
        &mut rng,
    );
    assert_eq!(res.added_status_effects.len(), 2);
    assert_eq!(
        target.current_stats.attack,
        base_atk + (base_atk as f32 * 0.2) as i32
    );
    assert_eq!(
        target.current_stats.defense,
        base_def + (base_def as f32 * 0.2) as i32
    );

    // Apply Sleep directly -> cannot act -> attacked -> wakes up!
    target
        .status_effects
        .push(crate::data::status_effects::ActiveStatusEffect::new(
            StatusEffectId::Sleep,
            &caster.current_stats,
            false,
        ));
    assert!(!target.can_act());
    target.on_attacked();
    assert!(target.can_act());

    // Poison ticks for 3 turns and expires
    target
        .status_effects
        .push(crate::data::status_effects::ActiveStatusEffect::new(
            StatusEffectId::Poison,
            &caster.current_stats,
            false,
        ));
    let hp_before = target.current_stats.health;
    let (dmg, expired) =
        inflict_status_effect_type(&mut target, StatusEffectType::Poison, &mut rng);
    assert!(dmg > 0);
    assert!(!expired);
    assert_eq!(target.current_stats.health, hp_before - dmg);

    // Antidote cures Poison immediately
    let cure = apply_skill_to_unit(
        &caster.current_stats,
        &mut target,
        get_skill_def(SkillId::Antidote),
        &mut rng,
    );
    assert_eq!(cure.removed_status_types, vec![StatusEffectType::Poison]);
    assert!(!target.has_status_effect(StatusEffectType::Poison));

    // Burn deals damage over 3 turns, is not cured by Antidote, and expires after 3 ticks
    let burn_effect = crate::data::status_effects::ActiveStatusEffect::new(
        StatusEffectId::Burn,
        &caster.current_stats,
        false,
    );
    assert_eq!(burn_effect.status_effect_type(), StatusEffectType::Burn);
    assert!(!burn_effect.def().is_buff());
    assert!(StatusEffectType::Burn.has_turn_delay());
    let mut loc = Localization::new(Locale::En);
    assert!(burn_effect.description(&loc).starts_with("Burn"));
    loc.set_locale(Locale::Es);
    assert!(burn_effect.description(&loc).starts_with("Quemadura"));

    target.status_effects.push(burn_effect);
    let cure_burn = apply_skill_to_unit(
        &caster.current_stats,
        &mut target,
        get_skill_def(SkillId::Antidote),
        &mut rng,
    );
    assert!(cure_burn.removed_status_types.is_empty());
    assert!(target.has_status_effect(StatusEffectType::Burn));

    for tick in 1..=3 {
        let hp_before = target.current_stats.health;
        let (dmg, expired) =
            inflict_status_effect_type(&mut target, StatusEffectType::Burn, &mut rng);
        assert!(dmg > 0);
        assert_eq!(target.current_stats.health, hp_before - dmg);
        assert_eq!(expired, tick == 3);
    }
    assert!(!target.has_status_effect(StatusEffectType::Burn));
}

#[test]
fn ai_pathfinding_and_coordinated_pincer() {
    let mut grid = BattleGrid::new();
    let mut units = HashMap::new();
    let mut ai_states = HashMap::new();
    let mut rng = StdRng::seed_from_u64(99);

    // Player at (2,3); Enemy 1 at (1,3) already on left; Enemy 2 at (4,2) should find path to (3,3) to pincer!
    let p1 = UnitId(1);
    let e1 = UnitId(10);
    let e2 = UnitId(11);
    let ai_spec = EnemyArchetype::HaniwaOrbling.ai_spec();

    let up1 = UnitData::new_player(p1, CharacterId::Yachie, 10, IVec2::new(2, 3));
    let ue1 = UnitData::new_enemy(
        e1,
        EnemyArchetype::HaniwaOrbling,
        10,
        IVec2::new(1, 3),
        2,
        &ai_spec,
    );
    let ue2 = UnitData::new_enemy(
        e2,
        EnemyArchetype::HaniwaOrbling,
        10,
        IVec2::new(4, 2),
        0,
        &ai_spec,
    );

    for u in [&up1, &ue1, &ue2] {
        grid.set_unit(u.cell, Some(u.id));
        units.insert(u.id, u.clone());
    }
    let mut st2 = EnemyAiState::new(ai_spec.clone());
    st2.selected_action = Some(1); // Action2 = Pincer
    ai_states.insert(e1, EnemyAiState::new(ai_spec));
    ai_states.insert(e2, st2);

    let nav = build_navigation_graph(&grid, &units, &ue2, ue2.current_stats.movement_range);
    let path = find_path(&grid, &units, &nav, &ue2, IVec2::new(3, 3), &HashSet::new());
    assert_eq!(path.first().copied(), Some(IVec2::new(4, 2)));
    assert_eq!(path.last().copied(), Some(IVec2::new(3, 3)));

    let decision = decide_enemy_action(
        e2,
        &grid,
        &units,
        &mut ai_states,
        &[e1, e2],
        &[p1],
        &[],
        &mut rng,
    );
    match decision {
        EnemyDecision::Move { path, .. } => {
            assert_eq!(path.last().copied(), Some(IVec2::new(3, 3)));
        }
        other => panic!("Expected Move to pincer cell (3,3), got {other:?}"),
    }
}

#[test]
fn localization_save_data_and_chapters() {
    let mut loc = Localization::new(Locale::En);
    assert_eq!(loc.tr("START"), "Start");
    assert_eq!(loc.tr("GREAVES_OF_CLAY"), "Greaves of Clay");
    assert_eq!(loc.tr("TEST_BATTLE"), "Test Battle");
    loc.set_locale(Locale::Es);
    assert_eq!(loc.tr("START"), "Comenzar");
    assert_eq!(loc.tr("GREAVES_OF_CLAY"), "Grebas de Arcilla");
    assert_eq!(loc.tr("TEST_BATTLE"), "Batalla de Prueba");

    let mut save = SaveData::default();
    assert_eq!(save.characters.len(), 9);
    assert_eq!(save.active_units, vec![0, 1, 2, 3, 4, 5]);
    save.swap_characters(Some(0), 6);
    assert_eq!(save.active_units[0], 6);
    save.remove_character(6);
    assert_eq!(save.active_units.len(), 5);
    save.swap_characters(None, 0);
    assert_eq!(save.active_units.len(), 6);

    // Verify legacy save JSON using "jobs" / "job_id" still deserializes cleanly.
    let json = serde_json::to_string(&save).expect("serialize SaveData");
    let legacy_json = json
        .replace("\"characters\"", "\"jobs\"")
        .replace("\"character_id\"", "\"job_id\"");
    let parsed_legacy: SaveData =
        serde_json::from_str(&legacy_json).expect("deserialize legacy SaveData");
    assert_eq!(parsed_legacy.characters.len(), save.characters.len());
    assert_eq!(
        parsed_legacy.characters[0].character_id,
        save.characters[0].character_id
    );

    let tut = get_battle_def(ChapterId::Tutorial);
    assert_eq!(tut.phases.len(), 5);
    assert_eq!(tut.player_units_count, 3);
    let goc = get_battle_def(ChapterId::GreavesOfClay);
    assert_eq!(goc.phases.len(), 5);
    let total_enemies: usize = goc.phases.iter().map(|p| p.len()).sum();
    assert_eq!(total_enemies, 19);

    let test_battle = get_battle_def(ChapterId::TestBattle);
    assert_eq!(test_battle.phases.len(), 3);
    assert_eq!(test_battle.player_units_count, 6);
    assert_eq!(test_battle.fixed_player_units_level, 10);
    assert!(!test_battle.is_tutorial);
    assert!(!test_battle.has_post_battle_cutscene);
    assert_eq!(test_battle.phases[0][0].archetype, EnemyArchetype::Fleer);
    assert_eq!(test_battle.phases[1][0].archetype, EnemyArchetype::TestBoss);
    assert!(save.is_chapter_unlocked(ChapterId::TestBattle));
}

#[test]
fn fleer_flee_flag_and_escape_ai() {
    let mut grid = BattleGrid::new();
    let mut units = HashMap::new();
    let mut ai_states = HashMap::new();
    let mut rng = StdRng::seed_from_u64(123);

    let p1 = UnitId(1);
    let fleer_id = UnitId(10);
    let ai_spec = EnemyArchetype::Fleer.ai_spec();

    let player = UnitData::new_player(p1, CharacterId::Yachie, 10, IVec2::new(3, 5));
    let fleer = UnitData::new_enemy(
        fleer_id,
        EnemyArchetype::Fleer,
        10,
        IVec2::new(2, 2),
        0,
        &ai_spec,
    );
    assert!(fleer.can_flee_when_enemy_enters_nearby_cell);

    grid.set_unit(player.cell, Some(p1));
    grid.set_unit(fleer.cell, Some(fleer_id));
    let mut fleer_ai = EnemyAiState::new(ai_spec);
    fleer_ai.pick_next_action(&fleer, &mut rng);
    units.insert(p1, player);
    units.insert(fleer_id, fleer);
    ai_states.insert(fleer_id, fleer_ai);

    let decision = decide_enemy_action(
        fleer_id,
        &grid,
        &units,
        &mut ai_states,
        &[fleer_id],
        &[p1],
        &[],
        &mut rng,
    );
    match decision {
        EnemyDecision::UseSkill {
            skill,
            target_cells,
            path,
            ..
        } => {
            assert_eq!(skill, SkillId::Escape);
            assert_eq!(target_cells.len(), 1);
            assert!(BattleGrid::is_border(target_cells[0]));
            assert_eq!(path.last().copied(), Some(target_cells[0]));
        }
        other => panic!("Expected Escape decision for Fleer, got {other:?}"),
    }
}

#[test]
fn chapter_toml_loads_and_matches_battle_info_and_grid_bounds() {
    for chapter_id in ChapterId::ALL {
        let ch_def = crate::data::chapters::get_chapter_def(chapter_id);
        let battle_def = get_battle_def(chapter_id);

        assert_eq!(ch_def.id, chapter_id);
        assert_eq!(ch_def.title_key, chapter_id.title_key());
        assert_eq!(ch_def.battle_info.phases_count, battle_def.phases.len());

        let total_enemies: usize = battle_def.phases.iter().map(|p| p.len()).sum();
        let counted_enemies = ch_def.battle_info.sword_enemy_count
            + ch_def.battle_info.gun_enemy_count
            + ch_def.battle_info.spear_enemy_count
            + ch_def.battle_info.staff_enemy_count;
        assert_eq!(total_enemies, counted_enemies);

        // Ensure all player spawns and enemy spawns are inside grid bounds
        for spawn_cell in &battle_def.player_spawn_cells {
            assert!(BattleGrid::in_bounds(*spawn_cell));
        }
        for phase in &battle_def.phases {
            for enemy in phase {
                assert!(BattleGrid::in_bounds(enemy.cell));
                if enemy.archetype.size().is_2x2() {
                    assert!(
                        !BattleGrid::cells_in_2x2_area(enemy.cell).is_empty(),
                        "2x2 enemy {:?} at {:?} extends out of grid bounds",
                        enemy.archetype,
                        enemy.cell
                    );
                }
                assert!(enemy.turn_counter >= 0);
            }
        }
    }
}

#[test]
fn chapter_toml_parse_error_handling() {
    let invalid_toml = "this is [not valid toml";
    assert!(crate::data::chapters::parse_chapters_toml(invalid_toml).is_err());

    let unknown_chapter =
        "[unknown_chapter]\nplayer_units_count = 1\nplayer_spawn_cells = [[0, 0]]\nphases = []";
    assert!(crate::data::chapters::parse_chapters_toml(unknown_chapter).is_err());
}

#[test]
fn weapons_toml_loads_all_weapons_assets_and_handles_errors() {
    use crate::data::weapons::{get_weapon_def, parse_weapons_toml};

    for weapon in WeaponType::ALL {
        let def = get_weapon_def(weapon);
        assert_eq!(def.id, weapon);
        assert!(
            Path::new("assets").join(&def.texture_path).exists(),
            "Missing weapon texture: {}",
            def.texture_path
        );
        assert!(
            Path::new("assets").join(&def.hit_sfx_path).exists(),
            "Missing weapon hit sfx: {}",
            def.hit_sfx_path
        );
    }

    assert_eq!(WeaponType::Sword.beats(), Some(WeaponType::Gun));
    assert_eq!(WeaponType::Gun.beats(), Some(WeaponType::Spear));
    assert_eq!(WeaponType::Spear.beats(), Some(WeaponType::Sword));
    assert_eq!(WeaponType::Staff.beats(), None);
    assert!(WeaponType::Sword.is_physical());
    assert!(!WeaponType::Staff.is_physical());

    // Error handling: invalid TOML, unknown weapon key, missing required weapon entry
    assert!(parse_weapons_toml("not [valid toml").is_err());
    assert!(
        parse_weapons_toml(
            "[axe]\nlocalization_key = \"AXE\"\ntexture_path = \"ui/icon_weapon_sword.png\"\nhit_sfx_path = \"sfx/gun_with_ricochet.wav\"\nis_physical = true\n"
        )
        .is_err()
    );
    assert!(
        parse_weapons_toml(
            "[sword]\nlocalization_key = \"SWORD\"\ntexture_path = \"ui/icon_weapon_sword.png\"\nhit_sfx_path = \"sfx/gun_with_ricochet.wav\"\nis_physical = true\n"
        )
        .is_err()
    );
}

#[test]
fn skills_toml_loads_all_skills_and_handles_errors() {
    use crate::data::skills::{
        AreaOfEffect, SkillEffectKind, SkillType, SummonEnemyKind, parse_skills_toml,
    };

    for skill_id in SkillId::ALL {
        let def = get_skill_def(skill_id);
        assert_eq!(def.id, skill_id);
        assert!(!def.skill_name.is_empty());
    }

    let chomp = get_skill_def(SkillId::Chomp);
    assert_eq!(chomp.skill_name, "CHOMP");
    assert_eq!(chomp.skill_type, SkillType::Attack);
    assert_eq!(chomp.area_of_effect, AreaOfEffect::Pincer);
    assert_eq!(chomp.primary_weapon_type, WeaponType::Spear);
    assert!((chomp.absorb_rate - 0.6).abs() < 1e-5);
    assert_eq!(chomp.effect_kind, SkillEffectKind::Chomp);

    let morale = get_skill_def(SkillId::Morale);
    assert_eq!(
        morale.status_effects,
        vec![StatusEffectId::AttackBonus, StatusEffectId::DefenseBonus]
    );
    assert!((morale.status_effect_infliction_rate - 1.0).abs() < 1e-5);

    let antidote = get_skill_def(SkillId::Antidote);
    assert_eq!(
        antidote.cured_status_effects,
        vec![StatusEffectType::Poison]
    );

    let summon = get_skill_def(SkillId::Summon);
    assert_eq!(summon.summon_enemy, Some(SummonEnemyKind::HaniwaOrbling));
    assert_eq!(summon.area_of_effect, AreaOfEffect::Random);
    assert_eq!(summon.area_of_effect_size, 3);

    let escape = get_skill_def(SkillId::Escape);
    assert!(escape.is_escape);
    assert_eq!(escape.max_heal, 0);

    // Error handling: invalid TOML, unknown skill key, missing required skill entries
    assert!(parse_skills_toml("not [valid toml").is_err());
    assert!(
        parse_skills_toml(
            "[unknown_skill]\nskill_name = \"X\"\nskill_type = \"Attack\"\narea_of_effect = \"Pincer\"\n"
        )
        .is_err()
    );
    assert!(
        parse_skills_toml(
            "[chomp]\nskill_name = \"CHOMP\"\nskill_type = \"Attack\"\narea_of_effect = \"Pincer\"\n"
        )
        .is_err()
    );
}

#[test]
fn toml_localization_files_key_parity() {
    fn extract_keys(content: &str) -> BTreeSet<String> {
        let val: toml::Value = content.parse().expect("Failed to parse TOML");
        let mut keys = BTreeSet::new();
        fn recurse(v: &toml::Value, prefix: &str, keys: &mut BTreeSet<String>) {
            if let toml::Value::Table(table) = v {
                for (k, child) in table {
                    let next = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    if let toml::Value::Table(_) = child {
                        recurse(child, &next, keys);
                    } else {
                        keys.insert(next);
                    }
                }
            }
        }
        recurse(&val, "", &mut keys);
        keys
    }

    let menu_en = std::fs::read_to_string("assets/locale/en/menu.toml")
        .expect("Missing assets/locale/en/menu.toml");
    let menu_es = std::fs::read_to_string("assets/locale/es/menu.toml")
        .expect("Missing assets/locale/es/menu.toml");
    let assets_en = std::fs::read_to_string("assets/locale/en/assets.toml")
        .expect("Missing assets/locale/en/assets.toml");
    let assets_es = std::fs::read_to_string("assets/locale/es/assets.toml")
        .expect("Missing assets/locale/es/assets.toml");

    let menu_en_keys = extract_keys(&menu_en);
    let menu_es_keys = extract_keys(&menu_es);
    assert_eq!(
        menu_en_keys, menu_es_keys,
        "Discrepancy between en/menu.toml and es/menu.toml"
    );

    let assets_en_keys = extract_keys(&assets_en);
    let assets_es_keys = extract_keys(&assets_es);
    assert_eq!(
        assets_en_keys, assets_es_keys,
        "Discrepancy between en/assets.toml and es/assets.toml"
    );

    let loc = Localization::new(Locale::En);
    let en_keys: HashSet<_> = loc.keys(Locale::En).cloned().collect();
    let es_keys: HashSet<_> = loc.keys(Locale::Es).cloned().collect();
    assert_eq!(
        en_keys, es_keys,
        "Runtime Localization has mismatched keys between English and Spanish"
    );
}

#[test]
fn characters_toml_loads_all_characters_and_handles_errors() {
    use crate::data::characters::parse_characters_toml;

    fn png_dimensions(path: &Path) -> (u32, u32) {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("Failed to read {path:?}: {e}"));
        assert!(bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n");
        let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        (w, h)
    }

    for char_id in CharacterId::ALL {
        let def = get_character_def(char_id);
        assert_eq!(def.id, char_id);
        assert!(!def.name.is_empty());
        let portrait_path = Path::new("assets").join(&def.portrait);
        assert!(portrait_path.exists(), "Missing portrait: {}", def.portrait);
        let expected_dim = if char_id == CharacterId::TrainingBoss {
            (256, 256)
        } else {
            (128, 128)
        };
        assert_eq!(
            png_dimensions(&portrait_path),
            expected_dim,
            "Unexpected portrait dimensions for {:?}",
            char_id
        );
        assert!(
            Path::new("assets").join(&def.full_portrait).exists(),
            "Missing full portrait: {}",
            def.full_portrait
        );
    }

    for unit_1x1 in [
        "assets/ui/unit_bg_enemy.png",
        "assets/ui/unit_bg_player.png",
        "assets/ui/unit_border_player.png",
        "assets/ui/unit_border_enemy.png",
        "assets/ui/unit_circle_gradient.png",
    ] {
        assert_eq!(
            png_dimensions(Path::new(unit_1x1)),
            (128, 128),
            "{unit_1x1}"
        );
    }
    for unit_2x2 in [
        "assets/ui/unit_bg_2x2.png",
        "assets/ui/unit_border_enemy_2x2.png",
    ] {
        assert_eq!(
            png_dimensions(Path::new(unit_2x2)),
            (256, 256),
            "{unit_2x2}"
        );
    }
    assert_eq!(
        png_dimensions(Path::new("assets/ui/board_grid.png")),
        (770, 1026)
    );
    assert_eq!(
        png_dimensions(Path::new("assets/pincer_highlights/pincer_highlight.png")),
        (164, 164)
    );
    assert_eq!(
        png_dimensions(Path::new(
            "assets/pincer_highlights/pincer_highlight_corner.png"
        )),
        (292, 292)
    );

    let saki = get_character_def(CharacterId::Saki);
    assert_eq!(saki.name, "SAKI");
    assert_eq!(saki.weapon_type, WeaponType::Gun);
    assert_eq!(saki.skills, vec![SkillId::Shoot]);
    assert_eq!(saki.unlocked_skills(10), &[SkillId::Shoot]);
    assert_eq!(saki.unlocked_skills(9), &[]);

    let dracorin = get_character_def(CharacterId::Dracorin);
    assert_eq!(dracorin.max_turn_counter, 3);
    assert_eq!(dracorin.movement_range, 4);
    assert!(dracorin.skills.is_empty());

    // Error handling: invalid TOML, unknown character key, missing required character entries
    assert!(parse_characters_toml("not [valid toml").is_err());
    assert!(
        parse_characters_toml(
            "[unknown_char]\nname = \"X\"\nunit_type = \"HANIWA\"\nportrait = \"a.png\"\nfull_portrait = \"b.png\"\nweapon_type = \"Sword\"\nhealth_percentage = 1.0\nattack_percentage = 1.0\ndefense_percentage = 1.0\nspiritual_attack_percentage = 1.0\nspiritual_defense_percentage = 1.0\n"
        )
        .is_err()
    );
    assert!(
        parse_characters_toml(
            "[saki]\nname = \"SAKI\"\nunit_type = \"ANIMAL_SPIRIT\"\nportrait = \"characters/saki_portrait.png\"\nfull_portrait = \"characters/saki_full.png\"\nweapon_type = \"Gun\"\nhealth_percentage = 1.0\nattack_percentage = 1.4\ndefense_percentage = 0.9\nspiritual_attack_percentage = 0.8\nspiritual_defense_percentage = 0.9\n"
        )
        .is_err()
    );

    assert_eq!(Direction::Up.next_clockwise(), Direction::Right);
    assert_eq!(Direction::Right.next_clockwise(), Direction::Down);
    assert_eq!(Direction::Down.next_clockwise(), Direction::Left);
    assert_eq!(Direction::Left.next_clockwise(), Direction::Up);
}

fn build_headless_test_app(
    save_data: SaveData,
    primary_window: Option<Window>,
    manual_dt: Option<std::time::Duration>,
) -> App {
    use bevy::app::TerminalCtrlCHandlerPlugin;
    use bevy::core_pipeline::CorePipelinePlugin;
    use bevy::gilrs::GilrsPlugin;
    use bevy::gizmos_render::GizmoRenderPlugin;
    use bevy::image::{CompressedImageFormats, ImageLoader};
    use bevy::log::LogPlugin;
    use bevy::post_process::PostProcessPlugin;
    use bevy::render::RenderPlugin;
    use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
    use bevy::sprite_render::SpriteRenderPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::ui_render::UiRenderPlugin;
    use bevy::winit::WinitPlugin;

    use std::time::Duration;

    use crate::asset_tracking::ResourceHandles;
    use crate::menus::Menu;
    use crate::screens::Screen;

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window,
                exit_condition: bevy::window::ExitCondition::DontExit,
                ..default()
            })
            .set(ImagePlugin::default_linear())
            .disable::<LogPlugin>()
            .disable::<TerminalCtrlCHandlerPlugin>()
            .disable::<WinitPlugin>()
            .disable::<RenderPlugin>()
            .disable::<PipelinedRenderingPlugin>()
            .disable::<CorePipelinePlugin>()
            .disable::<PostProcessPlugin>()
            .disable::<SpriteRenderPlugin>()
            .disable::<UiRenderPlugin>()
            .disable::<GizmoRenderPlugin>()
            .disable::<GilrsPlugin>(),
    )
    // Register ImageLoader explicitly since RenderPlugin/TexturePlugin is disabled in headless tests.
    .register_asset_loader(ImageLoader::new(CompressedImageFormats::empty()))
    .insert_resource(save_data)
    .add_plugins(crate::game_plugin);

    if let Some(dt) = manual_dt {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(dt));
    }

    app.finish();
    app.cleanup();

    // Advance through `Screen::Loading` until preloaded `GameAssets` are ready and `Screen::Title` / `Menu::Main` open.
    for _ in 0..1000 {
        app.update();
        if app.world().resource::<ResourceHandles>().is_all_done()
            && *app.world().resource::<State<Screen>>().get() == Screen::Title
            && *app.world().resource::<State<Menu>>().get() == Menu::Main
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        app.world().resource::<ResourceHandles>().is_all_done(),
        "Preloaded assets failed to finish loading in headless test app"
    );
    assert_eq!(
        *app.world().resource::<State<Screen>>().get(),
        Screen::Title
    );
    assert_eq!(*app.world().resource::<State<Menu>>().get(), Menu::Main);

    // Since RenderPlugin is disabled in headless tests, mirror `bevy_render`'s camera_system
    // so `Camera::viewport_to_world_2d` / `world_to_viewport` work accurately from PrimaryWindow.
    let window_info = app
        .world_mut()
        .query_filtered::<&Window, With<bevy::window::PrimaryWindow>>()
        .single(app.world())
        .ok()
        .map(|w| {
            (
                UVec2::new(w.physical_width(), w.physical_height()),
                w.scale_factor(),
                Vec2::new(w.width(), w.height()),
            )
        });
    if let Some((physical_size, scale_factor, logical_size)) = window_info {
        use bevy::camera::RenderTargetInfo;

        let mut cam_q = app
            .world_mut()
            .query_filtered::<(&mut Camera, &mut Projection), With<Camera2d>>();
        if let Ok((mut camera, mut projection)) = cam_q.single_mut(app.world_mut()) {
            camera.computed.target_info = Some(RenderTargetInfo {
                physical_size,
                scale_factor,
            });
            projection.update(logical_size.x, logical_size.y);
            camera.computed.clip_from_view = projection.get_clip_from_view();
        }
    }

    app
}

fn cell_viewport_pos(app: &mut App, cell: IVec2) -> Vec2 {
    let mut cam_q = app
        .world_mut()
        .query_filtered::<(&Camera, &GlobalTransform), With<Camera2d>>();
    let (camera, cam_tf) = cam_q
        .single(app.world())
        .expect("Camera2d should exist in headless battle test");
    camera
        .world_to_viewport(cam_tf, cell_to_world(cell).extend(0.0))
        .expect("Camera viewport should be initialized from PrimaryWindow")
}

#[test]
fn tutorial_swap_prompt_and_all_ui_keys_are_localized() {
    use crate::battle::hud::TutorialSwapPromptText;
    use crate::data::skills::AreaOfEffect;
    use crate::data::stats::StatsType;
    use crate::data::support::SupportPair;
    use crate::screens::{NavigationContext, Screen};

    let mut loc = Localization::new(Locale::En);

    // 1. Specifically verify the Tutorial Phase 4 swap prompt in both EN and ES.
    assert!(loc.has_key(Locale::En, "TUTORIAL_SWAP_PROMPT"));
    assert!(loc.has_key(Locale::Es, "TUTORIAL_SWAP_PROMPT"));
    let en_prompt = loc.tr("TUTORIAL_SWAP_PROMPT");
    assert_ne!(en_prompt, "TUTORIAL_SWAP_PROMPT");
    assert!(
        en_prompt.starts_with("All but one units have been disabled."),
        "Unexpected EN tutorial prompt: {en_prompt:?}"
    );
    assert!(en_prompt.contains("line up your units for a pincer."));

    loc.set_locale(Locale::Es);
    let es_prompt = loc.tr("TUTORIAL_SWAP_PROMPT");
    assert_ne!(es_prompt, "TUTORIAL_SWAP_PROMPT");
    assert!(
        es_prompt.starts_with("Se han deshabilitado todas las unidades, excepto una."),
        "Unexpected ES tutorial prompt: {es_prompt:?}"
    );

    // 2. Verify every UI, HUD, chapter, character, skill, enum, and description key exists in EN & ES.
    let mut required_keys: Vec<&'static str> = vec![
        "START",
        "CONTINUE",
        "SETTINGS",
        "CREDITS",
        "QUIT",
        "RETURN",
        "RETURN_TO_MAIN_MENU",
        "BATTLES",
        "BATTLE",
        "SQUAD",
        "SQUAD_DESCRIPTION",
        "ADD_UNIT",
        "CHANGE",
        "CHOOSE",
        "REMOVE",
        "SKIP",
        "POST_BATTLE",
        "CHOOSE_A_PAIR",
        "DRAG_MODE",
        "SETTINGS_TAB_GAMEPLAY",
        "SETTINGS_TAB_SOUND",
        "SETTINGS_TAB_GRAPHIC",
        "MUSIC",
        "MUSIC_VOLUME",
        "SFX_VOLUME",
        "SOUND_EFFECTS",
        "LANGUAGE",
        "DIAGONAL_MOVEMENT",
        "DISSOLVE_ANIMATION",
        "UNIT_DISSOLVE_DURATION",
        "BOSS_DISSOLVE_DURATION",
        "ENABLED",
        "DISABLED",
        "RESET_DATA",
        "RESET_DATA_CONFIRM",
        "CONFIRM",
        "CANCEL",
        "CLICK",
        "HOLD",
        "GIVE_UP",
        "VICTORY",
        "DEFEAT",
        "TRY_AGAIN",
        "TOTAL_DRAG_TIME",
        "TURN_COUNT",
        "SKILLS_TAB",
        "STATUS_EFFECTS_TAB",
        "NONE",
        "TUTORIAL_SWAP_PROMPT",
        "PRIMARY_WEAPON_DAMAGE_DESCRIPTION",
        "HEAL_DESCRIPTION",
        "MAX_HEAL_DESCRIPTION",
        "SECONDARY_WEAPON_DAMAGE_DESCRIPTION",
        "ABSORB_DESCRIPTION",
        "STATUS_EFFECT_CHANCE_DESCRIPTION",
        "STATUS_EFFECT_DESCRIPTION",
        "TURNS_LEFT",
        "STATUS_EFFECT_RESISTANCE",
    ];
    for ch in ChapterId::ALL {
        required_keys.push(ch.title_key());
    }
    for char_id in CharacterId::ALL {
        required_keys.push(get_character_def(char_id).name.as_str());
    }
    for skill in SkillId::ALL {
        required_keys.push(get_skill_def(skill).skill_name.as_str());
    }
    for w in WeaponType::ALL {
        required_keys.push(w.localization_key());
    }
    for aoe in [
        AreaOfEffect::None,
        AreaOfEffect::Equip,
        AreaOfEffect::Pincer,
        AreaOfEffect::AreaX,
        AreaOfEffect::CrossX,
        AreaOfEffect::SelfOnly,
        AreaOfEffect::HorizontalX,
        AreaOfEffect::VerticalX,
        AreaOfEffect::RowsX,
        AreaOfEffect::ColumnsX,
        AreaOfEffect::Chain,
        AreaOfEffect::All,
        AreaOfEffect::Remote,
        AreaOfEffect::Random,
    ] {
        required_keys.push(aoe.localization_key());
    }
    for stat in [
        StatsType::None,
        StatsType::Attack,
        StatsType::Defense,
        StatsType::SpiritualAttack,
        StatsType::SpiritualDefense,
        StatsType::SkillActivationRateModifier,
        StatsType::StatusEffectVulnerability,
    ] {
        required_keys.push(stat.localization_key());
    }
    for st in StatusEffectType::ALL {
        required_keys.push(st.as_key());
    }
    for pair in SupportPair::ALL {
        required_keys.push(pair.key());
    }

    for key in required_keys {
        assert!(
            loc.has_key(Locale::En, key),
            "Missing EN localization key: {key}"
        );
        assert!(
            loc.has_key(Locale::Es, key),
            "Missing ES localization key: {key}"
        );
    }

    // 3. Verify spawned Tutorial HUD renders the translated swap prompt text, never the raw key.
    let mut app = build_headless_test_app(SaveData::default(), None, None);
    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::Tutorial;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }

    let mut q = app
        .world_mut()
        .query_filtered::<&Text, With<TutorialSwapPromptText>>();
    let prompt_text = q
        .single(app.world())
        .expect("TutorialSwapPromptText entity should be spawned in battle HUD");
    assert_ne!(prompt_text.0, "TUTORIAL_SWAP_PROMPT");
    assert!(
        prompt_text
            .0
            .contains("All but one units have been disabled.")
    );
}

#[test]
fn touch_input_drags_swaps_and_releases_player_unit_on_mobile_viewport() {
    use std::time::Duration;

    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::window::{PrimaryWindow, WindowResolution};

    use crate::battle::state::{BattlePhase, BattleState};
    use crate::data::battle::DragMode;
    use crate::screens::{NavigationContext, Screen};

    // Simulate a realistic mobile viewport (390x520 logical CSS px @ 3x DPR = 1170x1560 physical)
    // with the default Click drag mode.
    let mobile_window = Window {
        resolution: WindowResolution::new(1170, 1560).with_scale_factor_override(3.0),
        ..default()
    };
    let mut save_data = SaveData::default();
    assert_eq!(save_data.drag_mode, DragMode::Click);
    save_data.drag_mode = DragMode::Click;

    let mut app = build_headless_test_app(
        save_data,
        Some(mobile_window),
        Some(Duration::from_millis(16)),
    );

    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::GreavesOfClay;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }

    // Enter PlayerIdle directly after battle initialization.
    let (p0_id, p0_start, p1_id, p1_start) = {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        let p0 = battle.player_unit_ids[0]; // GreavesOfClay spawn (2, 3)
        let p1 = battle.player_unit_ids[1]; // GreavesOfClay spawn (3, 3)
        (p0, battle.units[&p0].cell, p1, battle.units[&p1].cell)
    };
    assert_eq!(p0_start, IVec2::new(2, 3));
    assert_eq!(p1_start, IVec2::new(3, 3));

    let window_entity = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .expect("PrimaryWindow should exist");

    // Verify cursor_position is None (exact mobile touchscreen condition).
    assert!(
        app.world()
            .entity(window_entity)
            .get::<Window>()
            .unwrap()
            .cursor_position()
            .is_none()
    );

    let start_pos = cell_viewport_pos(&mut app, p0_start);
    let target_pos = cell_viewport_pos(&mut app, p1_start);

    // 1. Touch down on player unit 0 -> picks up unit with active_touch = Some(1).
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: start_pos,
        window: window_entity,
        force: None,
        id: 1,
    });
    app.update();

    {
        let battle = app.world().resource::<BattleState>();
        match battle.phase {
            BattlePhase::PlayerDragging {
                unit, active_touch, ..
            } => {
                assert_eq!(unit, p0_id);
                assert_eq!(active_touch, Some(1));
            }
            ref other => panic!("Expected PlayerDragging after TouchPhase::Started, got {other:?}"),
        }
    }

    // 2. Stray second finger touches elsewhere and releases -> must NOT cancel finger 1's drag.
    let stray_pos = cell_viewport_pos(&mut app, IVec2::new(0, 0));
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: stray_pos,
        window: window_entity,
        force: None,
        id: 2,
    });
    app.update();
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Ended,
        position: stray_pos,
        window: window_entity,
        force: None,
        id: 2,
    });
    app.update();

    assert!(matches!(
        app.world().resource::<BattleState>().phase,
        BattlePhase::PlayerDragging {
            unit,
            active_touch: Some(1),
            ..
        } if unit == p0_id
    ));

    // 3. Drag finger 1 over to ally unit 1's cell across several frames -> swaps cells!
    for step in 1..=10 {
        let t = step as f32 / 10.0;
        let pos = start_pos.lerp(target_pos, t);
        app.world_mut().write_message(TouchInput {
            phase: TouchPhase::Moved,
            position: pos,
            window: window_entity,
            force: None,
            id: 1,
        });
        app.update();
    }

    {
        let battle = app.world().resource::<BattleState>();
        assert_eq!(
            battle.units[&p0_id].cell, p1_start,
            "Dragged unit should have moved to ally's cell via touch drag"
        );
        assert_eq!(
            battle.units[&p1_id].cell, p0_start,
            "Ally unit should have swapped into dragged unit's previous cell"
        );
        assert_eq!(battle.grid.unit_at(p1_start), Some(p0_id));
        assert_eq!(battle.grid.unit_at(p0_start), Some(p1_id));
    }

    // 4. Lift finger 1 -> releases immediately even though DragMode is Click!
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Ended,
        position: target_pos,
        window: window_entity,
        force: None,
        id: 1,
    });
    app.update();

    {
        let battle = app.world().resource::<BattleState>();
        match battle.phase {
            BattlePhase::PlayerSnapping {
                unit,
                has_exited_cell,
                ..
            } => {
                assert_eq!(unit, p0_id);
                assert!(has_exited_cell);
            }
            ref other => panic!("Expected PlayerSnapping after TouchPhase::Ended, got {other:?}"),
        }
    }
}

#[test]
fn touch_input_cancel_long_press_and_enemy_double_tap() {
    use std::time::Duration;

    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::window::{PrimaryWindow, WindowResolution};

    use crate::battle::state::{BattlePhase, BattleState};
    use crate::screens::{NavigationContext, Screen};

    let window = Window {
        resolution: WindowResolution::new(720, 960),
        ..default()
    };
    let mut app = build_headless_test_app(
        SaveData::default(),
        Some(window),
        Some(Duration::from_millis(100)),
    );

    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::Tutorial;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }

    let (p0_id, p0_cell, e0_id, e0_cell) = {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        let p0 = battle.player_unit_ids[0];
        let e0 = battle.current_wave_enemy_ids[0];
        (p0, battle.units[&p0].cell, e0, battle.units[&e0].cell)
    };

    let window_entity = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .expect("PrimaryWindow should exist");
    let p0_pos = cell_viewport_pos(&mut app, p0_cell);
    let e0_pos = cell_viewport_pos(&mut app, e0_cell);

    // 1. TouchPhase::Canceled releases drag cleanly.
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: p0_pos,
        window: window_entity,
        force: None,
        id: 10,
    });
    app.update();
    assert!(matches!(
        app.world().resource::<BattleState>().phase,
        BattlePhase::PlayerDragging {
            active_touch: Some(10),
            ..
        }
    ));

    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Canceled,
        position: p0_pos,
        window: window_entity,
        force: None,
        id: 10,
    });
    // PlayerSnapping -> DeadCheck -> PlayerTurnStart { same_cell: true } -> PlayerIdle
    for _ in 0..3 {
        app.update();
    }
    assert!(
        matches!(
            app.world().resource::<BattleState>().phase,
            BattlePhase::PlayerIdle
        ),
        "TouchPhase::Canceled should cleanly release the unit back to PlayerIdle without ending the turn, got {:?}",
        app.world().resource::<BattleState>().phase
    );

    // Return to PlayerIdle and clear last_click_unit before long-press test.
    {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        battle.last_click_unit = None;
    }

    // 2. Holding touch inside starting cell for >= LONG_PRESS_SECONDS (0.5s) opens unit inspect.
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: p0_pos,
        window: window_entity,
        force: None,
        id: 11,
    });
    for _ in 0..7 {
        app.update();
    }
    assert_eq!(
        app.world().resource::<BattleState>().inspecting_unit,
        Some(p0_id),
        "Long-pressing a player unit on touch should open unit inspect"
    );

    // Lift finger & close inspect.
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Ended,
        position: p0_pos,
        window: window_entity,
        force: None,
        id: 11,
    });
    {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.inspecting_unit = None;
        battle.phase = BattlePhase::PlayerIdle;
        battle.last_click_unit = None;
    }
    app.update();

    // 3. Double-tapping an enemy unit within DOUBLE_CLICK_SECONDS (0.35s) opens enemy inspect.
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: e0_pos,
        window: window_entity,
        force: None,
        id: 12,
    });
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Ended,
        position: e0_pos,
        window: window_entity,
        force: None,
        id: 12,
    });
    app.update();
    assert_eq!(app.world().resource::<BattleState>().inspecting_unit, None);

    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: e0_pos,
        window: window_entity,
        force: None,
        id: 13,
    });
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Ended,
        position: e0_pos,
        window: window_entity,
        force: None,
        id: 13,
    });
    app.update();
    assert_eq!(
        app.world().resource::<BattleState>().inspecting_unit,
        Some(e0_id),
        "Double-tapping an enemy unit on touch should open unit inspect"
    );
}

#[test]
fn touch_direct_swept_drag_tracks_1to1_without_tunneling_and_disables_msaa() {
    use std::time::Duration;

    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::window::{PrimaryWindow, WindowResolution};

    use crate::battle::grid::cell_to_board_local;
    use crate::battle::state::{BattlePhase, BattleState};
    use crate::screens::{NavigationContext, Screen};

    // Simulate Pixel 6a Chrome viewport (412x549 CSS px @ 2.625x DPR ≈ 1082x1441 physical).
    let mobile_window = Window {
        resolution: WindowResolution::new(1082, 1441).with_scale_factor_override(2.625),
        ..default()
    };
    let mut app = build_headless_test_app(
        SaveData::default(),
        Some(mobile_window),
        Some(Duration::from_millis(16)),
    );

    // On non-wasm startup, MSAA starts at its default (`Sample4`) before any touch input.
    {
        let mut q = app.world_mut().query_filtered::<&Msaa, With<Camera2d>>();
        assert_eq!(*q.single(app.world()).unwrap(), Msaa::Sample4);
    }

    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::GreavesOfClay;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }

    let (p0_id, p1_id, enemy_at_2_5) = {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        let p0 = battle.player_unit_ids[0]; // (2, 3)
        let p1 = battle.player_unit_ids[1]; // (3, 3)
        let e25 = battle
            .grid
            .unit_at(IVec2::new(2, 5))
            .expect("GreavesOfClay wave 1 should have enemy at (2, 5)");
        (p0, p1, e25)
    };

    let window_entity = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .expect("PrimaryWindow should exist");

    // 1. Touch down on p0 at (2, 3) -> picks up unit and switches Camera2d to Msaa::Off.
    let p_2_3 = cell_viewport_pos(&mut app, IVec2::new(2, 3));
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: p_2_3,
        window: window_entity,
        force: None,
        id: 100,
    });
    app.update();

    {
        let mut q = app.world_mut().query_filtered::<&Msaa, With<Camera2d>>();
        assert_eq!(
            *q.single(app.world()).unwrap(),
            Msaa::Off,
            "First touch input should switch Camera2d to Msaa::Off"
        );
    }

    // 2. Single-frame 300px swipe right across p1 at (3, 3) to (5, 3) -> 1:1 tracking in 1 frame!
    let p_5_3 = cell_viewport_pos(&mut app, IVec2::new(5, 3));
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: p_5_3,
        window: window_entity,
        force: None,
        id: 100,
    });
    app.update();

    {
        let battle = app.world().resource::<BattleState>();
        let expected_pos = cell_to_board_local(IVec2::new(5, 3));
        assert!(
            battle.units[&p0_id].board_pos.distance(expected_pos) < 1.0,
            "Touch drag should reach target 1:1 in a single frame, got {:?} vs expected {:?}",
            battle.units[&p0_id].board_pos,
            expected_pos
        );
        assert_eq!(battle.units[&p0_id].cell, IVec2::new(5, 3));
        assert_eq!(
            battle.units[&p1_id].cell,
            IVec2::new(2, 3),
            "Intermediate ally p1 should have swapped cleanly during the single-frame multi-cell sweep"
        );
        assert_eq!(battle.grid.unit_at(IVec2::new(5, 3)), Some(p0_id));
        assert_eq!(battle.grid.unit_at(IVec2::new(2, 3)), Some(p1_id));
    }

    // 3. Swipe back to (2, 3) then try to swipe 400px straight through enemy at (2, 5) to (2, 7):
    //    must stop cleanly below the enemy without tunneling!
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: p_2_3,
        window: window_entity,
        force: None,
        id: 100,
    });
    app.update();
    assert_eq!(
        app.world().resource::<BattleState>().units[&p0_id].cell,
        IVec2::new(2, 3)
    );

    let p_2_7 = cell_viewport_pos(&mut app, IVec2::new(2, 7));
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: p_2_7,
        window: window_entity,
        force: None,
        id: 100,
    });
    app.update();

    {
        use crate::battle::input::{ENEMY_1X1_COLLIDER_HALF_PX, PLAYER_COLLIDER_HALF_PX};

        let battle = app.world().resource::<BattleState>();
        let enemy_center = cell_to_board_local(IVec2::new(2, 5));
        let min_sep = PLAYER_COLLIDER_HALF_PX + ENEMY_1X1_COLLIDER_HALF_PX;
        assert_eq!(
            battle.units[&p0_id].cell,
            IVec2::new(2, 4),
            "Fast touch swipe directly through an enemy must stop at adjacent cell (2, 4)"
        );
        assert!(
            battle.units[&p0_id].board_pos.y <= enemy_center.y - min_sep + 0.1,
            "Dragged unit must not penetrate enemy collider (y={:.2}, enemy_bottom={:.2})",
            battle.units[&p0_id].board_pos.y,
            enemy_center.y - min_sep
        );
        assert_eq!(battle.grid.unit_at(IVec2::new(2, 5)), Some(enemy_at_2_5));
    }

    // 4. Coalesced multi-point touch path in a SINGLE frame curving around enemy (2, 5):
    //    (2, 4) -> (1, 4) -> (1, 6) -> (2, 6).
    let p_1_4 = cell_viewport_pos(&mut app, IVec2::new(1, 4));
    let p_1_6 = cell_viewport_pos(&mut app, IVec2::new(1, 6));
    let p_2_6 = cell_viewport_pos(&mut app, IVec2::new(2, 6));
    for pos in [p_1_4, p_1_6, p_2_6] {
        app.world_mut().write_message(TouchInput {
            phase: TouchPhase::Moved,
            position: pos,
            window: window_entity,
            force: None,
            id: 100,
        });
    }
    app.update();

    {
        let battle = app.world().resource::<BattleState>();
        let expected = cell_to_board_local(IVec2::new(2, 6));
        assert_eq!(
            battle.units[&p0_id].cell,
            IVec2::new(2, 6),
            "Coalesced touch points should navigate cleanly around an enemy in one frame"
        );
        assert!(battle.units[&p0_id].board_pos.distance(expected) < 1.0);
    }

    // 5. Same-frame Moved + Ended (quick flick-and-lift) moves into (3, 6) before releasing.
    let p_3_6 = cell_viewport_pos(&mut app, IVec2::new(3, 6));
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: p_3_6,
        window: window_entity,
        force: None,
        id: 100,
    });
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Ended,
        position: p_3_6,
        window: window_entity,
        force: None,
        id: 100,
    });
    app.update();

    {
        let battle = app.world().resource::<BattleState>();
        assert_eq!(battle.units[&p0_id].cell, IVec2::new(3, 6));
        assert!(matches!(
            battle.phase,
            BattlePhase::PlayerSnapping {
                unit,
                has_exited_cell: true,
                ..
            } if unit == p0_id
        ));
    }
}

#[test]
fn mouse_click_and_hold_drag_modes_still_work() {
    use std::time::Duration;

    use bevy::input::ButtonState;
    use bevy::input::mouse::MouseButtonInput;
    use bevy::window::{PrimaryWindow, WindowResolution};

    use crate::battle::state::{BattlePhase, BattleState};
    use crate::data::battle::DragMode;
    use crate::screens::{NavigationContext, Screen};

    let window = Window {
        resolution: WindowResolution::new(720, 960),
        ..default()
    };
    let mut app = build_headless_test_app(
        SaveData::default(),
        Some(window),
        Some(Duration::from_millis(16)),
    );

    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::Tutorial;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }

    let (p0_id, p0_cell) = {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        battle.drag_mode = DragMode::Click;
        let p0 = battle.player_unit_ids[0]; // (2, 2)
        (p0, battle.units[&p0].cell)
    };
    let next_cell = IVec2::new(p0_cell.x, p0_cell.y + 1); // (2, 3)

    let window_entity = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .expect("PrimaryWindow should exist");
    let start_pos = cell_viewport_pos(&mut app, p0_cell);
    let next_pos = cell_viewport_pos(&mut app, next_cell);

    let set_cursor = |app: &mut App, pos: Vec2| {
        let mut wq = app
            .world_mut()
            .query_filtered::<&mut Window, With<PrimaryWindow>>();
        wq.single_mut(app.world_mut())
            .expect("PrimaryWindow should exist")
            .set_cursor_position(Some(pos));
    };

    // Click mode: click to pick up, release button while moving cursor, click again to drop.
    set_cursor(&mut app, start_pos);
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Left,
        state: ButtonState::Pressed,
        window: window_entity,
    });
    app.update();
    assert!(matches!(
        app.world().resource::<BattleState>().phase,
        BattlePhase::PlayerDragging {
            unit,
            active_touch: None,
            ..
        } if unit == p0_id
    ));

    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Left,
        state: ButtonState::Released,
        window: window_entity,
    });
    app.update();

    for step in 1..=10 {
        set_cursor(&mut app, start_pos.lerp(next_pos, step as f32 / 10.0));
        app.update();
    }
    assert_eq!(
        app.world().resource::<BattleState>().units[&p0_id].cell,
        next_cell
    );

    // Second click drops the unit in Click mode.
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Left,
        state: ButtonState::Pressed,
        window: window_entity,
    });
    app.update();
    assert!(matches!(
        app.world().resource::<BattleState>().phase,
        BattlePhase::PlayerSnapping {
            unit,
            has_exited_cell: true,
            ..
        } if unit == p0_id
    ));

    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Left,
        state: ButtonState::Released,
        window: window_entity,
    });
    app.update();

    // Hold mode: press and hold to drag back to p0_cell, release mouse button to drop.
    {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        battle.drag_mode = DragMode::Hold;
        battle.last_click_unit = None;
    }
    set_cursor(&mut app, next_pos);
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Left,
        state: ButtonState::Pressed,
        window: window_entity,
    });
    app.update();
    assert!(matches!(
        app.world().resource::<BattleState>().phase,
        BattlePhase::PlayerDragging {
            unit,
            active_touch: None,
            ..
        } if unit == p0_id
    ));

    for step in 1..=10 {
        set_cursor(&mut app, next_pos.lerp(start_pos, step as f32 / 10.0));
        app.update();
    }
    assert_eq!(
        app.world().resource::<BattleState>().units[&p0_id].cell,
        p0_cell
    );

    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Left,
        state: ButtonState::Released,
        window: window_entity,
    });
    app.update();
    assert!(matches!(
        app.world().resource::<BattleState>().phase,
        BattlePhase::PlayerSnapping {
            unit,
            has_exited_cell: true,
            ..
        } if unit == p0_id
    ));
}

#[test]
fn headless_app_boots_and_runs_all_states_without_panic() {
    use std::time::Duration;

    use bevy::asset::LoadState;

    use crate::assets::GameAssets;
    use crate::menus::Menu;
    use crate::screens::{NavigationContext, Screen};

    let mut app = build_headless_test_app(SaveData::default(), None, None);

    // Exercise Menu transitions on Title screen
    for target_menu in [Menu::Settings, Menu::Credits, Menu::Main] {
        app.world_mut()
            .resource_mut::<NextState<Menu>>()
            .set(target_menu);
        for _ in 0..5 {
            app.update();
        }
    }

    // Exercise every Screen transition (including all chapters) and run multiple Update ticks!
    for target in [
        Screen::PreBattle,
        Screen::Squad,
        Screen::ChangeUnit,
        Screen::ViewUnit,
        Screen::ScriptCutscene,
        Screen::DialogueCutscene,
        Screen::Gameplay, // Tutorial
        Screen::PostBattleScriptCutscene,
        Screen::PostBattleDialogueCutscene,
        Screen::SupportSelection,
        Screen::SupportDialogueCutscene,
        Screen::Title,
    ] {
        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(target);
        for _ in 0..5 {
            app.update();
        }
    }

    // Also enter Battle with GreavesOfClay and TestBattle
    for chapter in [ChapterId::GreavesOfClay, ChapterId::TestBattle] {
        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(Screen::PreBattle);
        for _ in 0..2 {
            app.update();
        }
        app.world_mut()
            .resource_mut::<NavigationContext>()
            .selected_chapter = chapter;
        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(Screen::Gameplay);
        for _ in 0..10 {
            app.update();
        }
    }

    // Wait briefly for async asset loading and verify EVERY asset in `GameAssets` loads cleanly.
    let handles = app.world().resource::<GameAssets>().all_untyped_handles();
    assert!(handles.len() >= 90);

    for _ in 0..300 {
        app.update();
        let server = app.world().resource::<AssetServer>();
        let all_done = handles.iter().all(|h| {
            matches!(
                server.get_load_state(h.id()),
                Some(LoadState::Loaded | LoadState::Failed(_))
            )
        });
        if all_done {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    let server = app.world().resource::<AssetServer>();
    for h in &handles {
        let state = server.get_load_state(h.id());
        assert!(
            matches!(state, Some(LoadState::Loaded)),
            "Asset {:?} failed to load: {:?}",
            h.path(),
            state
        );
    }
}

#[test]
fn cutscenes_toml_loads_and_renders_all_four_cutscene_states() {
    use std::time::Duration;

    use crate::data::cutscenes::{get_chapter_cutscenes, parse_cutscenes_toml};
    use crate::screens::{NavigationContext, Screen};

    // Error handling: invalid TOML and unknown chapter key
    assert!(parse_cutscenes_toml("not [valid toml").is_err());
    assert!(parse_cutscenes_toml("[unknown_chapter]\npre_battle_script = [\"hi\"]\n").is_err());

    // GreavesOfClay defines all 4 dummy cutscenes
    let goc = get_chapter_cutscenes(ChapterId::GreavesOfClay)
        .expect("Missing cutscenes for GreavesOfClay");
    assert!(!goc.pre_battle_script.is_empty());
    assert!(!goc.pre_battle_dialogue.is_empty());
    assert!(!goc.post_battle_script.is_empty());
    assert!(!goc.post_battle_dialogue.is_empty());

    let mut app =
        build_headless_test_app(SaveData::default(), None, Some(Duration::from_millis(25)));
    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::GreavesOfClay;

    for (target, expected_tag) in [
        (Screen::ScriptCutscene, "[ScriptCutscene]"),
        (Screen::DialogueCutscene, "[DialogueCutscene]"),
        (
            Screen::PostBattleScriptCutscene,
            "[PostBattleScriptCutscene]",
        ),
        (
            Screen::PostBattleDialogueCutscene,
            "[PostBattleDialogueCutscene]",
        ),
    ] {
        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(target);
        // Run enough ticks for the typewriter effect to reveal the state tag + Lorem ipsum
        for _ in 0..80 {
            app.update();
        }
        assert_eq!(
            *app.world().resource::<State<Screen>>().get(),
            target,
            "State {:?} unexpectedly auto-skipped",
            target
        );

        let mut q = app.world_mut().query::<&Text>();
        let all_texts: Vec<String> = q.iter(app.world()).map(|t| t.0.clone()).collect();
        assert!(
            all_texts.iter().any(|t| t.contains(expected_tag)),
            "Expected {:?} UI to contain {}, got {:?}",
            target,
            expected_tag,
            all_texts
        );
    }
}

#[test]
fn supports_toml_loads_and_renders_all_three_pairs() {
    use std::time::Duration;

    use crate::data::support::{SupportPair, get_support_dialogue, parse_supports_toml};
    use crate::screens::{NavigationContext, Screen};

    // Error handling: invalid TOML, unknown pair key, and invalid support level keys
    assert!(parse_supports_toml("not [valid toml").is_err());
    assert!(
        parse_supports_toml("[[unknown_pair.level_1]]\nspeaker = \"YACHIE\"\nline = \"hi\"\n")
            .is_err()
    );
    assert!(
        parse_supports_toml("[[yachie_and_saki.level_0]]\nspeaker = \"YACHIE\"\nline = \"hi\"\n")
            .is_err()
    );
    assert!(
        parse_supports_toml("[[yachie_and_saki.level_01]]\nspeaker = \"YACHIE\"\nline = \"hi\"\n")
            .is_err()
    );
    assert!(
        parse_supports_toml("[[yachie_and_saki.bad_level]]\nspeaker = \"YACHIE\"\nline = \"hi\"\n")
            .is_err()
    );

    // All 3 pairs define level 1 dummy support dialogue
    for pair in SupportPair::ALL {
        let lines = get_support_dialogue(pair, 1)
            .unwrap_or_else(|| panic!("Missing level 1 support dialogue for {:?}", pair));
        assert!(!lines.is_empty());
    }

    let mut app =
        build_headless_test_app(SaveData::default(), None, Some(Duration::from_millis(25)));

    for (pair, expected_tag) in [
        (
            SupportPair::YachieAndSaki,
            "[SupportDialogueCutscene - Yachie & Saki Lv. 1]",
        ),
        (
            SupportPair::SakiAndYuuma,
            "[SupportDialogueCutscene - Saki & Yuuma Lv. 1]",
        ),
        (
            SupportPair::YuumaAndYachie,
            "[SupportDialogueCutscene - Yuuma & Yachie Lv. 1]",
        ),
    ] {
        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(Screen::PreBattle);
        app.update();

        app.world_mut()
            .resource_mut::<NavigationContext>()
            .selected_support = Some((pair, 1));
        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(Screen::SupportDialogueCutscene);
        // Run enough ticks for the typewriter effect to reveal the support tag + Lorem ipsum
        for _ in 0..80 {
            app.update();
        }
        assert_eq!(
            *app.world().resource::<State<Screen>>().get(),
            Screen::SupportDialogueCutscene,
            "SupportDialogueCutscene unexpectedly auto-skipped for {:?}",
            pair
        );

        let mut q = app.world_mut().query::<&Text>();
        let all_texts: Vec<String> = q.iter(app.world()).map(|t| t.0.clone()).collect();
        assert!(
            all_texts.iter().any(|t| t.contains(expected_tag)),
            "Expected SupportDialogueCutscene UI for {:?} to contain {}, got {:?}",
            pair,
            expected_tag,
            all_texts
        );
    }
}

#[test]
fn squad_view_displays_unit_level_next_to_hp() {
    use crate::screens::{NavigationContext, Screen};

    let mut save_data = SaveData::default();
    save_data.characters[0].level = 15; // Active unit 0 (Yachie)
    save_data.characters[6].level = 20; // Bench unit 6 (EagleSpirit)

    let mut app = build_headless_test_app(save_data, None, None);
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Squad);
    for _ in 0..3 {
        app.update();
    }

    let collect_hp_rows = |app: &mut App| -> Vec<Vec<String>> {
        let mut rows = Vec::new();
        let mut parent_q = app.world_mut().query::<&Children>();
        let parents: Vec<Vec<Entity>> = parent_q
            .iter(app.world())
            .map(|ch| ch.iter().collect())
            .collect();
        for children in parents {
            let texts: Vec<String> = children
                .iter()
                .filter_map(|&e| app.world().entity(e).get::<Text>().map(|t| t.0.clone()))
                .collect();
            if texts.first().map(String::as_str) == Some("HP:") {
                rows.push(texts);
            }
        }
        rows
    };

    let squad_rows = collect_hp_rows(&mut app);
    assert_eq!(squad_rows.len(), 6);
    assert_eq!(squad_rows[0][0], "HP:");
    assert_eq!(squad_rows[0][2], "LVL:");
    assert_eq!(squad_rows[0][3], "15");
    assert_eq!(squad_rows[1][2], "LVL:");
    assert_eq!(squad_rows[1][3], "10");

    // Also verify ChangeUnit compares bench unit level against the selected squad unit (15 -> 20 = "+5")
    app.world_mut()
        .resource_mut::<NavigationContext>()
        .changing_character_index = Some(0);
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::ChangeUnit);
    for _ in 0..3 {
        app.update();
    }

    let bench_rows = collect_hp_rows(&mut app);
    assert_eq!(bench_rows.len(), 3);
    assert_eq!(bench_rows[0][0], "HP:");
    assert_eq!(bench_rows[0][2], "LVL:");
    assert_eq!(bench_rows[0][3], "20 (+5)");
}

#[test]
fn battle_hud_places_rewards_on_left_and_weapon_triangle_below_right_buttons() {
    use crate::assets::GameAssets;
    use crate::battle::hud::{
        BattleHudButton, BattleRewardCounter, BattleRewardsHudRow, DragBarFill,
        WeaponTriangleHudRow,
    };
    use crate::battle::state::BattleState;
    use crate::screens::{NavigationContext, Screen};

    let mut app = build_headless_test_app(SaveData::default(), None, None);
    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::GreavesOfClay;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }

    // 1. Verify WeaponTriangleHudRow is directly below the ToggleDragMode + GiveUp button row in the right column.
    let tri_entity = app
        .world_mut()
        .query_filtered::<Entity, With<WeaponTriangleHudRow>>()
        .single(app.world())
        .expect("WeaponTriangleHudRow should exist in battle HUD");
    let right_col = app
        .world()
        .entity(tri_entity)
        .get::<ChildOf>()
        .expect("WeaponTriangleHudRow should have a parent right column")
        .parent();
    let right_children: Vec<Entity> = app
        .world()
        .entity(right_col)
        .get::<Children>()
        .expect("Right column should have children")
        .iter()
        .collect();
    assert_eq!(
        right_children.len(),
        2,
        "Right HUD column should have 2 rows: buttons row + weapon triangle row"
    );
    assert_eq!(
        right_children[1], tri_entity,
        "Weapon triangle should be the second row below the buttons"
    );
    let buttons_row = right_children[0];
    let button_kinds: Vec<bool> = app
        .world()
        .entity(buttons_row)
        .get::<Children>()
        .expect("Buttons row should have children")
        .iter()
        .filter_map(|e| app.world().entity(e).get::<BattleHudButton>())
        .map(|b| matches!(b, BattleHudButton::ToggleDragMode | BattleHudButton::GiveUp))
        .collect();
    assert_eq!(button_kinds, vec![true, true]);
    assert_eq!(
        app.world()
            .entity(tri_entity)
            .get::<Children>()
            .expect("Weapon triangle should have 7 icon children")
            .len(),
        7
    );

    // 2. Verify BattleRewardsHudRow is in the left column below the drag timer bar, with coin/exp/chest icons.
    let rewards_entity = app
        .world_mut()
        .query_filtered::<Entity, With<BattleRewardsHudRow>>()
        .single(app.world())
        .expect("BattleRewardsHudRow should exist in battle HUD");
    let left_col = app
        .world()
        .entity(rewards_entity)
        .get::<ChildOf>()
        .expect("BattleRewardsHudRow should have a parent left column")
        .parent();
    assert_ne!(left_col, right_col);
    let left_children: Vec<Entity> = app
        .world()
        .entity(left_col)
        .get::<Children>()
        .expect("Left column should have children")
        .iter()
        .collect();
    assert_eq!(left_children.len(), 2);
    assert_eq!(left_children[1], rewards_entity);

    // DragBarFill is an ancestor-descendant of left_children[0]
    let drag_fill = app
        .world_mut()
        .query_filtered::<Entity, With<DragBarFill>>()
        .single(app.world())
        .expect("DragBarFill should exist");
    let mut cur = drag_fill;
    let mut under_left_top_row = false;
    while let Some(parent) = app.world().entity(cur).get::<ChildOf>() {
        cur = parent.parent();
        if cur == left_children[0] {
            under_left_top_row = true;
            break;
        }
    }
    assert!(
        under_left_top_row,
        "Drag timer bar should be in the first row of the left HUD column"
    );

    // Verify all 3 reward icons match GameAssets handles and start at "0"
    let (coin_id, exp_id, chest_id) = {
        let assets = app.world().resource::<GameAssets>();
        (
            assets.coin_icon.id(),
            assets.exp_icon.id(),
            assets.chest_icon.id(),
        )
    };
    let reward_items: Vec<Entity> = app
        .world()
        .entity(rewards_entity)
        .get::<Children>()
        .expect("Rewards row should have 3 items")
        .iter()
        .collect();
    assert_eq!(reward_items.len(), 3);
    let mut icon_ids = Vec::new();
    for item in reward_items {
        for child in app.world().entity(item).get::<Children>().unwrap().iter() {
            if let Some(img) = app.world().entity(child).get::<ImageNode>() {
                icon_ids.push(img.image.id());
            }
        }
    }
    assert_eq!(icon_ids, vec![coin_id, exp_id, chest_id]);

    let read_counters = |app: &mut App| -> HashMap<&'static str, String> {
        let mut q = app.world_mut().query::<(&BattleRewardCounter, &Text)>();
        q.iter(app.world())
            .map(|(k, t)| {
                let name = match k {
                    BattleRewardCounter::Money => "money",
                    BattleRewardCounter::Exp => "exp",
                    BattleRewardCounter::Chest => "chest",
                };
                (name, t.0.clone())
            })
            .collect()
    };

    let initial = read_counters(&mut app);
    assert_eq!(initial.get("money").map(String::as_str), Some("0"));
    assert_eq!(initial.get("exp").map(String::as_str), Some("0"));
    assert_eq!(initial.get("chest").map(String::as_str), Some("0"));

    // 3. Updating BattleState reward counters reflects live in the HUD.
    {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.money_earned = 250;
        battle.exp_earned = 120;
        battle.chests_earned = 3;
    }
    app.update();

    let updated = read_counters(&mut app);
    assert_eq!(updated.get("money").map(String::as_str), Some("250"));
    assert_eq!(updated.get("exp").map(String::as_str), Some("120"));
    assert_eq!(updated.get("chest").map(String::as_str), Some("3"));
}

#[test]
fn settings_reset_data_confirmation_popup_cancel_and_confirm() {
    use crate::menus::Menu;
    use crate::menus::settings::{ResetConfirmPopup, SettingsButton};
    use crate::theme::interaction::UiButtonActivated;

    let mut modified_save = SaveData {
        music_volume: 0.25,
        music_enabled: false,
        sound_effects_volume: 0.4,
        sound_effects_enabled: false,
        locale: Locale::Es,
        dissolve_animation_enabled: false,
        unit_dissolve_duration: 4.25,
        boss_dissolve_duration: 5.0,
        active_units: vec![0, 1],
        ..SaveData::default()
    };
    modified_save.mark_chapter_cleared(ChapterId::GreavesOfClay);

    let mut app = build_headless_test_app(modified_save, None, None);
    app.world_mut()
        .resource_mut::<NextState<Menu>>()
        .set(Menu::Settings);
    for _ in 0..3 {
        app.update();
    }

    // Initially no confirmation popup
    assert_eq!(
        app.world_mut()
            .query::<&ResetConfirmPopup>()
            .iter(app.world())
            .count(),
        0
    );

    let find_button = |app: &mut App, pred: fn(&SettingsButton) -> bool| -> Entity {
        app.world_mut()
            .query::<(Entity, &SettingsButton)>()
            .iter(app.world())
            .find_map(|(e, b)| pred(b).then_some(e))
            .expect("Expected SettingsButton entity")
    };

    // 1. Click ResetData -> spawns popup
    let reset_btn = find_button(&mut app, |b| matches!(b, SettingsButton::ResetData));
    app.world_mut().write_message(UiButtonActivated(reset_btn));
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(
        app.world_mut()
            .query::<&ResetConfirmPopup>()
            .iter(app.world())
            .count(),
        1
    );

    // 2. Click CancelReset -> closes popup without modifying SaveData
    let cancel_btn = find_button(&mut app, |b| matches!(b, SettingsButton::CancelReset));
    app.world_mut().write_message(UiButtonActivated(cancel_btn));
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(
        app.world_mut()
            .query::<&ResetConfirmPopup>()
            .iter(app.world())
            .count(),
        0
    );
    assert!((app.world().resource::<SaveData>().music_volume - 0.25).abs() < 1e-5);
    assert!(!app.world().resource::<SaveData>().music_enabled);
    assert!(!app.world().resource::<SaveData>().sound_effects_enabled);
    assert!(
        app.world()
            .resource::<SaveData>()
            .is_chapter_cleared(ChapterId::GreavesOfClay)
    );

    // 3. Re-open popup and click ConfirmReset -> closes popup and resets SaveData + Localization
    let reset_btn = find_button(&mut app, |b| matches!(b, SettingsButton::ResetData));
    app.world_mut().write_message(UiButtonActivated(reset_btn));
    for _ in 0..2 {
        app.update();
    }
    let confirm_btn = find_button(&mut app, |b| matches!(b, SettingsButton::ConfirmReset));
    app.world_mut()
        .write_message(UiButtonActivated(confirm_btn));
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(
        app.world_mut()
            .query::<&ResetConfirmPopup>()
            .iter(app.world())
            .count(),
        0
    );

    let save = app.world().resource::<SaveData>();
    assert!((save.music_volume - 1.0).abs() < 1e-5);
    assert!(save.music_enabled);
    assert!((save.sound_effects_volume - 1.0).abs() < 1e-5);
    assert!(save.sound_effects_enabled);
    assert_eq!(save.locale, Locale::En);
    assert!(save.allow_diagonal_movement);
    assert!(save.dissolve_animation_enabled);
    assert!((save.unit_dissolve_duration - 1.5).abs() < 1e-5);
    assert!((save.boss_dissolve_duration - 2.0).abs() < 1e-5);
    assert_eq!(save.active_units, vec![0, 1, 2, 3, 4, 5]);
    assert!(!save.is_chapter_cleared(ChapterId::GreavesOfClay));
    assert_eq!(app.world().resource::<Localization>().locale, Locale::En);
}

#[test]
fn diagonal_movement_setting_and_drag_behavior() {
    use std::time::Duration;

    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::window::{PrimaryWindow, WindowResolution};

    use crate::battle::grid::cell_to_board_local;
    use crate::battle::state::{BattlePhase, BattleState};
    use crate::menus::Menu;
    use crate::menus::settings::SettingsButton;
    use crate::screens::{NavigationContext, Screen};
    use crate::theme::interaction::UiButtonActivated;

    // 1. Settings button toggles `SaveData.allow_diagonal_movement`
    let window = Window {
        resolution: WindowResolution::new(720, 960),
        ..default()
    };
    let mut app = build_headless_test_app(
        SaveData::default(),
        Some(window),
        Some(Duration::from_millis(16)),
    );
    assert!(app.world().resource::<SaveData>().allow_diagonal_movement);

    app.world_mut()
        .resource_mut::<NextState<Menu>>()
        .set(Menu::Settings);
    for _ in 0..3 {
        app.update();
    }
    let diag_btn = app
        .world_mut()
        .query::<(Entity, &SettingsButton)>()
        .iter(app.world())
        .find_map(|(e, b)| matches!(b, SettingsButton::ToggleDiagonalMovement).then_some(e))
        .expect("ToggleDiagonalMovement button should exist");
    app.world_mut().write_message(UiButtonActivated(diag_btn));
    app.update();
    assert!(!app.world().resource::<SaveData>().allow_diagonal_movement);

    // 2. Enter Battle with GreavesOfClay; verify BattleState inherits `allow_diagonal_movement = false`
    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::GreavesOfClay;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        !app.world()
            .resource::<BattleState>()
            .allow_diagonal_movement
    );

    // Set up a clean diagonal test scenario:
    //   p0 at (1, 1), allies p1 at (2, 1) and p2 at (1, 2), empty (2, 2).
    //   And two enemies at (4, 1) and (3, 2) flanking diagonal (3, 1) -> (4, 2).
    let (p0, p1, p2, p3) = {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        let p0 = battle.player_unit_ids[0];
        let p1 = battle.player_unit_ids[1];
        let p2 = battle.player_unit_ids[2];
        let p3 = battle.player_unit_ids[3];
        let e0 = battle.current_wave_enemy_ids[0];
        let e1 = battle.current_wave_enemy_ids[1];

        // Clear all units from grid and place test arrangement cleanly
        battle.grid = BattleGrid::new();
        for &uid in &battle.player_unit_ids.clone() {
            if let Some(u) = battle.units.get_mut(&uid) {
                u.removed_from_play = true;
            }
        }
        for &uid in &battle.current_wave_enemy_ids.clone() {
            if let Some(u) = battle.units.get_mut(&uid) {
                u.removed_from_play = true;
            }
        }
        let place = |battle: &mut BattleState, uid: UnitId, cell: IVec2| {
            battle.grid.set_unit(cell, Some(uid));
            if let Some(u) = battle.units.get_mut(&uid) {
                u.removed_from_play = false;
                u.cell = cell;
                u.board_pos = cell_to_board_local(cell);
            }
        };
        place(&mut battle, p0, IVec2::new(1, 1));
        place(&mut battle, p1, IVec2::new(2, 1));
        place(&mut battle, p2, IVec2::new(1, 2));
        place(&mut battle, p3, IVec2::new(3, 1));
        place(&mut battle, e0, IVec2::new(4, 1));
        place(&mut battle, e1, IVec2::new(3, 2));
        (p0, p1, p2, p3)
    };

    let window_entity = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .expect("PrimaryWindow should exist");

    // 3a. With diagonal DISABLED: dragging p3 from (3, 1) diagonally between enemies (4, 1) and (3, 2) to (4, 2) is BLOCKED.
    let pos_3_1 = cell_viewport_pos(&mut app, IVec2::new(3, 1));
    let pos_4_2 = cell_viewport_pos(&mut app, IVec2::new(4, 2));
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: pos_3_1,
        window: window_entity,
        force: None,
        id: 200,
    });
    app.update();
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: pos_4_2,
        window: window_entity,
        force: None,
        id: 200,
    });
    app.update();
    assert_eq!(
        app.world().resource::<BattleState>().units[&p3].cell,
        IVec2::new(3, 1),
        "With diagonal movement disabled, unit must not squeeze diagonally between two enemies"
    );
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Canceled,
        position: pos_3_1,
        window: window_entity,
        force: None,
        id: 200,
    });
    for _ in 0..3 {
        app.update();
    }

    // 3b. With diagonal DISABLED: dragging p0 from (1, 1) -> (2, 2) steps orthogonally through an ally bridge (never a direct diagonal swap).
    {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        battle.last_click_unit = None;
    }
    let pos_1_1 = cell_viewport_pos(&mut app, IVec2::new(1, 1));
    let pos_2_2 = cell_viewport_pos(&mut app, IVec2::new(2, 2));
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: pos_1_1,
        window: window_entity,
        force: None,
        id: 201,
    });
    app.update();
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: pos_2_2,
        window: window_entity,
        force: None,
        id: 201,
    });
    app.update();
    {
        let battle = app.world().resource::<BattleState>();
        assert_eq!(battle.units[&p0].cell, IVec2::new(2, 2));
        // Because movement was strictly orthogonal, either p1 or p2 had to be swapped into (1, 1)!
        assert!(
            battle.units[&p1].cell == IVec2::new(1, 1)
                || battle.units[&p2].cell == IVec2::new(1, 1),
            "Orthogonal-only drag must bridge through an orthogonal ally, got p1={:?}, p2={:?}",
            battle.units[&p1].cell,
            battle.units[&p2].cell
        );
    }
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Canceled,
        position: pos_2_2,
        window: window_entity,
        force: None,
        id: 201,
    });
    for _ in 0..3 {
        app.update();
    }

    // 4. Enable diagonal movement and reset p0/p1/p2/p3 positions!
    {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.allow_diagonal_movement = true;
        battle.phase = BattlePhase::PlayerIdle;
        battle.last_click_unit = None;
        for (uid, cell) in [
            (p0, IVec2::new(1, 1)),
            (p1, IVec2::new(2, 1)),
            (p2, IVec2::new(1, 2)),
            (p3, IVec2::new(3, 1)),
        ] {
            battle.grid.clear_unit_everywhere(uid);
            battle.grid.set_unit(cell, Some(uid));
            if let Some(u) = battle.units.get_mut(&uid) {
                u.cell = cell;
                u.board_pos = cell_to_board_local(cell);
            }
        }
    }

    // 4a. With diagonal ENABLED: dragging p0 (1, 1) -> (2, 2) swaps DIRECTLY diagonally without moving allies p1/p2!
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: pos_1_1,
        window: window_entity,
        force: None,
        id: 202,
    });
    app.update();
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: pos_2_2,
        window: window_entity,
        force: None,
        id: 202,
    });
    app.update();
    {
        let battle = app.world().resource::<BattleState>();
        assert_eq!(battle.units[&p0].cell, IVec2::new(2, 2));
        assert_eq!(
            battle.units[&p1].cell,
            IVec2::new(2, 1),
            "Direct diagonal drag must not disturb orthogonal ally p1"
        );
        assert_eq!(
            battle.units[&p2].cell,
            IVec2::new(1, 2),
            "Direct diagonal drag must not disturb orthogonal ally p2"
        );
    }
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Canceled,
        position: pos_2_2,
        window: window_entity,
        force: None,
        id: 202,
    });
    for _ in 0..3 {
        app.update();
    }

    // 4b. With diagonal ENABLED: dragging p3 (3, 1) -> (4, 2) slips cleanly between enemies at (4, 1) and (3, 2)!
    {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        battle.phase = BattlePhase::PlayerIdle;
        battle.last_click_unit = None;
    }
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: pos_3_1,
        window: window_entity,
        force: None,
        id: 203,
    });
    app.update();
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: pos_4_2,
        window: window_entity,
        force: None,
        id: 203,
    });
    app.update();
    assert_eq!(
        app.world().resource::<BattleState>().units[&p3].cell,
        IVec2::new(4, 2),
        "With diagonal movement enabled, unit should slip cleanly between two diagonally adjacent enemies"
    );
}

#[test]
fn killed_characters_spawn_full_portrait_dissolve_and_escaped_units_do_not() {
    use std::time::Duration;

    use bevy::shader::Shader;

    use crate::assets::GameAssets;
    use crate::battle::combat::start_dead_check;
    use crate::battle::dissolve::{
        PORTRAIT_DISSOLVE_SHADER_PATH, PortraitDissolveMaterial, PortraitDissolveVfx,
    };
    use crate::battle::state::{BattlePhase, BattleState, PostDeadNext};
    use crate::battle::vfx::SimpleParticle;
    use crate::screens::{NavigationContext, Screen};

    // 1. Verify the dissolve WESL shader asset exists on disk and compiles through Bevy's WESL ShaderCache.
    let shader_disk_path = Path::new("assets").join(PORTRAIT_DISSOLVE_SHADER_PATH);
    let shader_src = std::fs::read_to_string(&shader_disk_path)
        .unwrap_or_else(|e| panic!("Missing shader {:?}: {e}", shader_disk_path));
    let parsed_shader = Shader::from_wesl(shader_src, PORTRAIT_DISSOLVE_SHADER_PATH);
    assert!(
        !parsed_shader.imports.is_empty(),
        "Expected WESL shader to register Bevy 2D imports"
    );
    {
        use bevy::shader::{ShaderCache, ShaderCacheSource, ShaderDefVal};

        let mut cache: ShaderCache<String, ()> = ShaderCache::new((), |_, src, _| match src {
            ShaderCacheSource::Wgsl(wgsl) => Ok(wgsl),
            ShaderCacheSource::SpirV(_) => Ok(String::new()),
        });
        let stub_shaders = [
            (
                "embedded://bevy_sprite_render/mesh2d/vertex_output.wesl",
                "struct VertexOutput { @builtin(position) position: vec4<f32>, @location(0) world_position: vec4<f32>, @location(1) world_normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(5) @interpolate(flat) instance_index: u32 };",
            ),
            (
                "embedded://bevy_sprite_render/mesh2d/view_bindings.wesl",
                "struct ViewStub { color_grading: vec4<f32> }; @group(0) @binding(0) var<uniform> view: ViewStub;",
            ),
            (
                "embedded://bevy_core_pipeline/tonemapping.wesl",
                "fn tone_mapping(c: vec4<f32>, g: vec4<f32>) -> vec4<f32> { return c; }",
            ),
            (
                "embedded://bevy_render/color_operations.wesl",
                "fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> { return c; } fn linear_rgb_to_oklab(c: vec3<f32>) -> vec3<f32> { return c; }",
            ),
        ];
        let mut shader_assets = Assets::<Shader>::default();
        for (path, src) in stub_shaders {
            let shader = Shader::from_wesl(src, path);
            let id = shader_assets.add(shader.clone()).id();
            cache.set_shader(id, shader);
        }
        let main_id = shader_assets.add(parsed_shader.clone()).id();
        cache.set_shader(main_id, parsed_shader);

        for defs in [
            vec![ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 2)],
            vec![
                ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 2),
                "TONEMAP_IN_SHADER".into(),
                "SRGB_OUTPUT".into(),
            ],
            vec![
                ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 2),
                "OKLAB_OUTPUT".into(),
            ],
        ] {
            let compiled = cache
                .get(0, main_id, &defs)
                .unwrap_or_else(|e| panic!("WESL compilation failed for {defs:?}: {e:?}"));
            assert!(
                compiled.contains("fn fragment"),
                "Compiled WGSL should include fragment entrypoint"
            );
        }
    }

    // 2. Boot headless battle app with fixed 50ms ticks.
    let mut app =
        build_headless_test_app(SaveData::default(), None, Some(Duration::from_millis(50)));
    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::GreavesOfClay;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }

    // Wait briefly so full portrait images load from disk (tests aspect-ratio sync & silhouette sampling).
    for _ in 0..50 {
        app.update();
        let all_loaded = {
            let assets = app.world().resource::<GameAssets>();
            let images = app.world().resource::<Assets<Image>>();
            assets
                .full_portraits
                .values()
                .all(|h| images.get(h).is_some())
        };
        if all_loaded {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    // 3. Kill one enemy AND one player character simultaneously, and mark another enemy as escaped.
    let (killed_enemy, killed_enemy_char, killed_player, killed_player_char, escaped_enemy) = {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        let e0 = battle.current_wave_enemy_ids[0];
        let e1 = battle.current_wave_enemy_ids[1];
        let p0 = battle.player_unit_ids[0];

        let e0_char = battle.units[&e0].character_id;
        let p0_char = battle.units[&p0].character_id;

        // Kill p0 and e0; mark e1 as escaped (must NOT show death portrait dissolve).
        battle.units.get_mut(&p0).unwrap().current_stats.health = 0;
        battle.units.get_mut(&e0).unwrap().current_stats.health = 0;
        let e1_mut = battle.units.get_mut(&e1).unwrap();
        e1_mut.current_stats.health = 0;
        e1_mut.is_escaped = true;

        start_dead_check(
            &mut battle,
            PostDeadNext::StartPlayerTurn { same_cell: false },
        );
        (e0, e0_char, p0, p0_char, e1)
    };

    // Frame 1: first queued dead unit (killed_player) triggers immediately!
    app.update();
    {
        let mut q = app.world_mut().query::<&PortraitDissolveVfx>();
        let active: Vec<_> = q.iter(app.world()).collect();
        assert_eq!(
            active.len(),
            1,
            "First killed unit should immediately spawn a full-portrait dissolve"
        );
        assert_eq!(active[0].character_id, killed_player_char);
        assert!(active[0].is_player);
        let expected_handle = app
            .world()
            .resource::<GameAssets>()
            .full_portrait(killed_player_char);
        assert_eq!(active[0].portrait_image.id(), expected_handle.id());
        let mat = app
            .world()
            .resource::<Assets<PortraitDissolveMaterial>>()
            .get(&active[0].material)
            .expect("PortraitDissolveMaterial asset should exist");
        assert_eq!(mat.portrait_texture.id(), expected_handle.id());
    }

    // Advance 0.55s (11 ticks @ 50ms): second dead unit (killed_enemy) triggers while first is dissolving!
    for _ in 0..11 {
        app.update();
    }
    {
        let mut q = app.world_mut().query::<&PortraitDissolveVfx>();
        let active: Vec<_> = q.iter(app.world()).collect();
        assert_eq!(
            active.len(),
            2,
            "Second killed unit should spawn while first portrait is still dissolving"
        );
        let enemy_vfx = active
            .iter()
            .find(|v| v.character_id == killed_enemy_char && !v.is_player)
            .expect("Enemy full-portrait dissolve should be active");
        let player_vfx = active
            .iter()
            .find(|v| v.character_id == killed_player_char && v.is_player)
            .expect("Player full-portrait dissolve should still be active");

        // Newer portrait layers cleanly in front of older portrait.
        assert!(enemy_vfx.base_z > player_vfx.base_z);

        // First portrait must have progressed well into dissolve (> 0.1) and emitted ash particles.
        let player_mat = app
            .world()
            .resource::<Assets<PortraitDissolveMaterial>>()
            .get(&player_vfx.material)
            .unwrap();
        assert!(
            player_mat.uniform.params.x > 0.1,
            "Expected dissolve progress to advance, got {}",
            player_mat.uniform.params.x
        );

        let particle_count = app
            .world_mut()
            .query::<&SimpleParticle>()
            .iter(app.world())
            .count();
        assert!(
            particle_count > 0,
            "Expected rising ash/ember particles during portrait dissolve"
        );
    }

    // Advance 0.55s more: escaped_enemy triggers now — must NOT spawn a 3rd portrait dissolve!
    for _ in 0..11 {
        app.update();
    }
    {
        let escaped_started =
            app.world().resource::<BattleState>().units[&escaped_enemy].death_animation_started;
        assert!(
            escaped_started,
            "Escaped enemy should have been processed in DeadCheck"
        );
        let mut q = app.world_mut().query::<&PortraitDissolveVfx>();
        let active_chars: Vec<CharacterId> = q.iter(app.world()).map(|v| v.character_id).collect();
        // Only killed_player (if not yet finished) and killed_enemy should ever appear; never a 3rd portrait.
        assert!(
            active_chars.len() <= 2,
            "Escaped unit must not spawn a death portrait dissolve: {active_chars:?}"
        );
    }

    // Advance enough ticks for all dissolves and DeadCheck wait timers to finish cleanly.
    for _ in 0..55 {
        app.update();
    }
    {
        let remaining = app
            .world_mut()
            .query::<&PortraitDissolveVfx>()
            .iter(app.world())
            .count();
        assert_eq!(
            remaining, 0,
            "All portrait dissolve VFX entities should despawn once finished"
        );
        let battle = app.world().resource::<BattleState>();
        assert!(battle.units[&killed_player].removed_from_play);
        assert!(battle.units[&killed_enemy].removed_from_play);
        assert!(battle.units[&escaped_enemy].removed_from_play);
        assert!(
            !matches!(battle.phase, BattlePhase::DeadCheck { .. }),
            "Battle should advance cleanly past DeadCheck after dissolves finish, got {:?}",
            battle.phase
        );
    }
}

#[test]
fn settings_three_tabs_and_dissolve_duration_with_pop_in_hold() {
    use std::time::Duration;

    use crate::battle::combat::start_dead_check;
    use crate::battle::dissolve::{
        DEFAULT_BOSS_DISSOLVE_DURATION, DEFAULT_UNIT_DISSOLVE_DURATION, MAX_DISSOLVE_DURATION,
        MIN_DISSOLVE_DURATION, PortraitDissolveMaterial, PortraitDissolveVfx, pop_in_hold_seconds,
    };
    use crate::battle::state::{BattlePhase, BattleState, PostDeadNext};
    use crate::menus::Menu;
    use crate::menus::settings::{
        SettingsButton, SettingsMenuState, SettingsTab, SettingsTabPanel,
    };
    use crate::screens::{NavigationContext, Screen};
    use crate::theme::interaction::UiButtonActivated;

    let mut app =
        build_headless_test_app(SaveData::default(), None, Some(Duration::from_millis(50)));
    app.world_mut()
        .resource_mut::<NextState<Menu>>()
        .set(Menu::Settings);
    for _ in 0..3 {
        app.update();
    }

    let find_btn = |app: &mut App, pred: fn(&SettingsButton) -> bool| -> Entity {
        app.world_mut()
            .query::<(Entity, &SettingsButton)>()
            .iter(app.world())
            .find_map(|(e, b)| pred(b).then_some(e))
            .expect("Expected matching SettingsButton")
    };

    let is_descendant_of_tab = |app: &mut App, mut entity: Entity, tab: SettingsTab| -> bool {
        while let Some(parent) = app.world().entity(entity).get::<ChildOf>() {
            entity = parent.parent();
            if app
                .world()
                .entity(entity)
                .get::<SettingsTabPanel>()
                .is_some_and(|p| p.0 == tab)
            {
                return true;
            }
        }
        false
    };

    let visible_tabs = |app: &mut App| -> Vec<SettingsTab> {
        app.world_mut()
            .query::<(&SettingsTabPanel, &Node)>()
            .iter(app.world())
            .filter_map(|(p, n)| (n.display == Display::Flex).then_some(p.0))
            .collect()
    };

    // 1. Default tab is Gameplay, and each control lives in its expected tab panel.
    assert_eq!(
        app.world().resource::<SettingsMenuState>().active_tab,
        SettingsTab::Gameplay
    );
    assert_eq!(visible_tabs(&mut app), vec![SettingsTab::Gameplay]);

    for pred in [
        (|b: &SettingsButton| matches!(b, SettingsButton::ToggleLanguage))
            as fn(&SettingsButton) -> bool,
        |b| matches!(b, SettingsButton::ToggleDiagonalMovement),
        |b| matches!(b, SettingsButton::ToggleDissolveAnimation),
        |b| matches!(b, SettingsButton::ResetData),
    ] {
        let btn = find_btn(&mut app, pred);
        assert!(is_descendant_of_tab(&mut app, btn, SettingsTab::Gameplay));
    }
    for pred in [
        (|b: &SettingsButton| matches!(b, SettingsButton::ToggleMusic))
            as fn(&SettingsButton) -> bool,
        |b| matches!(b, SettingsButton::MusicDown),
        |b| matches!(b, SettingsButton::MusicUp),
        |b| matches!(b, SettingsButton::ToggleSfx),
        |b| matches!(b, SettingsButton::SfxDown),
        |b| matches!(b, SettingsButton::SfxUp),
    ] {
        let btn = find_btn(&mut app, pred);
        assert!(is_descendant_of_tab(&mut app, btn, SettingsTab::Sound));
    }
    for pred in [
        (|b: &SettingsButton| matches!(b, SettingsButton::UnitDissolveDown))
            as fn(&SettingsButton) -> bool,
        |b| matches!(b, SettingsButton::UnitDissolveUp),
        |b| matches!(b, SettingsButton::BossDissolveDown),
        |b| matches!(b, SettingsButton::BossDissolveUp),
    ] {
        let btn = find_btn(&mut app, pred);
        assert!(is_descendant_of_tab(&mut app, btn, SettingsTab::Graphic));
    }

    // 2. Switch to Sound tab, then Graphic tab; verify active panel visibility updates cleanly.
    let sound_tab_btn = find_btn(&mut app, |b| {
        matches!(b, SettingsButton::SelectTab(SettingsTab::Sound))
    });
    app.world_mut()
        .write_message(UiButtonActivated(sound_tab_btn));
    app.update();
    assert_eq!(visible_tabs(&mut app), vec![SettingsTab::Sound]);

    let graphic_tab_btn = find_btn(&mut app, |b| {
        matches!(b, SettingsButton::SelectTab(SettingsTab::Graphic))
    });
    app.world_mut()
        .write_message(UiButtonActivated(graphic_tab_btn));
    app.update();
    assert_eq!(visible_tabs(&mut app), vec![SettingsTab::Graphic]);

    // 3. Test 0.25s stepping and [1.0, 5.0] clamping for unit & boss dissolve duration.
    assert!(
        (app.world().resource::<SaveData>().unit_dissolve_duration
            - DEFAULT_UNIT_DISSOLVE_DURATION)
            .abs()
            < 1e-5
    );
    assert!(
        (app.world().resource::<SaveData>().boss_dissolve_duration
            - DEFAULT_BOSS_DISSOLVE_DURATION)
            .abs()
            < 1e-5
    );

    let unit_down = find_btn(&mut app, |b| matches!(b, SettingsButton::UnitDissolveDown));
    let unit_up = find_btn(&mut app, |b| matches!(b, SettingsButton::UnitDissolveUp));
    let boss_up = find_btn(&mut app, |b| matches!(b, SettingsButton::BossDissolveUp));

    // Clamp at MIN (1.0s)
    for _ in 0..6 {
        app.world_mut().write_message(UiButtonActivated(unit_down));
        app.update();
    }
    assert!(
        (app.world().resource::<SaveData>().unit_dissolve_duration - MIN_DISSOLVE_DURATION).abs()
            < 1e-5
    );

    // Step unit up to 4.0s (12 steps of 0.25s from 1.0s)
    for _ in 0..12 {
        app.world_mut().write_message(UiButtonActivated(unit_up));
        app.update();
    }
    assert!((app.world().resource::<SaveData>().unit_dissolve_duration - 4.0).abs() < 1e-5);

    // Clamp boss at MAX (5.0s)
    for _ in 0..20 {
        app.world_mut().write_message(UiButtonActivated(boss_up));
        app.update();
    }
    assert!(
        (app.world().resource::<SaveData>().boss_dissolve_duration - MAX_DISSOLVE_DURATION).abs()
            < 1e-5
    );

    // 4. Enter Battle with unit_dissolve_duration = 4.0s -> verify pop_in_hold == 4.0 / 8.0 == 0.5s!
    assert!((pop_in_hold_seconds(4.0) - 0.5).abs() < 1e-5);
    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::GreavesOfClay;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }

    {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        assert!(battle.dissolve_animation_enabled);
        assert!((battle.unit_dissolve_duration - 4.0).abs() < 1e-5);
        assert!((battle.boss_dissolve_duration - 5.0).abs() < 1e-5);

        let e0 = battle.current_wave_enemy_ids[0];
        battle.units.get_mut(&e0).unwrap().current_stats.health = 0;
        start_dead_check(
            &mut battle,
            PostDeadNext::StartPlayerTurn { same_cell: false },
        );
    }

    // Frame 1 spawns the dissolve with duration = 4.0s
    app.update();
    // Advance 9 ticks = 0.45s (still inside the 0.50s = 4.0/8 pop-in hold -> dissolve_progress == 0.0!)
    for _ in 0..9 {
        app.update();
    }
    {
        let mut q = app.world_mut().query::<&PortraitDissolveVfx>();
        let vfx = q
            .single(app.world())
            .expect("Unit dissolve should be active");
        assert!((vfx.duration - 4.0).abs() < 1e-5);
        let mat = app
            .world()
            .resource::<Assets<PortraitDissolveMaterial>>()
            .get(&vfx.material)
            .unwrap();
        assert!(
            mat.uniform.params.x <= 1e-5,
            "Dissolve progress should still be 0.0 during 1/8 pop-in hold (t={:.2}s < 0.50s), got {}",
            vfx.elapsed,
            mat.uniform.params.x
        );
    }

    // Advance 4 more ticks -> t = 0.65s (> 0.50s pop-in hold) -> dissolve must now be progressing!
    for _ in 0..4 {
        app.update();
    }
    {
        let mut q = app.world_mut().query::<&PortraitDissolveVfx>();
        let vfx = q
            .single(app.world())
            .expect("Unit dissolve should still be active");
        let mat = app
            .world()
            .resource::<Assets<PortraitDissolveMaterial>>()
            .get(&vfx.material)
            .unwrap();
        assert!(
            mat.uniform.params.x > 0.01,
            "Dissolve progress should advance after 1/8 pop-in hold (t={:.2}s > 0.50s), got {}",
            vfx.elapsed,
            mat.uniform.params.x
        );
    }

    // 5. Disable Dissolve Animation in Settings -> verify killed units skip full-portrait dissolve
    //    while still removing the unit cleanly after the normal tile death fade.
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Title);
    for _ in 0..3 {
        app.update();
    }
    app.world_mut()
        .resource_mut::<NextState<Menu>>()
        .set(Menu::Settings);
    for _ in 0..3 {
        app.update();
    }
    let toggle_dissolve = find_btn(&mut app, |b| {
        matches!(b, SettingsButton::ToggleDissolveAnimation)
    });
    app.world_mut()
        .write_message(UiButtonActivated(toggle_dissolve));
    app.update();
    assert!(
        !app.world()
            .resource::<SaveData>()
            .dissolve_animation_enabled
    );

    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }
    let killed_id = {
        let mut battle = app.world_mut().resource_mut::<BattleState>();
        assert!(!battle.dissolve_animation_enabled);
        let e0 = battle.current_wave_enemy_ids[0];
        battle.units.get_mut(&e0).unwrap().current_stats.health = 0;
        start_dead_check(
            &mut battle,
            PostDeadNext::StartPlayerTurn { same_cell: false },
        );
        e0
    };

    for _ in 0..5 {
        app.update();
        let count = app
            .world_mut()
            .query::<&PortraitDissolveVfx>()
            .iter(app.world())
            .count();
        assert_eq!(
            count, 0,
            "Disabled dissolve setting must not spawn full-portrait dissolve VFX"
        );
    }
    for _ in 0..30 {
        app.update();
    }
    let battle = app.world().resource::<BattleState>();
    assert!(battle.units[&killed_id].removed_from_play);
    assert!(!matches!(battle.phase, BattlePhase::DeadCheck { .. }));
}

#[test]
fn mobile_viewport_auto_scales_ui_to_fit_reference_layout() {
    use bevy::window::{PrimaryWindow, WindowResolution};

    // 1. Unit checks for compute_ui_scale across desktop, mobile portrait, mobile landscape, and edge cases.
    assert!((crate::compute_ui_scale(720.0, 960.0) - 1.0).abs() < 1e-5);
    assert!((crate::compute_ui_scale(412.0, 549.3333) - (412.0 / 720.0)).abs() < 1e-4);
    assert!((crate::compute_ui_scale(390.0, 520.0) - (390.0 / 720.0)).abs() < 1e-4);
    assert!((crate::compute_ui_scale(270.0, 360.0) - 0.375).abs() < 1e-5);
    assert!((crate::compute_ui_scale(1080.0, 1440.0) - 1.5).abs() < 1e-5);
    assert!((crate::compute_ui_scale(0.0, 0.0) - 1.0).abs() < 1e-5);

    // 2. Simulate Pixel 6a / 8a Android Chrome portrait viewport (412 x 549 CSS px @ 2.625 DPR = 1082 x 1441 physical).
    let pixel_window = Window {
        resolution: WindowResolution::new(1082, 1441).with_scale_factor_override(2.625),
        ..default()
    };
    let mut app = build_headless_test_app(SaveData::default(), Some(pixel_window), None);
    app.update();

    let expected_scale = (1082.0_f32 / 2.625 / 720.0).min(1441.0_f32 / 2.625 / 960.0);
    let actual_scale = app.world().resource::<UiScale>().0;
    assert!(
        (actual_scale - expected_scale).abs() < 1e-4,
        "Expected UiScale {expected_scale:.4} on Pixel 6a viewport, got {actual_scale:.4}"
    );

    // Effective UI logical viewport width/height = physical / (dpr * ui_scale) should match 720 x 960!
    let eff_ui_w = 1082.0 / (2.625 * actual_scale);
    let eff_ui_h = 1441.0 / (2.625 * actual_scale);
    assert!(
        (eff_ui_w - 720.0).abs() < 2.0 && (eff_ui_h - 960.0).abs() < 2.0,
        "Effective UI layout space should match 720x960, got {eff_ui_w:.1}x{eff_ui_h:.1}"
    );

    // 3. Resizing dynamically (e.g. rotating to landscape or switching to desktop size) updates UiScale immediately.
    {
        let mut wq = app
            .world_mut()
            .query_filtered::<&mut Window, With<PrimaryWindow>>();
        let mut win = wq.single_mut(app.world_mut()).unwrap();
        win.resolution.set_physical_resolution(720, 960);
        win.resolution.set_scale_factor_override(Some(1.0));
    }
    app.update();
    assert!(
        (app.world().resource::<UiScale>().0 - 1.0).abs() < 1e-4,
        "Resizing back to 720x960 @ 1.0 DPR should restore UiScale(1.0)"
    );
}

#[test]
fn gameplay_pause_menu_freezes_pausable_systems_and_reuses_settings_menu() {
    use std::time::Duration;

    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    use crate::Pause;
    use crate::battle::state::{BattlePhase, BattleState};
    use crate::menus::Menu;
    use crate::menus::pause::PauseButton;
    use crate::menus::settings::SettingsButton;
    use crate::screens::gameplay::PauseOverlay;
    use crate::screens::{NavigationContext, Screen};
    use crate::theme::interaction::UiButtonActivated;

    let mut app =
        build_headless_test_app(SaveData::default(), None, Some(Duration::from_millis(50)));

    // Enter Gameplay (GreavesOfClay starts in EnemyWaveAppear with a ticking timer)
    app.world_mut()
        .resource_mut::<NavigationContext>()
        .selected_chapter = ChapterId::GreavesOfClay;
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        *app.world().resource::<State<Screen>>().get(),
        Screen::Gameplay
    );
    assert_eq!(*app.world().resource::<State<Menu>>().get(), Menu::None);
    assert_eq!(*app.world().resource::<State<Pause>>().get(), Pause(false));

    // Press KeyP to pause gameplay (via Bevy's real KeyboardInput message pipeline)
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::KeyP,
        logical_key: Key::Character("p".into()),
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.update();
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::KeyP,
        logical_key: Key::Character("p".into()),
        state: ButtonState::Released,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.update();

    assert_eq!(*app.world().resource::<State<Pause>>().get(), Pause(true));
    assert_eq!(*app.world().resource::<State<Menu>>().get(), Menu::Pause);
    assert_eq!(
        app.world_mut()
            .query::<&PauseOverlay>()
            .iter(app.world())
            .count(),
        1
    );

    // Verify PausableSystems are frozen while paused: EnemyWaveAppear timer does not advance
    let phase_timer_before = match &app.world().resource::<BattleState>().phase {
        BattlePhase::EnemyWaveAppear { timer, .. } => *timer,
        other => panic!("Expected EnemyWaveAppear phase, got {other:?}"),
    };
    for _ in 0..10 {
        app.update();
    }
    let phase_timer_after = match &app.world().resource::<BattleState>().phase {
        BattlePhase::EnemyWaveAppear { timer, .. } => *timer,
        other => panic!("Expected EnemyWaveAppear phase while paused, got {other:?}"),
    };
    assert!(
        (phase_timer_after - phase_timer_before).abs() < 1e-6,
        "Battle timer should remain frozen while Pause(true): before={phase_timer_before}, after={phase_timer_after}"
    );

    // Open Settings from Pause menu -> stays on Screen::Gameplay & Pause(true), toggles diagonal movement live
    let settings_btn = app
        .world_mut()
        .query::<(Entity, &PauseButton)>()
        .iter(app.world())
        .find_map(|(e, b)| matches!(b, PauseButton::Settings).then_some(e))
        .expect("PauseButton::Settings should exist");
    app.world_mut()
        .write_message(UiButtonActivated(settings_btn));
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(*app.world().resource::<State<Menu>>().get(), Menu::Settings);
    assert_eq!(*app.world().resource::<State<Pause>>().get(), Pause(true));

    let diag_btn = app
        .world_mut()
        .query::<(Entity, &SettingsButton)>()
        .iter(app.world())
        .find_map(|(e, b)| matches!(b, SettingsButton::ToggleDiagonalMovement).then_some(e))
        .expect("ToggleDiagonalMovement button should exist");
    app.world_mut().write_message(UiButtonActivated(diag_btn));
    app.update();
    assert!(!app.world().resource::<SaveData>().allow_diagonal_movement);
    assert!(
        !app.world()
            .resource::<BattleState>()
            .allow_diagonal_movement
    );

    // Return from Settings goes back to Menu::Pause (not Menu::Main)
    let return_btn = app
        .world_mut()
        .query::<(Entity, &SettingsButton)>()
        .iter(app.world())
        .find_map(|(e, b)| matches!(b, SettingsButton::Return).then_some(e))
        .expect("SettingsButton::Return should exist");
    app.world_mut().write_message(UiButtonActivated(return_btn));
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(*app.world().resource::<State<Menu>>().get(), Menu::Pause);

    // Continue closes Menu::Pause, unpauses, and despawns PauseOverlay
    let continue_btn = app
        .world_mut()
        .query::<(Entity, &PauseButton)>()
        .iter(app.world())
        .find_map(|(e, b)| matches!(b, PauseButton::Continue).then_some(e))
        .expect("PauseButton::Continue should exist");
    app.world_mut()
        .write_message(UiButtonActivated(continue_btn));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(*app.world().resource::<State<Menu>>().get(), Menu::None);
    assert_eq!(*app.world().resource::<State<Pause>>().get(), Pause(false));
    assert_eq!(
        app.world_mut()
            .query::<&PauseOverlay>()
            .iter(app.world())
            .count(),
        0
    );
}

#[test]
fn settings_sound_toggles_mute_audio_and_disable_steppers() {
    use bevy::audio::Volume;
    use bevy::ui::InteractionDisabled;

    use crate::assets::GameAssets;
    use crate::audio::{MUSIC_BUS_BASE_GAIN, MusicCommand, MusicTrack, PlaySfxEvent, SfxTrack};
    use crate::menus::Menu;
    use crate::menus::settings::SettingsButton;
    use crate::theme::interaction::{StyledButton, UiButtonActivated};

    // 1. Legacy SaveData JSON without music_enabled / sound_effects_enabled defaults both to true.
    let mut legacy_json = serde_json::to_value(SaveData::default()).unwrap();
    let obj = legacy_json.as_object_mut().unwrap();
    obj.remove("music_enabled");
    obj.remove("sound_effects_enabled");
    let parsed: SaveData = serde_json::from_value(legacy_json).unwrap();
    assert!(parsed.music_enabled);
    assert!(parsed.sound_effects_enabled);

    // 2. Open Settings with custom non-default volumes.
    let initial_save = SaveData {
        music_volume: 0.65,
        sound_effects_volume: 0.55,
        ..SaveData::default()
    };
    let mut app = build_headless_test_app(initial_save, None, None);
    app.world_mut()
        .resource_mut::<NextState<Menu>>()
        .set(Menu::Settings);
    for _ in 0..3 {
        app.update();
    }

    let find_btn = |app: &mut App, pred: fn(&SettingsButton) -> bool| -> Entity {
        app.world_mut()
            .query::<(Entity, &SettingsButton)>()
            .iter(app.world())
            .find_map(|(e, b)| pred(b).then_some(e))
            .expect("Expected matching SettingsButton")
    };

    let assert_stepper_disabled = |app: &mut App, entity: Entity, expected: bool| {
        let styled = app
            .world()
            .entity(entity)
            .get::<StyledButton>()
            .expect("Stepper button should have StyledButton");
        assert_eq!(styled.disabled, expected);
        assert_eq!(
            app.world().entity(entity).contains::<InteractionDisabled>(),
            expected
        );
    };

    let toggle_music = find_btn(&mut app, |b| matches!(b, SettingsButton::ToggleMusic));
    let music_down = find_btn(&mut app, |b| matches!(b, SettingsButton::MusicDown));
    let music_up = find_btn(&mut app, |b| matches!(b, SettingsButton::MusicUp));
    let toggle_sfx = find_btn(&mut app, |b| matches!(b, SettingsButton::ToggleSfx));
    let sfx_down = find_btn(&mut app, |b| matches!(b, SettingsButton::SfxDown));
    let sfx_up = find_btn(&mut app, |b| matches!(b, SettingsButton::SfxUp));
    let toggle_dissolve = find_btn(&mut app, |b| {
        matches!(b, SettingsButton::ToggleDissolveAnimation)
    });
    let unit_down = find_btn(&mut app, |b| matches!(b, SettingsButton::UnitDissolveDown));
    let unit_up = find_btn(&mut app, |b| matches!(b, SettingsButton::UnitDissolveUp));
    let boss_down = find_btn(&mut app, |b| matches!(b, SettingsButton::BossDissolveDown));
    let boss_up = find_btn(&mut app, |b| matches!(b, SettingsButton::BossDissolveUp));

    // All steppers start enabled.
    for btn in [
        music_down, music_up, sfx_down, sfx_up, unit_down, unit_up, boss_down, boss_up,
    ] {
        assert_stepper_disabled(&mut app, btn, false);
    }

    // Start a music track so we can verify toggling Music off keeps the MusicTrack alive.
    let bgm_handle = app.world().resource::<GameAssets>().music_battle.clone();
    let sfx_handle = app.world().resource::<GameAssets>().sfx_button.clone();
    app.world_mut().write_message(MusicCommand::Play {
        source: bgm_handle,
        volume_db: 0.0,
    });
    app.update();
    {
        let mut q = app.world_mut().query::<(&MusicTrack, &PlaybackSettings)>();
        let (_, settings) = q.single(app.world()).expect("MusicTrack should exist");
        assert_eq!(settings.volume, Volume::Linear(MUSIC_BUS_BASE_GAIN * 0.65));
    }

    // 3. Disable Music -> preserves music_volume, zeroes effective volume, keeps MusicTrack alive,
    //    and disables MusicDown / MusicUp steppers.
    app.world_mut()
        .write_message(UiButtonActivated(toggle_music));
    for _ in 0..2 {
        app.update();
    }
    {
        let save = app.world().resource::<SaveData>();
        assert!(!save.music_enabled);
        assert!((save.music_volume - 0.65).abs() < 1e-5);
        assert!(save.effective_music_volume().abs() < 1e-6);
    }
    assert_eq!(
        app.world_mut()
            .query::<&MusicTrack>()
            .iter(app.world())
            .count(),
        1,
        "Disabling music should keep active MusicTrack alive for seamless resume"
    );
    assert_stepper_disabled(&mut app, music_down, true);
    assert_stepper_disabled(&mut app, music_up, true);
    // Activating disabled Music stepper buttons must be ignored.
    app.world_mut().write_message(UiButtonActivated(music_down));
    app.world_mut().write_message(UiButtonActivated(music_up));
    app.update();
    assert!((app.world().resource::<SaveData>().music_volume - 0.65).abs() < 1e-5);

    // Re-enable Music -> restores effective volume and re-enables steppers.
    app.world_mut()
        .write_message(UiButtonActivated(toggle_music));
    for _ in 0..2 {
        app.update();
    }
    {
        let save = app.world().resource::<SaveData>();
        assert!(save.music_enabled);
        assert!((save.effective_music_volume() - 0.65).abs() < 1e-5);
    }
    assert_stepper_disabled(&mut app, music_down, false);
    assert_stepper_disabled(&mut app, music_up, false);

    // 4. Lowering music volume to 0% stays independent of music_enabled.
    for _ in 0..15 {
        app.world_mut().write_message(UiButtonActivated(music_down));
        app.update();
    }
    {
        let save = app.world().resource::<SaveData>();
        assert!(save.music_enabled);
        assert!(save.music_volume.abs() < 1e-5);
        assert!(save.effective_music_volume().abs() < 1e-5);
    }

    // 5. Disable Sound Effects -> preserves sound_effects_volume, disables SfxDown/SfxUp,
    //    and prevents PlaySfxEvent from spawning new SfxTrack entities.
    let existing_sfx: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<SfxTrack>>()
        .iter(app.world())
        .collect();
    for e in existing_sfx {
        app.world_mut().despawn(e);
    }

    app.world_mut().write_message(UiButtonActivated(toggle_sfx));
    for _ in 0..2 {
        app.update();
    }
    {
        let save = app.world().resource::<SaveData>();
        assert!(!save.sound_effects_enabled);
        assert!((save.sound_effects_volume - 0.55).abs() < 1e-5);
        assert!(save.effective_sfx_volume().abs() < 1e-6);
    }
    assert_stepper_disabled(&mut app, sfx_down, true);
    assert_stepper_disabled(&mut app, sfx_up, true);
    assert_eq!(
        app.world_mut()
            .query::<&SfxTrack>()
            .iter(app.world())
            .count(),
        0,
        "Disabling SFX must not spawn a click SfxTrack"
    );

    // Sending PlaySfxEvent while disabled spawns nothing, and disabled SFX steppers are ignored.
    app.world_mut()
        .write_message(PlaySfxEvent::new(sfx_handle.clone()));
    app.world_mut().write_message(UiButtonActivated(sfx_down));
    app.world_mut().write_message(UiButtonActivated(sfx_up));
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(
        app.world_mut()
            .query::<&SfxTrack>()
            .iter(app.world())
            .count(),
        0
    );
    assert!((app.world().resource::<SaveData>().sound_effects_volume - 0.55).abs() < 1e-5);

    // Re-enable Sound Effects -> re-enables steppers and allows PlaySfxEvent to spawn again.
    app.world_mut().write_message(UiButtonActivated(toggle_sfx));
    for _ in 0..2 {
        app.update();
    }
    {
        let save = app.world().resource::<SaveData>();
        assert!(save.sound_effects_enabled);
        assert!((save.effective_sfx_volume() - 0.55).abs() < 1e-5);
    }
    assert_stepper_disabled(&mut app, sfx_down, false);
    assert_stepper_disabled(&mut app, sfx_up, false);
    {
        let mut q = app.world_mut().query::<(&SfxTrack, &PlaybackSettings)>();
        let tracks: Vec<_> = q.iter(app.world()).collect();
        assert!(
            !tracks.is_empty(),
            "Re-enabling SFX should allow PlaySfxEvent to spawn an SfxTrack"
        );
        assert!(
            tracks.iter().all(|(_, s)| s.volume == Volume::Linear(0.55)),
            "Spawned SfxTrack should use saved SFX volume"
        );
    }

    // 6. Disable Dissolve Animation -> disables Unit/Boss Dissolve steppers in Graphics tab.
    let orig_unit_dur = app.world().resource::<SaveData>().unit_dissolve_duration;
    let orig_boss_dur = app.world().resource::<SaveData>().boss_dissolve_duration;
    app.world_mut()
        .write_message(UiButtonActivated(toggle_dissolve));
    for _ in 0..2 {
        app.update();
    }
    for btn in [unit_down, unit_up, boss_down, boss_up] {
        assert_stepper_disabled(&mut app, btn, true);
    }
    app.world_mut().write_message(UiButtonActivated(unit_up));
    app.world_mut().write_message(UiButtonActivated(boss_up));
    app.update();
    assert!(
        (app.world().resource::<SaveData>().unit_dissolve_duration - orig_unit_dur).abs() < 1e-5
    );
    assert!(
        (app.world().resource::<SaveData>().boss_dissolve_duration - orig_boss_dur).abs() < 1e-5
    );

    // 7. Reopening Settings while toggles are disabled spawns all corresponding steppers disabled.
    app.world_mut()
        .write_message(UiButtonActivated(toggle_music));
    app.world_mut().write_message(UiButtonActivated(toggle_sfx));
    for _ in 0..2 {
        app.update();
    }
    app.world_mut()
        .resource_mut::<NextState<Menu>>()
        .set(Menu::Main);
    for _ in 0..2 {
        app.update();
    }
    app.world_mut()
        .resource_mut::<NextState<Menu>>()
        .set(Menu::Settings);
    for _ in 0..3 {
        app.update();
    }
    for pred in [
        (|b: &SettingsButton| matches!(b, SettingsButton::MusicDown))
            as fn(&SettingsButton) -> bool,
        |b| matches!(b, SettingsButton::MusicUp),
        |b| matches!(b, SettingsButton::SfxDown),
        |b| matches!(b, SettingsButton::SfxUp),
        |b| matches!(b, SettingsButton::UnitDissolveDown),
        |b| matches!(b, SettingsButton::UnitDissolveUp),
        |b| matches!(b, SettingsButton::BossDissolveDown),
        |b| matches!(b, SettingsButton::BossDissolveUp),
    ] {
        let btn = find_btn(&mut app, pred);
        assert_stepper_disabled(&mut app, btn, true);
    }
}
