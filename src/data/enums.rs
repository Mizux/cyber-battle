use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Attribute {
    #[default]
    None,
    Attribute1,
    Attribute2,
}

impl Attribute {
    pub fn beats(self) -> Option<Attribute> {
        match self {
            Attribute::Attribute1 => Some(Attribute::Attribute2),
            Attribute::Attribute2 => Some(Attribute::Attribute1),
            Attribute::None => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum WeaponType {
    #[default]
    Sword,
    Gun,
    Spear,
    Staff,
}

impl WeaponType {
    pub fn beats(self) -> Option<WeaponType> {
        match self {
            WeaponType::Sword => Some(WeaponType::Gun),
            WeaponType::Gun => Some(WeaponType::Spear),
            WeaponType::Spear => Some(WeaponType::Sword),
            WeaponType::Staff => None,
        }
    }

    pub fn texture_path(self) -> &'static str {
        match self {
            WeaponType::Sword => "ui/sword.png",
            WeaponType::Gun => "ui/gun.png",
            WeaponType::Spear => "ui/spear.png",
            WeaponType::Staff => "ui/staff.png",
        }
    }

    pub fn localization_key(self) -> &'static str {
        match self {
            WeaponType::Sword => "SWORD",
            WeaponType::Gun => "GUN",
            WeaponType::Spear => "SPEAR",
            WeaponType::Staff => "STAFF",
        }
    }
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AreaOfEffect {
    #[default]
    None,
    Equip,
    Pincer,
    AreaX,
    CrossX,
    SelfOnly,
    HorizontalX,
    VerticalX,
    RowsX,
    ColumnsX,
    Chain,
    All,
    Remote,
    Random,
}

impl AreaOfEffect {
    pub fn is_targeted_individually(self) -> bool {
        matches!(
            self,
            AreaOfEffect::None
                | AreaOfEffect::Equip
                | AreaOfEffect::Pincer
                | AreaOfEffect::SelfOnly
                | AreaOfEffect::Chain
                | AreaOfEffect::All
        )
    }

    pub fn localization_key(self) -> &'static str {
        match self {
            AreaOfEffect::None => "NONE",
            AreaOfEffect::Equip => "EQUIP",
            AreaOfEffect::Pincer => "PINCER",
            AreaOfEffect::AreaX => "AREA_X",
            AreaOfEffect::CrossX => "CROSS_X",
            AreaOfEffect::SelfOnly => "SELF",
            AreaOfEffect::HorizontalX => "HORIZONTAL_X",
            AreaOfEffect::VerticalX => "VERTICAL_X",
            AreaOfEffect::RowsX => "ROWS_X",
            AreaOfEffect::ColumnsX => "COLUMNS_X",
            AreaOfEffect::Chain => "CHAIN",
            AreaOfEffect::All => "ALL",
            AreaOfEffect::Remote => "REMOTE",
            AreaOfEffect::Random => "RANDOM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SkillType {
    #[default]
    Attack,
    Heal,
    CureAilment,
    Buff,
    Debuff,
    Counter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum DragMode {
    #[default]
    Click,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PincerOrientation {
    #[default]
    Horizontal,
    Vertical,
    BottomLeftCorner,
    BottomRightCorner,
    TopLeftCorner,
    TopRightCorner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum StatsType {
    #[default]
    None,
    Attack,
    Defense,
    SpiritualAttack,
    SpiritualDefense,
    SkillActivationRateModifier,
    StatusEffectVulnerability,
}

impl StatsType {
    pub fn localization_key(self) -> &'static str {
        match self {
            StatsType::None => "NONE",
            StatsType::Attack => "ATTACK",
            StatsType::Defense => "DEFENSE",
            StatsType::SpiritualAttack => "SPIRITUAL_ATTACK",
            StatsType::SpiritualDefense => "SPIRITUAL_DEFENSE",
            StatsType::SkillActivationRateModifier => "SKILL_ACTIVATION_RATE_MODIFIER",
            StatsType::StatusEffectVulnerability => "STATUS_EFFECT_VULNERABILITY",
        }
    }
}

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
pub enum Direction {
    #[default]
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub const ALL: [Direction; 4] = [
        Direction::Up,
        Direction::Down,
        Direction::Right,
        Direction::Left,
    ];

    /// Grid delta in bottom-left coordinates (x right, y up, y == 0 at bottom).
    pub fn grid_delta(self) -> (i32, i32) {
        match self {
            Direction::Up => (0, 1),
            Direction::Down => (0, -1),
            Direction::Left => (-1, 0),
            Direction::Right => (1, 0),
        }
    }

    /// Computes primary cardinal direction from a grid/board-local delta (x right, y up).
    pub fn from_grid_delta(dx: f32, dy: f32) -> Direction {
        if dx.abs() > dy.abs() {
            if dx < 0.0 {
                Direction::Left
            } else {
                Direction::Right
            }
        } else if dy > 0.0 {
            Direction::Up
        } else {
            Direction::Down
        }
    }

    /// Exact clockwise order from `Enums.get_next_direction`.
    pub fn next_clockwise(self) -> Direction {
        match self {
            Direction::Up => Direction::Right,
            Direction::Right => Direction::Down,
            Direction::Down => Direction::Left,
            Direction::Left => Direction::Up,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum UnitSize {
    #[default]
    Single1x1,
    Double2x2,
}

impl UnitSize {
    pub fn is_2x2(self) -> bool {
        matches!(self, UnitSize::Double2x2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Faction {
    #[default]
    Player,
    Enemy,
}

impl Faction {
    pub fn is_ally(self, other: Faction) -> bool {
        self == other
    }

    pub fn is_enemy(self, other: Faction) -> bool {
        self != other
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrapDamageType {
    Fixed,
    Percentage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SupportPair {
    YachieAndSaki,
    SakiAndYuuma,
    YuumaAndYachie,
}

impl SupportPair {
    pub const ALL: [SupportPair; 3] = [
        SupportPair::YachieAndSaki,
        SupportPair::SakiAndYuuma,
        SupportPair::YuumaAndYachie,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SupportPair::YachieAndSaki => "YACHIE_AND_SAKI",
            SupportPair::SakiAndYuuma => "SAKI_AND_YUUMA",
            SupportPair::YuumaAndYachie => "YUUMA_AND_YACHIE",
        }
    }
}
