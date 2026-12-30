# Adding a New Unit

This guide covers every asset, data entry, and code hook required to add a new playable character, standard enemy (`1×1`), or boss (`2×2`) to **Cyber Battle**.

---

## 1. Required Art Assets & Sizes

Every unit requires two PNG images referenced from [`assets/data/characters.toml`](../assets/data/characters.toml). Both paths are relative to `assets/` and are automatically preloaded by [`GameAssets`](../src/assets.rs) for every variant in `CharacterId::ALL`.

| Asset | TOML Field | Path Convention | Required / Recommended Size | Format | Enforced by `cargo test`? |
| --- | --- | --- | --- | --- | --- |
| **1×1 Tile Portrait** (player or standard enemy) | `portrait` | `assets/players/<id>.png` or `assets/enemies/<id>.png` | **Exact `128×128 px`** | PNG (RGBA) | Yes |
| **2×2 Boss Tile Portrait** | `portrait` | `assets/enemies/<id>.png` | **Exact `256×256 px`** | PNG (RGBA) | Yes |
| **Full Portrait** (details panel & death dissolve) | `full_portrait` | `assets/players/<id>_full.png` or `assets/enemies/<id>_full.png` | **~`600–750 px` wide × `550–970 px` tall** (existing range: `625×966` to `706×822`; ~`660×660` square also works well) | PNG (RGBA, transparent background) | Existence only |

### Framing & Transparency Guidelines

- **Tile portrait (`portrait`)**:
  - Rendered on the `128×128` battle tile at `126×126` (`252×252` for `2×2` bosses) layered between the shared faction background and border frame in [`src/battle/render.rs`](../src/battle/render.rs).
  - Keep the subject centered and avoid placing important details in the outer rim or HUD overlay zones:
    - **Bottom**: HP bar
    - **Top-right**: Weapon triangle icon
    - **Top-left** *(enemies only)*: Turn counter
- **Full portrait (`full_portrait`)**:
  - Use a **transparent background** — the death dissolve shader ([`assets/shaders/portrait_dissolve.wesl`](../assets/shaders/portrait_dissolve.wesl)) burns away opaque pixels along the image's alpha silhouette.
  - During death dissolves ([`src/battle/dissolve.rs`](../src/battle/dissolve.rs)), the image is scaled with aspect ratio preserved to fit within `550×602` world units (`1×1`) or `614×666` (`2×2`).
  - In the Squad View Unit screen ([`src/screens/squad.rs`](../src/screens/squad.rs)) and in-battle inspect popup ([`src/battle/hud.rs`](../src/battle/hud.rs)), `full_portrait` is rendered in a square box (`270×270` / `260×260`), so centered, near-square framing avoids stretching.
  - For quick prototypes or bosses without dedicated full art, `full_portrait` may temporarily point to the same file as `portrait` (as `training_boss` currently does).

### Shared Assets You Do *Not* Need to Create

The following are automatically selected from faction, unit size, and `weapon_type`:

- Unit tile backgrounds & borders (`assets/ui/unit_bg_*.png`, `assets/ui/unit_border_*.png`, `assets/enemies/unit_square_bg.png`)
- Selection/pincer glow halo (`assets/ui/unit_glow.png`)
- HP bars (`assets/ui/bar_hp_bg.png`, `bar_hp_player.png`, `bar_hp_enemy.png`)
- Weapon icons (`assets/ui/icon_weapon_{sword,gun,spear,staff}.png`) and weapon hit SFX (`assets/data/weapons.toml`)

> [!NOTE]
> Remember to record author and license attribution for new art in [`assets/players/credits.md`](../assets/players/credits.md) or [`assets/enemies/credits.md`](../assets/enemies/credits.md) (and [`assets/credits.md`](../assets/credits.md) / [`src/menus/credits.rs`](../src/menus/credits.rs) if adding a new contributor).

---

## 2. Core Steps (Required for All Units)

### Step 1 — Register `CharacterId`

Edit [`src/data/characters.rs`](../src/data/characters.rs):

1. Add a PascalCase variant to `enum CharacterId`.
2. Add it to `CharacterId::ALL` and increment the array length `[CharacterId; N]`.
3. Map its `snake_case` TOML table name in `CharacterId::from_key`.

