use bevy::prelude::*;

use crate::data::battle::{Direction, TrapDamageType};
use crate::theme::palette;

pub const GRID_WIDTH: i32 = 6;
pub const GRID_HEIGHT: i32 = 8;
pub const TILE_SIZE: f32 = 128.0;
pub const HALF_TILE: f32 = TILE_SIZE * 0.5;
pub const TILE_SCALE: f32 = TILE_SIZE / 100.0;

/// Board layout inside the `WORLD_WIDTH x WORLD_HEIGHT` (`921.6 x 1228.8`) 2D world viewport,
/// keeping the `6 x 8` (`770 x 1026`) grid centered horizontally right below the top HUD bar.
pub const GRID_PIXEL_WIDTH: f32 = GRID_WIDTH as f32 * TILE_SIZE + 2.0;
pub const GRID_PIXEL_HEIGHT: f32 = GRID_HEIGHT as f32 * TILE_SIZE + 2.0;
pub const BOARD_SCREEN_OFFSET_X: f32 = (palette::WORLD_WIDTH - GRID_PIXEL_WIDTH) * 0.5;
pub const BOARD_SCREEN_OFFSET_Y: f32 = 128.0 * TILE_SCALE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitId(pub usize);

#[derive(Debug, Clone, Copy)]
pub struct TrapData {
    pub damage_type: TrapDamageType,
    pub fixed_damage: i32,
    pub percentage_damage: f32,
}