```rust
pub enum CharacterId {
    // ...
    CyberFox,
}

impl CharacterId {
    pub const ALL: [CharacterId; 11] = [
        // ...
        CharacterId::CyberFox,
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            // ...
            "cyber_fox" => Some(CharacterId::CyberFox),
            _ => None,
        }
    }
}
```

> You do **not** need to edit [`src/assets.rs`](../src/assets.rs) — `build_game_assets` loops over `CharacterId::ALL` and preloads both `portrait` and `full_portrait` automatically.

### Step 2 — Add the Character Entry in `assets/data/characters.toml`

Add a `[<snake_case_key>]` table in [`assets/data/characters.toml`](../assets/data/characters.toml) matching `CharacterId::from_key`:

```toml
[cyber_fox]
name = "CYBER_FOX"
unit_type = "ANIMAL_SPIRIT"
portrait = "players/cyber_fox.png"
full_portrait = "players/cyber_fox_full.png"
skills = ["QuickShot"]
weapon_type = "Gun"
health_percentage = 0.95
attack_percentage = 1.2
defense_percentage = 0.9
spiritual_attack_percentage = 0.85
spiritual_defense_percentage = 0.9
```

#### Field Reference

| Field | Required | Default | Description & Valid Values |
| --- | --- | --- | --- |
| `name` | Yes | — | Localization key (e.g. `"CYBER_FOX"`), looked up in `assets/locale/{en,es}/assets.toml`. |
| `unit_type` | Yes | — | Unit category tag (e.g. `"ANIMAL_SPIRIT"`, `"HANIWA"`). |
| `portrait` | Yes | — | Relative path under `assets/` to the `128×128` (`256×256` for `2×2` boss) PNG. |
| `full_portrait` | Yes | — | Relative path under `assets/` to the full-size PNG. |
| `weapon_type` | Yes | — | `"Sword"`, `"Gun"`, `"Spear"`, or `"Staff"` ([`src/data/weapons.rs`](../src/data/weapons.rs)). |
| `health_percentage` | Yes | — | Multiplier on base HP (`DEFAULT_HP = 1500`). |
| `attack_percentage` | Yes | — | Multiplier on base ATK (`DEFAULT_STAT = 50`). |
| `defense_percentage` | Yes | — | Multiplier on base DEF (`DEFAULT_STAT = 50`). |
| `spiritual_attack_percentage` | Yes | — | Multiplier on base MATK (`DEFAULT_STAT = 50`). |
| `spiritual_defense_percentage` | Yes | — | Multiplier on base MDEF (`DEFAULT_STAT = 50`). |
| `skills` | No | `[]` | Ordered list of `SkillId` variant names from [`src/data/skills.rs`](../src/data/skills.rs) / [`assets/data/skills.toml`](../assets/data/skills.toml). |
| `attribute` | No | `"None"` | `"None"`, `"Attribute1"`, or `"Attribute2"` ([`src/data/stats.rs`](../src/data/stats.rs)). |
| `status_ailment_vulnerability` | No | `1.0` | Base multiplier for status effect infliction chance. |
| `same_attribute_resistance` | No | `0.0` | Damage reduction against matching spiritual `attribute`. |
| `max_turn_counter` | No | `1` | Enemy turn countdown reset value after acting. |
| `can_randomize_turn_counter` | No | `false` | Whether enemy turn counter can randomize on spawn/reset. |
| `movement_range` | No | `5` | Enemy BFS movement range in grid cells per turn. |
| `skill_activation_rate_modifier` | No | `0.0` | Flat modifier added to skill activation rate. |

#### Stat & Skill Unlock Formulas

- **Stats** ([`src/data/stats.rs`](../src/data/stats.rs)):
  `stat = round(level × base × 0.1 × percentage)`
  At level `10`, `level × 0.1 = 1.0`, so `1.0` equals `1500 HP` and `50` for ATK/DEF/MATK/MDEF.
- **Skills** ([`src/data/characters.rs`](../src/data/characters.rs)):
  Players unlock `floor(level / 10)` skills in the order listed in `skills` (`UNLOCK_SKILL_LEVEL_MULTIPLE = 10` — e.g. 1st skill at level 10, 2nd at level 20).

### Step 3 — Add Localization Keys (EN & ES)

Add the `name` key to **both** locale files under `[characters]` (playable units) or `[enemies]` (enemies):

- [`assets/locale/en/assets.toml`](../assets/locale/en/assets.toml)
- [`assets/locale/es/assets.toml`](../assets/locale/es/assets.toml)

```toml
# assets/locale/en/assets.toml
[characters]
CYBER_FOX = "Cyber Fox"

# assets/locale/es/assets.toml
[characters]
CYBER_FOX = "Zorro Ciber"
```

Both files must contain the exact same set of keys (`cargo test` enforces EN/ES parity and checks that every `CharacterDef.name` resolves).

---

## 3. Extra Steps for Playable (Player) Units

1. **Add to the default roster/squad** in [`src/save_data.rs`](../src/save_data.rs) (`SaveData::default()`):
   - Append `OwnedCharacter::new(CharacterId::CyberFox, 10)` to `characters`.
   - To include the unit in the starting active squad (max `6` units, `MAX_SQUAD_SIZE = 6`), include its index in `active_units`.
   - If you already have a local `save-data.json` (or `localStorage` entry on web), reset it via **Settings → Reset Data** or delete `save-data.json` to load the updated defaults.
2. *(Optional)* **Cutscene dialogue portrait**: If the character speaks in [`assets/data/cutscenes.toml`](../assets/data/cutscenes.toml), map its speaker key to `assets.portrait(CharacterId::...)` in [`src/screens/cutscenes.rs`](../src/screens/cutscenes.rs).
3. *(Optional)* **Support pairs**: If the unit participates in post-chapter support choices, see [`src/data/support.rs`](../src/data/support.rs) and [`assets/data/supports.toml`](../assets/data/supports.toml).

---

## 4. Extra Steps for Enemy & Boss Units

1. **Register an `EnemyArchetype`** in [`src/data/chapters.rs`](../src/data/chapters.rs):
   - Add a variant to `enum EnemyArchetype`.
   - Update:
     - `character_id()` → return your new `CharacterId`
     - `size()` → `UnitSize::Single1x1` or `UnitSize::Double2x2` (for `2×2` bosses)
     - `default_level()` → default spawn level when `level` is omitted in `chapters.toml`
     - `can_flee_when_nearby()` → `true` only for fleer-type enemies
     - `ai_spec()` → `AiControllerSpec` defining AI behaviors (`Pincer`, `UseSkill`, `Move`, `Wait`, `Escape`), weights, and turn/HP conditions
2. **Spawn the enemy in a chapter** in [`assets/data/chapters.toml`](../assets/data/chapters.toml):
   ```toml
   [[greaves_of_clay.phases]]
   enemies = [
       { archetype = "CyberDrone", x = 3, y = 5, turn_counter = 2 }
   ]
   ```
   - Optional `level = 12` overrides `archetype.default_level()`.
   - The battle board is `6×8` with a **bottom-left origin** (`x: 0..=5`, `y: 0..=7`).
   - For **`2×2` bosses**, `(x, y)` is the **bottom-left anchor cell** of the `2×2` footprint (`(x, y)`, `(x+1, y)`, `(x, y+1)`, `(x+1, y+1)`), so valid anchors are `x: 0..=4`, `y: 0..=6`.
3. **For `2×2` bosses only — update the dimension test** in [`src/tests.rs`](../src/tests.rs):
   - In `characters_toml_loads_all_characters_and_handles_errors`, add your boss `CharacterId` to the `(256, 256)` branch (all other characters are asserted to be `(128, 128)`).

---

## 5. Verification

Run the full test suite after adding your unit:

```bash
cargo test
```

`cargo test` automatically verifies:

- `assets/data/characters.toml` parses cleanly and covers every variant in `CharacterId::ALL`.
- Both `portrait` and `full_portrait` files exist on disk.
- `portrait` dimensions are exact (`128×128` for `1×1` units, `256×256` for `2×2` bosses).
- `name` exists in both `assets/locale/en/assets.toml` and `assets/locale/es/assets.toml` with full key parity.
- Every enemy spawn in `assets/data/chapters.toml` fits inside the `6×8` grid (including `2×2` footprints).
- The headless Bevy app boots and preloads all `GameAssets` without panicking.