impl TrapData {
    pub fn calculate_damage(&self, max_health: i32) -> i32 {
        match self.damage_type {
            TrapDamageType::Fixed => self.fixed_damage,
            TrapDamageType::Percentage => (max_health as f32 * self.percentage_damage) as i32,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct GridCell {
    pub coords: IVec2,
    pub unit: Option<UnitId>,
    pub trap: Option<TrapData>,
}

/// 6x8 battle grid using a bottom-left coordinate system:
/// `x in 0..6` (left -> right), `y in 0..8` (bottom -> top, `y == 0` is at the bottom).
#[derive(Debug, Clone)]
pub struct BattleGrid {
    pub cells: Vec<GridCell>, // index = y * GRID_WIDTH + x
}

impl Default for BattleGrid {
    fn default() -> Self {
        Self::new()
    }
}

impl BattleGrid {
    pub fn new() -> Self {
        let mut cells = Vec::with_capacity((GRID_WIDTH * GRID_HEIGHT) as usize);
        for y in 0..GRID_HEIGHT {
            for x in 0..GRID_WIDTH {
                cells.push(GridCell {
                    coords: IVec2::new(x, y),
                    unit: None,
                    trap: None,
                });
            }
        }
        Self { cells }
    }

    pub fn in_bounds(c: IVec2) -> bool {
        c.x >= 0 && c.x < GRID_WIDTH && c.y >= 0 && c.y < GRID_HEIGHT
    }

    fn idx(c: IVec2) -> usize {
        (c.y * GRID_WIDTH + c.x) as usize
    }

    pub fn get(&self, c: IVec2) -> Option<&GridCell> {
        Self::in_bounds(c).then(|| &self.cells[Self::idx(c)])
    }

    pub fn get_mut(&mut self, c: IVec2) -> Option<&mut GridCell> {
        Self::in_bounds(c).then(|| &mut self.cells[Self::idx(c)])
    }

    pub fn unit_at(&self, c: IVec2) -> Option<UnitId> {
        self.get(c).and_then(|cell| cell.unit)
    }

    pub fn set_unit(&mut self, c: IVec2, unit: Option<UnitId>) {
        if let Some(cell) = self.get_mut(c) {
            cell.unit = unit;
        }
    }

    pub fn clear_unit_everywhere(&mut self, unit: UnitId) {
        for cell in &mut self.cells {
            if cell.unit == Some(unit) {
                cell.unit = None;
            }
        }
    }

    pub fn find_unit_anchor(&self, unit: UnitId) -> Option<IVec2> {
        // Because cells are stored in row-major order (y ascending, x ascending),
        // the first cell matching a 2x2 unit is always its bottom-left anchor cell!
        self.cells
            .iter()
            .find(|cell| cell.unit == Some(unit))
            .map(|cell| cell.coords)
    }

    pub fn neighbor(c: IVec2, dir: Direction) -> Option<IVec2> {
        let (dx, dy) = dir.grid_delta();
        let next = IVec2::new(c.x + dx, c.y + dy);
        Self::in_bounds(next).then_some(next)
    }

    pub fn neighbors(c: IVec2) -> Vec<IVec2> {
        Direction::ALL
            .into_iter()
            .filter_map(|d| Self::neighbor(c, d))
            .collect()
    }

    pub fn diagonal_neighbors(c: IVec2) -> Vec<IVec2> {
        let mut out = Vec::with_capacity(4);
        for dy in [-1, 1] {
            for dx in [-1, 1] {
                let n = IVec2::new(c.x + dx, c.y + dy);
                if Self::in_bounds(n) {
                    out.push(n);
                }
            }
        }
        out
    }

    /// Returns the 4 cells of a 2x2 unit whose bottom-left cell is `c`, or empty if out of bounds.
    pub fn cells_in_2x2_area(c: IVec2) -> Vec<IVec2> {
        let candidates = [
            c,
            IVec2::new(c.x + 1, c.y),
            IVec2::new(c.x, c.y + 1),
            IVec2::new(c.x + 1, c.y + 1),
        ];
        if candidates.iter().all(|&p| Self::in_bounds(p)) {
            candidates.to_vec()
        } else {
            Vec::new()
        }
    }

    pub fn all_coords() -> Vec<IVec2> {
        let mut out = Vec::with_capacity((GRID_WIDTH * GRID_HEIGHT) as usize);
        for x in 0..GRID_WIDTH {
            for y in 0..GRID_HEIGHT {
                out.push(IVec2::new(x, y));
            }
        }
        out
    }

    pub fn corners() -> [IVec2; 4] {
        [
            IVec2::new(0, 0),                            // BottomLeft
            IVec2::new(GRID_WIDTH - 1, 0),               // BottomRight
            IVec2::new(0, GRID_HEIGHT - 1),              // TopLeft
            IVec2::new(GRID_WIDTH - 1, GRID_HEIGHT - 1), // TopRight
        ]
    }

    pub fn is_border(c: IVec2) -> bool {
        c.x == 0 || c.x == GRID_WIDTH - 1 || c.y == 0 || c.y == GRID_HEIGHT - 1
    }

    pub fn distance_to_border(c: IVec2) -> i32 {
        let dx = c.x.min(GRID_WIDTH - 1 - c.x);
        let dy = c.y.min(GRID_HEIGHT - 1 - c.y);
        dx.min(dy)
    }

    pub fn manhattan(a: IVec2, b: IVec2) -> i32 {
        (a.x - b.x).abs() + (a.y - b.y).abs()
    }
}

/// Convert board-local coordinates (origin at bottom-left of board, x right, y up, 0..770 x 0..1026)
/// to Bevy 2D world coordinates (origin at center of `WORLD_WIDTH x WORLD_HEIGHT` camera, x right, y up).
pub fn board_local_to_world(pos: Vec2) -> Vec2 {
    let board_left = BOARD_SCREEN_OFFSET_X - palette::WORLD_WIDTH * 0.5;
    let board_bottom = palette::WORLD_HEIGHT * 0.5 - (BOARD_SCREEN_OFFSET_Y + GRID_PIXEL_HEIGHT);
    Vec2::new(board_left + pos.x, board_bottom + pos.y)
}

/// Convert Bevy 2D world coordinates back to board-local coordinates (origin at bottom-left, x right, y up).
pub fn world_to_board_local(world: Vec2) -> Vec2 {
    let board_left = BOARD_SCREEN_OFFSET_X - palette::WORLD_WIDTH * 0.5;
    let board_bottom = palette::WORLD_HEIGHT * 0.5 - (BOARD_SCREEN_OFFSET_Y + GRID_PIXEL_HEIGHT);
    Vec2::new(world.x - board_left, world.y - board_bottom)
}

/// Cell center in board-local coordinates (x right, y up).
pub fn cell_to_board_local(c: IVec2) -> Vec2 {
    Vec2::new(
        c.x as f32 * TILE_SIZE + HALF_TILE,
        c.y as f32 * TILE_SIZE + HALF_TILE,
    )
}

/// Cell center in Bevy 2D world coordinates.
pub fn cell_to_world(c: IVec2) -> Vec2 {
    board_local_to_world(cell_to_board_local(c))
}

/// Convert board-local position (x right, y up) to clamped grid cell coordinates.
pub fn board_local_to_cell(pos: Vec2) -> IVec2 {
    IVec2::new(
        (pos.x / TILE_SIZE).floor() as i32,
        (pos.y / TILE_SIZE).floor() as i32,
    )
    .clamp(IVec2::ZERO, IVec2::new(GRID_WIDTH - 1, GRID_HEIGHT - 1))
}

/// Convert Bevy world position to grid cell coordinates if inside board bounds.
pub fn world_to_cell_checked(world: Vec2) -> Option<IVec2> {
    let local = world_to_board_local(world);
    if local.x < 0.0
        || local.x >= GRID_WIDTH as f32 * TILE_SIZE
        || local.y < 0.0
        || local.y >= GRID_HEIGHT as f32 * TILE_SIZE
    {
        return None;
    }
    let c = IVec2::new(
        (local.x / TILE_SIZE).floor() as i32,
        (local.y / TILE_SIZE).floor() as i32,
    );
    BattleGrid::in_bounds(c).then_some(c)
}

/// Visual center offset for a unit (0 for 1x1, (+50, +50) in Bevy world for 2x2 anchored at bottom-left).
pub fn unit_visual_offset_world(is_2x2: bool) -> Vec2 {
    if is_2x2 {
        Vec2::new(HALF_TILE, HALF_TILE)
    } else {
        Vec2::ZERO
    }
}
