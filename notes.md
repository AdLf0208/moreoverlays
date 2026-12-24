# More Overlays Updated — port notes

**Class:** client-ui · **Tier:** client · **Approach:** native client mod (the jar has no blocks,
items, recipes or loot; every family is a renderer or a GUI). The class/tier come from
`ports/ledger.csv` and `ports/_shared/source-map/atm10-sources.csv` (row: `moreoverlays,More Overlays
Updated,client-ui,client,MIT,...`).

**Licence:** MIT, rank 0, read from the artefact's own `META-INF/neoforge.mods.toml`
(`license="The MIT License (MIT)"`; authors `feldim2425, RiDGo8`). The package is
**0.1.4** and **held, not published**: GitLab `horizon-rust/horizon-mods` `main` has no
`mods/moreoverlays.toml` and the one open MR (!1953, "Add moreoverlays 0.1.1") is
maintainer-owned. This agent makes no registry or PR call.

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Artefact inventory (evidence, not the mod's name)

Cached jar: `ports/_shared/licence-cache/moreoverlays-1.24.2-mc1.21.1-neoforge.jar`
(225,681 B, 75 entries). `unzip -l` + `javap -p/-c` (class constant pools and the config push
values) found these families:

| Jar family | Classes / data | Shape in the port |
|---|---|---|
| Chunk boundaries | `at.ridgo8.moreoverlays.chunkbounds.{ChunkBoundsHandler,ChunkBoundsRenderer}`, `ChunkBoundsHandler$RenderMode{NONE,CORNERS,GRID,REGIONS}` | **this slice** — 4 modes, F9 toggle, world lines |
| Light / mob-spawn overlay | `lightoverlay.{LightOverlayHandler,LightScannerVanilla,CrossOverlayRenderer,NumberOverlayRenderer}`, `api/lightoverlay/*` | **slice 2** — cross + number renderers, F7 cycle |
| JEI item search | `itemsearch.{GuiHandler,GuiRenderer,SlotHandler}`, `api/itemsearch/*` | not ported (no JEI in Horizon) |
| Config screen | `gui/config/*`, `ConfigScreen`, `config/Config` | not ported (defaults only) |
| Key bindings | `KeyBindings` (chunk bounds = GLFW 298 / F9, light overlay = 296 / F7) | the F9 half is ported |

Config defaults measured from `Config.class` (not guessed): `chunkbounds.radius=1`,
`chunkbounds.middle=true`, `rendersettings.chunk_line_thick=false`, `chunk_edge_color=0xFF0000`,
`chunk_grid_color=0x00FF00`, `chunk_mid_color=0xFFFF00`. The jar's initial mode is `NONE`
(`ChunkBoundsHandler.<clinit>` stores `NONE`) and `toggleMode()` advances the ordinal modulo 4,
announcing `Chunk Border Overlay: <MODE>` on the action bar.

## Client oracle gate (tier `client`, required before any code)

**Result: PASS — a fail-capable client readback is callable at this pin.** Evidence:

- SDK surface `ports/_shared/sdk/0a875da/surface.json` stamps `render_level_stage`,
  `gui_layer_draw`, `gui_layer_post`, `screen_draw`, `health_hud`, `client_tick_post` and
  `screenshot`; `mod_api` re-exports `WorldDrawContext::{lines,quads}`.
- `ctl screenshot PATH` writes the next frame as a PNG; it works with `--offscreen` (no window)
  and `HORIZON_STILL=1` makes frames pixel-diffable (`docs/agent-control.md:367-372`,
  `docs/horizon-ctl-commands.md:24`).
- The campaign already drew a tinted model from `render_level_stage` and captured PNG frames on
  this box (`ports/_shared/evidence/buildinggadgets2-preview-parked/`).
- The oracle can invert: the same scene with the overlay in `NONE` (or on the unmodded control
  game) has zero overlay-coloured pixels; `GRID`/`CORNERS`/`REGIONS` have them. The e2e parses the
  PNG in Python and asserts per-colour pixel counts, never a Java reading.

## Slice 1 — chunk boundaries (version 0.1.0)

The pure rule is in `src/runtime.rs` (`plan_lines`, `RenderMode`, `ChunkConfig`); `src/support.rs` is the
thin glue (F9 press → mode, `AfterTranslucentBlocks` → `WorldLine`s with `ThroughWalls` depth). The
overlay is drawn at a plane just below the player's eyes; its exact height is a rendering detail,
not gameplay. All nine unit tests were red first (stub returned nothing): 2 passed / 7 failed,
verbatim in `ports/_shared/evidence/moreoverlays/sdk-test-red.log`. Green: 9 passed / 0 failed.

### Coverage table (every family in the jar)

| Family | Status | Proof |
|---|---|---|
| chunk bounds · NONE | tested | e2e phase `none`: 0 overlay-coloured pixels; control game the same |
| chunk bounds · CORNERS | tested | e2e phase `corners`: red corner legs present, green/yellow absent |
| chunk bounds · GRID | tested | e2e phase `grid`: red edge + green grid + yellow middle counts |
| chunk bounds · REGIONS | tested | e2e phase `regions`: red 512-block border, no green/yellow |
| F9 toggle / mode order | tested | `ctl key f9 tap` ×1/×3 and the parsed `Chunk Border Overlay: <MODE>` game-log line |
| light overlay / spawn numbers | not ported | separate family; needs client light reads and number rendering |
| JEI item search / slot highlight | not ported | Horizon has no JEI; no oracle surface for a foreign GUI |
| config screen (options/save/undo) | not ported | first slice uses the jar's defaults only |
| light-overlay F7 key / cross renderer | tested | e2e `light-cross-dark` 2137 red px → `light-cross-lit` 0 red px; F7 toggle in game log |
| light-overlay number renderer | tested | e2e `light-number-lit` 1699 green px (`spawn_safe_color`); parsed `Light Overlay: NUMBER` |
| light-overlay unmodded control | tested | `control-light-*` 0/0/0 and no `moreoverlays:` line |
| light-overlay scan volume (`light.*range` + behind clamp + ground/ceiling) | tested | unit `scan_volume`/`offsets`/`next_batch`/`spawn_candidate`; hosted e2e `scan-hrange4` red 0 (`cells=81`) → `scan-hrange6` red 274 (`cells=156`, the north side clamped to 5); `SELFTEST` rejects both |
| config file · render_spawnSafeColor | blocked(in-game-green: launcher-sdk-assets) | unit rule + fail-capable harness written; the harness against the previous 0.1.1 game fails at `config-cfg blue: expected at least 25 overlay pixels, got 0` (`EXIT:1`) because 0.1.1 ignores the file — the new game cannot be built (verbatim launcher error below) |
| config file · unmodded control | blocked(in-game-green: launcher-sdk-assets) | harness leg written; no green game from this slice |
| config file · ranges/colours/chunkbounds | tested | unit tests clamp `saveLevel`, read `light.*range`, `spawn_numbers`, `render_*Color`, `chunkbounds.*` |
| config screen (options/save/undo GUI) | not ported | only the file-backed settings are read; no in-game GUI |

### Gaps

- The config is read **once** per process (a `OnceLock`). Editing the file while the game runs does
  not take effect until relaunch; the jar's config reload poll is not ported.
- The config file is a simple `key=value` stream under `config/moreoverlays/config.cfg`, not the
  jar's TOML layout. The jar's own key names and numeric values are accepted, so a pack can carry
  them across.
- The mode is process memory (one client), so it resets on relaunch; the jar also keeps it in a
  static for this version.
- Rendering uses `WorldLine` width 2 px (thick 4 px) rather than the jar's projected pixel width;
  the semantics (which lines, which colour) are what is ported.
- No action bar on a client hook: the parsed readout is a `moreoverlays: Chunk Border Overlay: …`
  line in the game log, read with `ctl logs`.

## Slice 2 — light / mob-spawn overlay (version 0.1.1)

### Client light-read gate — PASS

The brief's two named files hold no per-cell light read
(`host/block_states.rs` only has `block_state_light_emission(state)` — the
state's own emission; `client/world_draw.rs` has no light method at all). The
SDK does stamp a callable read one file over, so the gate's intent is met:

- `ports/_shared/sdk/0a875da/crates/horizon-mod-vocab/src/host/levels.rs:364`
  `fn level_brightness(&self, level, LightLayer, pos) -> Option<i32>` — `Side: both`,
  `#[access(WorldOnly)]`, "the stored light of one layer at `pos`, 0 to 15 …
  On a client, the level it shows … the light the server sent".
- `src/host/entities.rs:39` `fn level(&self, dimension: &str) -> Option<LevelRef>`
  — `#[access(WorldOnly)]`; `src/host/config.rs:62` `fn dimension(&self) -> &'static str`.
- `src/hooks/notes.rs:672-678`: "`level.brightness(host, LightLayer::Block | Sky,
  pos)` reads the stored light … Obtain the handle with `host.level(dimension)`;
  on a client only its current dimension is available, after login." `height`
  is documented to work "with `&dyn Host` in client hooks, including render".
- `src/world/types.rs:507` `enum LightLayer { Block, Sky }`;
  `src/host/phase.rs:267` `access_allowed` returns true for every `WorldOnly`
  operation in `ModPhase::World` (a render hook is in that phase).
- Game proof: the render hook's `host.level(host.dimension())` + two
  `level.brightness(...)` calls per cell produced 2137 red cross pixels in the
  sealed dark room — so the read is reachable and non-vacuous at this pin.

### Artefact rule (bytecode, not marketing)

`javap -p -c` of the cached jar (112,984 B compressed / 225,681 B uncompressed,
75 entries) gives the complete rule:

- `LightScannerVanilla.getSpawnModeAt`: mode 0 when
  `getBrightness(BLOCK,pos) >= Config.light_SaveLevel`; else mode 1 when
  `getBrightness(SKY,pos) >= saveLevel`; else mode 2. `saveLevel = 1`.
- `LightScannerBase`: mode 0 is **not** added to the overlay cache, so a safe
  cell gets no cross; only modes 1/2 are drawn.
- `Config.class` defaults: `spawn_always_color = 16711680` (0xFF0000),
  `spawn_night_color = 16776960` (0xFFFF00), `spawn_safe_color = 65280`
  (0x00FF00), `spawn_line_width = 2.0`, `spawn_numbers = false`,
  `uprange = 4`, `downrange/hrange = 16`.
- `NumberOverlayRenderer`: skips a cell whose block light is 0, draws the
  block-light value in the mode colour (green for safe, yellow for night,
  red for always).

**Brief/artefact conflict, resolved in the artefact's favour (AGENTS.md):**
the brief and the previous `## Slice 7 / 0.1.5 at pin `7ec3f5b` (2026-12-18, hosted runs 50296937897 red, 50303458566 green)

### Gate first (quoted)

- Licence: **MIT, rank 0** (`licence-gate.py moreoverlays` -> exit 0).
  `dispatch-gate.py moreoverlays` exits **6** ("OURS on main: publish an Update, never an Add"), which
  the live registry confirms. The registry is **GitHub `horizon-rust/horizon-mods`**, not GitLab
  (the earlier slices' GitLab lines are stale): `main` carries `mods/moreoverlays.toml`, the open PR is
  **#2905 "Update moreoverlays 0.1.4"** (`submit/moreoverlays-0.1.4`), and #2811 (0.1.3) and #1915
  (0.1.2) are merged. 0.1.4 is carried by that open PR, so the next version is **0.1.5**.
  This agent made no registry or PR call.
- Delivered package at gate: `moreoverlays.hmod`, 29,527 B, sha256
  `bc7ef639896a65f3f156a7a4e91e607bd8b5a591e4241ff6dbae0b637b65b925`, manifest 0.1.4.
- Jar inventory: unchanged (75 entries; the same renderer/GUI/config families as the table above).
- Pin surface, grepped at `ports/_shared/sdk/7ec3f5b/crates/horizon-mod-vocab/src/`:
  `LevelRef::has_collisions` and `collision_boxes` (Side: both, `#[access(WorldOnly)]`,
  `host/levels.rs:793-798` and `:752-756`), `Host::block_collision` (Side: both, WorldOnly,
  `host/client_view.rs:7-10`) and the fluid reads. **Liquid gate: `LevelRef::fluid_state`
  (`host/levels.rs:741-745`) is Side: server**, so it is not callable from a client render hook;
  `LevelRef::fluid_shape` (`host/levels.rs:800-805`) is **Side: both**, is `FluidState.getShape`
  of the same fluid state, and is empty exactly when there is no fluid. Gate **PASS** with
  `fluid_shape`; nothing is `blocked`.

### Upstream rule (the jar's bytecode, read with javap)

`LightScannerVanilla.checkCollision(pos, level)`:
`isCollisionShapeFullBlock(pos)` -> false; `!ignoreLayer && isCollisionShapeFullBlock(above)` ->
false; `isEmptyBlock(pos) && (ignoreLayer || isEmptyBlock(above))` -> true; then
`TEST_BB.move(pos)` must be collision-free (`getBlockCollisions(null, box)`) and liquid-free
(`containsAnyLiquid(box)`); `ignoreLayer` -> true; else the box moved one block up must be
collision- and liquid-free too. The static initializer builds
**`TEST_BB = AABB(0.3, 0, 0.3, 0.7, 1.0, 0.7)`** (constants `0.3d`/`0.7d` in the constant pool).
`LevelReader.containsAnyLiquid` floors both endpoints **inclusively** (the pin's own
`horizon-world/src/fluid_occupancy.rs` and `horizon-client/src/mobs/living.rs` do), so a box
`y .. y+1` reads the cells at `y` and `y+1`.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `test_box`/`headroom_box` (the exact `TEST_BB`), `is_full_block` (the union
bounds are the whole cube, as `Block.isShapeFullBlock` reads them), `is_air_name`
(`Level.isEmptyBlock` over `air`/`cave_air`/`void_air`), `liquid_in_box` (the inclusive
endpoints), `CollisionFacts` + `CollisionVerdict` and `check_collision`, the jar's branches in
order. `support.rs` supplies each fact from the pin (`block_collision`, `has_collisions`,
`fluid_shape`, `block_state_string`) and counts the two veto reasons into one parsed line.

- **Red first** (run 50296937897, `unit.log`): fmt EXIT:0, **47 passed; 10 failed**, `EXIT:101` -
  exactly the new tests: `test_box_is_the_jars_inset_column`,
  `headroom_box_is_the_same_box_one_block_up`,
  `full_block_is_the_whole_cube_of_the_union_bounds`, `air_names_are_the_three_air_blocks`,
  `liquid_box_reads_both_floored_endpoints`, `check_collision_rejects_a_full_cell`,
  `check_collision_rejects_a_full_headroom_unless_ignored`,
  `check_collision_vetoes_liquid_in_the_feet_box`,
  `check_collision_vetoes_liquid_in_the_headroom_box` and
  `check_collision_vetoes_a_shape_in_each_box`. (An eleventh new test pins the pass path and is
  green by construction against a `Pass` stub.) The e2e job was skipped by the
  `needs: ladder` gate. Two earlier dispatches (50295216234, 50296559052) stopped at
  `fmt --check` on my own wrapping; fixed by hand, no code change.
- **Green** (run 50303458566 and, after the port README was committed to the test branch, the delivered run 50369750402): **57 passed / 0 failed**, `fmt` EXIT:0, `clippy -D warnings` EXIT:0 (0 warnings).

### In-game proof (hosted e2e, delivered run 50369750402, default + inverted SELFTEST + control)

- default leg **PASS + EXIT:0**: the sealed, dark room has a one-layer platform at the player's
  feet with two 1x1 holes. Both dry: **red 640**. Water in one hole: **red 314** (the dry
  neighbour's cross stays), and the parsed veto line reads
  `moreoverlays: light pass veto collide=0 liquid=1`. A bottom slab in the other hole's
  headroom: **red 314**, veto line `collide=1 liquid=0` (the second `TEST_BB` copy is the shape
  that vetoes). The unmodded control still draws nothing and names no mode.
- inverted **SELFTEST FAIL + EXIT:1**, **33 inverted assertions** rejected, including
  `selftest-collision-both-dry red: ... got 640 >= 50`,
  `selftest-collision-water removed the wet cross: expected the inverted ratio, got 314/640 <= 3/4`,
  `selftest-collision-water veto log (selftest): ... got ... collide=0 liquid=1`, and the same
  three for the slab (`collide=1 liquid=0`).
- Harness corrections of this slice: the sealed-cavity leg now samples a `low` box (x 20..70 %,
  y 30..90 %) because its field projects below the light box; the veto counters are printed on
  change (`moreoverlays: light pass veto collide=<n> liquid=<n>`) as the parsed readback; and the
  chunk overlay is cycled back to `NONE` before the pixel-exact legs (`ensure_chunk_none`), since
  the SELFTEST branch used to stop on `REGIONS`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `checkCollision` · full-block cell/headroom vetoes | tested | unit branches; in game the sealed cavity (`layer-ignoreLayer-false` red 0) |
| `checkCollision` · `TEST_BB` collision half | tested | e2e `collision-slab`: 314 vs dry 640, parsed `collide=1` |
| `checkCollision` · `TEST_BB` liquid half | tested | e2e `collision-water`: 314 vs dry 640, parsed `liquid=1` |
| `getSpawnModeAt` · below-liquid veto | not in this slice | recorded in `## Next slice`; the port still approximates `isEmptyBlock(below)` with `replaceable` |

### Package

`moreoverlays.hmod`, **33,271 B**, SHA-256
**`42b27f2cc980d639b10b68d0aad84fccb6139a436543a179ebde0e58fcf91eec`**, built twice on the runner
(`BUILD_CMP=identical`), `cargo horizon-mod check` EXIT:0, `fits` **`7ec3f5b  made for`**, deployed
by `gh-slice.sh mirror` from `hmod-package-50369750402` (the earlier green run 50303458566 built
32,804 B `753e602c…` with the author repo's stale packed README; the README commit superseded it).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 5 frame(s), sha256 04ecd43baeb0 collision-both-dry, 44afd4f8463c collision-water, 3f809b4d32c9 collision-slab, 5e586d46368b layer-ignoreLayer-false, 2b3378e37561 layer-ignoreLayer-true, verdict recorded, PNGs deleted

Verdicts: `collision-both-dry` shows two red crosses on the dark platform, one either side of the
crosshair; `collision-water` keeps only the cross of the dry hole (the water block renders dark, no
cross); `collision-slab` keeps only the dry hole's cross with the slab visible above the other;
`layer-ignoreLayer-false` shows no crosses; `layer-ignoreLayer-true` a field of red crosses. Every
image agrees with its parsed count (640/314/314/0/12535).

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full override=--backend); single backend: no other backend tried

The dispatch used `--backend groundbox` because this repo has no completed Sengi run (the 0.1.4
slice sat queued on Sengi for over two hours and was cancelled); Groundbox ran every dispatch of
this slice.

## Slice 8 — the below-block tests of `getSpawnModeAt` (0.1.6, pin 7ec3f5b, hosted)

Appended record. Slices 1-7 are not redone.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0** (`MIT status=pending ->
  dispatchable`). `dispatch-gate.py` -> **exit 6** ("OURS on main"), correct: GitHub
  `horizon-rust/horizon-mods` `main` carries `mods/moreoverlays.toml` with versions 0.1.3/0.1.2, and
  the open PR is **#2905 "Update moreoverlays 0.1.5"** (`submit/moreoverlays-0.1.4`). 0.1.5 is
  carried by that open PR, so this slice is **0.1.6**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 33,271 B sha256 `42b27f2c...` manifest 0.1.5.
- Jar inventory unchanged (75 entries). The rule was re-derived from
  `LightScannerVanilla.getSpawnModeAt` with `javap -p -c`: `below = pos.below()`;
  `Level.isEmptyBlock(below)` -> return 0; `Level.containsAnyLiquid(new AABB(below))` -> return 0
  (before the chiselsandbits check, `checkCollision` and the placement gate).
- Pin surface: `LevelRef::fluid_shape` is Side: both (`host/levels.rs`, already used) and
  `block_state_string` gives the exact air test; no new symbol.

### Rule and TDD (hosted ladder logs)

`runtime.rs` now returns the eight cells `LevelReader.containsAnyLiquid` reads for
`new AABB(below)` (both floored endpoints inclusive: `x..=x+1`, `y-1..=y`, `z..=z+1`) and
`spawn_candidate` rejects a liquid below as well as an empty one. `support.rs` reads those cells with
`LevelRef::fluid_shape` and counts the veto into the parsed `below=` field; a non-replaceable cell is
skipped before the exact tests (the placement gate's recorded approximation), so solid ground does
not inflate the veto counters.

- **Red first** (run 50469002828): fmt EXIT:0, **56 passed; 3 failed**, EXIT:101:
  `below_box_cells_are_the_inclusive_floored_corners`,
  `below_box_liquid_reads_the_cells_beyond_the_below_block`,
  `spawn_candidate_needs_a_replaceable_cell_over_non_empty_dry_ground`. The e2e job was skipped by
  the `needs: ladder` gate.
- Two intermediate e2e reds on the way (same family, recorded): run 50470712305 (ladder green, e2e
  red on `collision-water`: the interrupted tree had dropped the early placement gate, so solid
  cells read `collide=79 liquid=1`) and run 50474608641 (ladder green **59 passed / 0 failed**; e2e
  red on a new headroom-liquid leg that could not prove its branch: `collide=0 liquid=2` from
  flowing water). Both were fixed in the port/harness; the headroom-liquid leg was removed with the
  reason recorded in the coverage table.
- **Green** (run 50480477088): **59 passed / 0 failed**, fmt EXIT:0, clippy `-D warnings` EXIT:0
  (**0 warnings**).

### In-game proof (hosted e2e, run 50480477088)

Default leg **PASS + EXIT:0**, including the new below-block leg: `collision-belowLiquid` red
**314** against the both-dry **640**, parsed
`moreoverlays: light pass veto collide=0 liquid=0 below=1`; the water and headroom-slab legs are
unchanged (red 314 each, `liquid=1` / `collide=1`); the unmodded control still draws nothing and
names no mode.
Inverted **SELFTEST FAIL + EXIT:1**, **37 inverted assertions rejected**, including
`selftest-collision-belowLiquid removed the wet-below cross: expected the inverted ratio, got
314/640 <= 3/4` and `belowLiquid log (selftest): ... got ... below=1`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `getSpawnModeAt` · `isEmptyBlock(below)` | tested | unit `air_names_are_the_three_air_blocks` + `spawn_candidate_...`; e2e the dry hole over solid ground draws |
| `getSpawnModeAt` · `containsAnyLiquid(AABB(below))` | tested | e2e `collision-belowLiquid` 314 vs 640, parsed `below=1`; SELFTEST rejects it |
| `checkCollision` · headroom liquid half | not separately observable | unit `check_collision_vetoes_liquid_in_the_headroom_box`; in game the empty/empty shortcut returns Pass first, a non-empty `above` either collides in the headroom box or its fluid is already read by the feet box's inclusive upper endpoint, and flowing water pours into the feet box (measured `liquid=2`) |

### Gaps

- The jar returns mode 0 (Safe) **before** the below/collision/placement tests; the port runs those
  vetoes before the light read, so a lit cell over a liquid or under a ceiling loses its number in
  number mode where the jar draws it (crosses are unaffected). Carried to `## Next slice`.
- Unchanged from before: JEI item search `not ported`; config screen `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the placement gate keeps
  its approximation until a per-entity-type spawn read exists.

### Package

`moreoverlays.hmod`, **34,576 B**, sha256
**`95eb97ab1f01bf7ebdc8328c4fd3e81e4b866b8db03377035c7a5751687d1116`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50480477088`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 4 frame(s), sha256 28e79e641ccb collision-both-dry, 056ef93c117c collision-belowLiquid, b81a7cc2f7fc collision-water, 84b62a50ab1e selftest-collision-belowLiquid, verdict recorded, PNGs deleted

Verdicts: `collision-both-dry` shows two red crosses on the dark platform; `collision-belowLiquid`
keeps only the left cross once the waterlogged slab is under the right hole; `collision-water` keeps
only the left cross with water in the right hole; the SELFTEST frame repeats the belowLiquid one and
its inverted assertions were rejected. Each image agrees with its parsed count (640/314/314).

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 9 — the early Safe return of `getSpawnModeAt` (0.1.7, pin 7ec3f5b, hosted)

Appended record. Slices 1-8 are not redone.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`MIT status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6** ("OURS on main"),
  correct: the registry `horizon-rust/horizon-mods` `main` carries `mods/moreoverlays.toml`
  (0.1.3/0.1.2) and the open PR is **#2905 "Update moreoverlays 0.1.6"** (`submit/moreoverlays-0.1.4`),
  so the next unused version is **0.1.7**. No registry or PR call was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 34,576 B sha256 `95eb97ab…` manifest 0.1.6.
- Jar inventory unchanged (75 entries). The rule was re-derived from
  `LightScannerVanilla.getSpawnModeAt` with `javap -p -c`: the **first** test is
  `getBrightness(BLOCK, pos) >= light_SaveLevel` -> `return 0`, before `below`, the chiselsandbits
  check, `checkCollision` and the placement gate; the sky layer is read only after all of them.
- Pin surface: none new; `LevelRef::brightness(Block|Sky)` is already used.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `early_mode(block_light, save_level) -> Option<SpawnMode>` (`Some(Safe)` at or
above saveLevel, `None` when the vetoes still run). `support.rs` reads the block layer right after
the replaceable gate, returns the cell as `EarlySafe` when `early_mode` decides it, and reads the sky
layer only after every veto; the pass line now carries `safe=<n>` beside
`collide=/liquid=/below=` as the parsed readback.

- **Red first** (run **50488588888**): fmt EXIT:0, **59 passed; 1 failed**, `EXIT:101` -
  exactly `early_mode_is_safe_at_or_above_save_level` (`left: None, right: Some(Safe)`); the e2e
  job was skipped by the `needs: ladder` gate. (The preceding run 50487731145 was red at
  `fmt --check` only, on this slice's own tuple wrapping; fixed by hand, no code change.)
- **Green** (run **50504668105**): **60 passed / 0 failed**, fmt EXIT:0, clippy `-D warnings`
  EXIT:0 (**0 warnings**).
- Intermediate e2e reds on the way (same family, recorded): 50490509939 (the number leg drew 0
  green), 50494983181 (`tp` read back at x 7.59 - the destination was corrected as invalid
  movement - so the scan skipped a stone cell), 50498334045 (`camera pose` is a view override
  only; the scan origin follows the player), 50499977154 (`setblock` on the player's own cell
  was refused). The final leg therefore reuses the collision platform, whose holes the cross
  legs already prove sit in the sampled box.

### In-game proof (hosted e2e, run 50504668105)

Default leg **PASS + EXIT:0**, the new phase: hole A at (6,51,12) with a `waterlogged` bottom
slab under it and a glowstone in its headroom - `early-lit-over-liquid` green **805** with the
parsed `safe=2`, although the same dark cell is refused by the below-liquid test
(`below=1`); `early-dark` green **0** with `below=1`; the positive control over solid ground
`early-lit-control` green **805**. Inverted **SELFTEST FAIL + EXIT:1**, **42 inverted
assertions** rejected, including `selftest-early-dark green: expected overlay pixels in the
inverted run, got 0` and `selftest-early-lit-control green: expected the inverted (absent)
pixels, got 805 >= 10`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `getSpawnModeAt` · early Safe return before the vetoes | tested | unit `early_mode_is_safe_at_or_above_save_level`; e2e `early-lit-over-liquid` 805 green with `safe=2` vs `early-dark` 0; SELFTEST rejects both |

### Gaps

- The placement gate keeps its recorded approximation (`blocked(no-entity-type-dimensions)`):
  `early_mode` now decides a lit cell before it, which the jar also does.
- Unchanged from before: JEI item search `not ported`; config screen `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid
  half is not separately observable.

### Package

`moreoverlays.hmod`, **35,290 B**, sha256
**`7483ac36c789506e90d6ded8529df88ed270bc5fe233cccf26d5cb2004172109`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50504668105`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 3 frame(s), sha256 e53b7534d78e early-lit-over-liquid, 4f641980a38a early-lit-control, d29d61fcec63 early-dark, verdict recorded, PNGs deleted

Verdicts: `early-lit-over-liquid` shows green digit strokes beside the crosshair while the
waterlogged slab sits under that hole and the glowstone above it; `early-lit-control` the same
digits over solid ground; `early-dark` no digits at all. Each image agrees with its parsed count
(805/805/0 green).

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 10 — the spawn colours in game (0.1.8, pin 7ec3f5b, hosted)

Appended record. Slices 1-9 are not redone.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`MIT status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6** ("OURS on main"),
  correct: GitHub `horizon-rust/horizon-mods` `main` carries `mods/moreoverlays.toml` with
  **0.1.7** as its newest record and no open PR carried moreoverlays at the gate, so the next
  unused version is **0.1.8**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 35,290 B sha256 `7483ac36…` manifest 0.1.7.
- Jar inventory unchanged (225,681 B, 75 entries). The rule was re-derived with `javap -p -c`
  of the cached jar: `Config.class` declares `render_spawnAColor`, `render_spawnNColor` and
  `render_spawnSafeColor` whose TOML keys are `spawn_always_color`, `spawn_night_color` and
  `spawn_safe_color` under `rendersettings`; `CrossOverlayRenderer` reads the two crosses'
  colours and `NumberOverlayRenderer` all three numbers'.
- Pin surface: none new; the render hook and the config service are already used.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `canonical_key`: the jar's own TOML paths
(`rendersettings.spawn_always_color`, `spawn_night_color`, `spawn_safe_color`) are read as
this file's `render_spawnAlwaysColor`/`NightColor`/`SafeColor`, so a pack that carries the Java
mod's values keeps them. `support.rs` prints all three colours on every load
(`config loaded render_spawnAlwaysColor=… render_spawnNightColor=… render_spawnSafeColor=…`),
the parsed readback each leg asserts.

- **Red first** (run **50540596202**): fmt EXIT:0, **60 passed; 1 failed**, `EXIT:101` -
  exactly `config_accepts_the_jars_toml_paths_for_the_spawn_colours`; the e2e job was skipped
  by the `needs: ladder` gate.
- **Green** (run **50545548956**): **61 passed / 0 failed**, fmt EXIT:0, clippy
  `-D warnings` EXIT:0 (**0 warnings**).
- Intermediate e2e reds on the way (same family, recorded): run 50541812882 (opening a shaft
  to the sky flooded the sealed room; `night-jar` read 0 blue while `night-port` read 976) and
  run 50543224768 (`night-port` blue 10486 but the night phase launched a second game process
  whose log lines interleaved, so the readback saw `render_spawnNightColor=0xFFFF00` instead of
  0x0000FF). Both fixed in the harness: the night phase teleports to the open surface of the
  same world instead of opening the sealed room, and it stays in one game process.

### In-game proof (hosted e2e, run 50545548956)

Default leg **PASS + EXIT:0**:

- sealed dark room, cross mode: `colour-always-port` blue **2316**, red 0; with only the jar's
  `rendersettings.spawn_always_color` in the file `colour-always-jar` blue **2313**, red 0;
  default file `colour-always-default` red **2303**, blue 0;
- open surface, cross mode: `colour-night-port` blue **9912**, yellow 0; jar
  `rendersettings.spawn_night_color` only `colour-night-jar` blue **9933**, yellow 0; default
  `colour-night-default` yellow **9792**, blue 0.

Every capture's parsed readback named the adopted colour.

Inverted **SELFTEST FAIL + EXIT:1**, **65 inverted assertions** rejected (42 before this
slice), including `selftest-colour-always-port blue: expected the inverted (absent) pixels, got
2311 >= 25`, `selftest-colour-night-jar blue: ... got 9933 >= 25` and
`selftest-colour-night-default yellow: ... got 9792 >= 25`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `render_spawnAlwaysColor` (cross) | tested | e2e `colour-always-port` 2316 blue / 0 red; SELFTEST rejects |
| `rendersettings.spawn_always_color` (jar TOML path) | tested | e2e `colour-always-jar` 2313 blue / 0 red; SELFTEST rejects |
| `render_spawnNightColor` (cross) | tested | e2e `colour-night-port` 9912 blue / 0 yellow; SELFTEST rejects |
| `rendersettings.spawn_night_color` (jar TOML path) | tested | e2e `colour-night-jar` 9933 blue / 0 yellow; SELFTEST rejects |
| default differential | tested | `always-default` 2303 red / 0 blue; `night-default` 9792 yellow / 0 blue |
| other jar TOML paths (`lightoverlay.*`, `rendersettings.spawn_numbers`, `chunkbounds.*`) | not ported | this file's own key names are read; only the three spawn colours take the jar paths (next slice) |

### Gaps

- Only the three spawn-colour keys accept the jar's TOML path; the other
  `rendersettings.*`/`lightoverlay.*` keys still need this file's spelling.
- Unchanged from before: JEI item search `not ported`; config screen `not ported`;
  `simpleCheck` `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the
  headroom-liquid half is not separately observable; the placement gate keeps its
  approximation.

### Package

`moreoverlays.hmod`, **35,961 B**, sha256
**`3444ace6e6fc3e4193a06a682006d0290131e8326107f81858630c1b03c55845`**, two in-workflow
builds `BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for`
(EXIT:0), deployed by `gh-slice.sh mirror` from `hmod-package-50545548956`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 12 frame(s), sha256 9532eeacf347 colour-always-port, 7c21f5d9c59f colour-always-jar, 3021efa8c30f colour-always-default, ce8ea1992bcf colour-night-port, f902d30206b5 colour-night-jar, 02b38b5ba386 colour-night-default, 3e5ef2f7efdd selftest-colour-always-port, c9f28ad2bb46 selftest-colour-always-jar, 0056609b147b selftest-colour-always-default, 3f38261ad727 selftest-colour-night-port, 994ea172b013 selftest-colour-night-jar, c5d59d9a4705 selftest-colour-night-default, verdict recorded, PNGs deleted

Verdicts: the always frames show a field of blue crosses in the sealed dark room for both keys and red crosses for the default file; the night frames show blue crosses over the sunlit surface platform for both keys and yellow crosses for the default. Every image agrees with its parsed count (2316/2313/2303 red; 9912/9933/9792 yellow).

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 11 — the remaining jar config paths (0.1.9, pin 7ec3f5b, hosted)

Appended record. Slices 1-10 are not redone. This section supersedes slice 10's `not ported` row for the remaining jar TOML paths.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`MIT status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6** ("OURS on main"),
  correct: GitHub `horizon-rust/horizon-mods` `main` carries `mods/moreoverlays.toml` with
  **0.1.8** as its newest record and no open PR carried moreoverlays at the gate, so the next
  unused version is **0.1.9**. No registry or PR call was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 35,961 B sha256 `3444ace6…` manifest 0.1.8.
- Jar inventory unchanged (225,681 B, 75 entries). The rule was re-derived with `javap -p -c` of
  the cached jar's `Config.class`: the builder `push`es `lightoverlay`, `chunkbounds` and
  `rendersettings`, and every light key (`spawn_numbers`, `uprange`, `downrange`, `hrange`,
  `ignoreLayer`, `ignoreSpawnList`, `simpleCheck`, `saveLevel`, `update_interval_frames`) is
  declared under `[lightoverlay]`; the chunk colours are `chunk_edge_color`,
  `chunk_grid_color`, `chunk_mid_color` under `[rendersettings]`.
- Pin surface: none new; the config service is already used.

### Rule and TDD (hosted ladder logs)

`canonical_key` now maps the whole jar path set onto this file's spelling
(`lightoverlay.{saveLevel,uprange,downrange,hrange,ignoreLayer,ignoreSpawnList,simpleCheck,update_interval_frames,spawn_numbers}`
-> `light.*`/`rendersettings.spawn_numbers`; `rendersettings.{chunk_edge_color,chunk_grid_color,chunk_mid_color}`
-> `render_chunk*Color`), and `parse_config` tracks a `[section]` header so a real TOML file's
bare keys read exactly like dotted lines. The writer is unchanged (dotted keys, no headers), so
both spellings read the same file.

- **Red first** (run **50549685467**): fmt EXIT:0, **61 passed; 3 failed**, `EXIT:101` -
  exactly `config_accepts_the_jars_light_paths`,
  `config_accepts_the_jars_render_paths` and `config_reads_the_jars_toml_sections`; the e2e
  job was skipped by the `needs: ladder` gate. (The preceding run 50549216610 was red at
  `fmt --check` only, on this slice's own assert wrapping; fixed by hand, no code change.)
- **Green** (run **50551386589**): **64 passed / 0 failed**, fmt EXIT:0, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50551386589, default + inverted SELFTEST)

Default leg **PASS + EXIT:0**. The new scan-volume legs, with the same platform and the far hole
of the existing scan leg:

- flat spelling `light.hrange=4`: red **0**, parsed `cells=81`; `light.hrange=6`: red **274**,
  parsed `cells=156` (`north=5`, the behind clamp);
- the jar's `[lightoverlay]` TOML file alone at `hrange=4`: red **0**, parsed `cells=81`;
  at `hrange=6`: red **274**, parsed `cells=156` - the same readings as the flat spelling
  (`expect_same`);
- the jar's TOML file at `hrange=6 saveLevel=0`: red **0** with parsed `cells=156` and
  `safe` non-zero - saveLevel is read and makes every cell early-Safe.

Inverted **SELFTEST FAIL + EXIT:1**, **71 inverted assertions** rejected (65 before this slice),
including `selftest-scan-jar-hrange4 red (selftest): expected the values to differ, got 371 == 371`
and `selftest-scan-jar-hrange6 red (selftest): expected the values to differ, got 645 == 645`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `[lightoverlay]` keys (`saveLevel`, three ranges, `ignoreLayer`, `ignoreSpawnList`, `simpleCheck`, `update_interval_frames`, `spawn_numbers`) | tested | unit `config_accepts_the_jars_light_paths` + `config_reads_the_jars_toml_sections`; e2e jar-TOML `hrange` 4/6 and `saveLevel=0` |
| `[rendersettings]` chunk colours (`chunk_edge_color`, `chunk_grid_color`, `chunk_mid_color`) | tested | unit `config_accepts_the_jars_render_paths` |
| `[section]` header composition | tested | unit `config_reads_the_jars_toml_sections`; e2e every jar leg writes a `[lightoverlay]` header |
| `[chunkbounds]` keys (`radius`, `middle`) | tested | already this file's spelling; unit `config_reads_the_jars_toml_sections` reads them under the header |

### Gaps

- The jar's TOML is nested; this parser reads one section level (`[a]`), which is all the jar
  declares. A `[[array]]` or a dotted key inside a section (`a.b=`) composes as `section.a.b`
  and is ignored unless canonical.
- Unchanged from before: JEI item search `not ported`; config screen `not ported`;
  `simpleCheck` `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the
  headroom-liquid half is not separately observable; the placement gate keeps its approximation.

### Package

`moreoverlays.hmod`, **37,524 B**, sha256
**`a332644f198b8d25622c799376ac6f6d87b9ea8caf3c44b6e41a6c06ae016aa1`**, two in-workflow
builds `BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for`
(EXIT:0), deployed by `gh-slice.sh mirror` from `hmod-package-50551386589`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 8 frame(s), sha256 1fb1ab3a210c scan-hrange4, 7b41925edfd4 scan-hrange6, 58f635775c77 scan-jar-hrange4, 3bb264d661e9 scan-jar-hrange6, c31bbb3c147c scan-jar-saveLevel0, e4abf9da8b96 selftest-scan-jar-hrange4, a51d6f02154e selftest-scan-jar-hrange6, 2993db6be4d2 selftest-scan-jar-saveLevel0, verdict recorded, PNGs deleted

Verdicts: `scan-hrange4` shows no crosses; `scan-hrange6` one red cross at the far hole;
`scan-jar-hrange4` none and `scan-jar-hrange6` the same single cross from the TOML file alone;
`scan-jar-saveLevel0` no crosses although hrange is 6. The SELFTEST mirrors show the CORNERS
chunk legs and the crosses the log inverts. Each image agrees with its parsed count
(0/274/0/274/0). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50551386589/`
(`shots-manifest.txt` + `verdict-visual-50551386589.txt`).

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 12 — the number scale and the line width (0.1.10, pin 7ec3f5b, hosted)

Appended record. Slices 1–11 are not redone.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**. `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carries
  `mods/moreoverlays.toml` with **0.1.9** as its newest record and `gh pr list --state open --search
  moreoverlays` returned `[]` at the gate, so the next unused version is **0.1.10**. No registry or PR call
  was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 37,524 B sha256 `a332644f…` manifest 0.1.9.
- Jar inventory unchanged (225,681 B, 75 entries).
- **Brief/artefact conflict, resolved in the artefact's favour (AGENTS.md):** the brief declared
  `spawn_number_scale` `defineInRange(name, 1.0, 0.25, 5.0)` and `spawn_line_width` `1.0`. `javap -p -c`
  of the cached jar's `Config.class` measures `spawn_number_scale` as a `DoubleValue`
  `defineInRange(name, 0.07, 0.005, 0.5)` and `spawn_line_width` as a `DoubleValue`
  `defineInRange(name, 2.0, 0.0, 1.7976931348623157E308)`. The slice is implemented against the
  measured values and the in-game assertion uses them (0.5 vs the 0.07 default).
- Pin surface: none new; the render hook and config service are already used.

### Upstream rule (the jar's bytecode, read with javap)

`NumberOverlayRenderer.renderOverlays` reads `Config.render_spawnNumberScale` as a `double`, casts it to
`float` (`d2f`) and applies it as the pose scale (`poseStack.scale(scale, -scale, scale)`) before drawing
the block-light string centered on a **9-pixel** font line (`9 / 2`). `CrossOverlayRenderer` reads
`Config.render_spawnLineWidth` as a `double`, keeps `boolean thin = width <= 2.0`, and draws
`DEBUG_LINES` at `RenderSystem.lineWidth(1.0f)` when thin, `TRIANGLES` (quads of that thickness)
otherwise.

### Rule and TDD (hosted ladder logs)

`OverlayConfig` gains `spawn_number_scale` (default 0.07) and its `spawn_line_width` becomes `f32`
(default 2.0); `parse_float` reads the jar's `2.0` spelling and both values clamp to their measured
ranges (`0.005..=0.5`; `0.1..=16.0` for the width, because the SDK refuses a non-positive width and the
batch is capped). `number_glyph_scale` is the jar's nine-pixel line times the setting; `plan_light`
draws the digits at it and gives every line the configured width.

- **Red first** (run **50564834586**): fmt EXIT:0, **64 passed; 5 failed**, `EXIT:101` — exactly
  `config_reads_the_jars_number_scale`, `config_reads_the_jars_float_line_width`,
  `number_scale_and_line_width_clamp_to_their_declared_ranges`,
  `number_glyph_scale_is_the_jars_font_line_times_the_setting` and
  `number_scale_grows_the_drawn_digit`. The e2e job was skipped by the `needs: ladder` gate.
- **Intermediate e2e red** (run 50565336163, same family, recorded): ladder green (69 passed,
  package built 39,299 B `64b9bf1d…`), e2e red on `scale-line-width: expected more than 0, got 0` —
  the glowstone placed for the number leg also lit the neighbouring hole, so cross mode had no
  non-Safe cell to draw. Fixed in the harness (clear it and wait out a pass); no product change.
- **Green** (run **50566661808**): **69 passed / 0 failed**, fmt EXIT:0, clippy `-D warnings` EXIT:0
  (**0 warnings**).

### In-game proof (hosted e2e, run 50566661808, default + inverted SELFTEST)

Default leg **PASS + EXIT:0**:

- number mode, same lit cell: `scale-number-scale-default` green **908** (jar default 0.07) →
  `scale-number-scale-max` green **3395** (`rendersettings.spawn_number_scale=0.5`, the declared max);
- cross mode, same platform: `scale-width-default` red **640** (default 2.0) →
  `scale-width-wide` red **2402** (`rendersettings.spawn_line_width=8`);
- the parsed readbacks name the adopted values each time: `spawn_number_scale=0.07
  spawn_line_width=2`, `spawn_number_scale=0.5 spawn_line_width=2`,
  `spawn_number_scale=0.07 spawn_line_width=8`.

Inverted **SELFTEST FAIL + EXIT:1**, **77 inverted assertions** rejected (71 before this slice),
including `selftest-scale-number-scale (selftest): expected the inverted run to stay flat, got
3395 > 908`, `selftest-scale-line-width (selftest): … got 2402 > 640` and three
`scale/width log (selftest)` rejections.

The base glyph now follows the jar's font line (9 × scale = 0.63 at the default) instead of the fixed
0.55, so number-mode counts of unchanged legs moved slightly (e.g. `early-lit-over-liquid` 805 →
908); their assertions are minimums and stayed green.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `render_spawnNumberScale` (`rendersettings.spawn_number_scale`) | tested | unit `config_reads_the_jars_number_scale`, `number_scale_and_line_width_clamp_to_their_declared_ranges`, `number_glyph_scale_is_the_jars_font_line_times_the_setting`, `number_scale_grows_the_drawn_digit`; e2e green 908 → 3395, parsed `spawn_number_scale=0.5`; SELFTEST rejects |
| `render_spawnLineWidth` (`rendersettings.spawn_line_width`) | tested | unit `config_reads_the_jars_float_line_width`, the clamp test; e2e red 640 → 2402 at width 8, parsed `spawn_line_width=8`; SELFTEST rejects |

### Gaps

- The width's declared range is `0.0..=f64::MAX` in the jar; the port keeps `0.1..=16.0` (the SDK
  refuses a zero width; 16 px is the batch cap). A width in `(0, 0.1)` reads as 0.1.
- Unchanged from before: JEI item search `not ported`; config screen `not ported`;
  `simpleCheck` `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the
  headroom-liquid half is not separately observable; the placement gate keeps its approximation.

### Package

`moreoverlays.hmod`, **39,299 B**, sha256
**`64b9bf1d1f0efd42a30412138942caa25651d0107b7f07b38b9e03fdd6ff0168`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0), deployed
by `gh-slice.sh mirror` from `hmod-package-50566661808`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 8 frame(s), sha256 191fa9ee2a12 scale-number-scale-default, 6f5682136191 scale-number-scale-max, c99e84482dae scale-width-default, fc754f7fb06f scale-width-wide, b39b2b995694 selftest-scale-number-scale-default, 0d54e7f4f3c9 selftest-scale-number-scale-max, 3bc8529a060f selftest-scale-width-default, 1273fcbd9e47 selftest-scale-width-wide, verdict recorded, PNGs deleted

Verdicts: `scale-number-scale-default` shows two small green seven-segment digits beside the
crosshair; `scale-number-scale-max` the same cells as big strokes spanning most of the view;
`scale-width-default` two thin red crosses on the dark platform; `scale-width-wide` the same crosses
visibly thicker. The SELFTEST mirrors repeat those scenes and their inverted assertions were
rejected. Every image agrees with its parsed count (908/3395/640/2402).

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 13 — the chunk ring's remaining config (0.1.11, pin 7ec3f5b, hosted)

Appended record. Slices 1–12 are not redone; this section corrects the GRID colour mapping of slice 1 and proves the three remaining chunk settings in game.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0** (`MIT status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6** ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carries `mods/moreoverlays.toml` with **0.1.9** as its newest record, the open PR is **#3160 "Update moreoverlays 0.1.10"** (`submit/moreoverlays-0.1.10`), so the next unused version is **0.1.11**. No registry or PR call was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 39,299 B sha256 `64b9bf1d…` manifest 0.1.10.
- Jar inventory unchanged (225,681 B, 75 entries). The rule was re-derived from `ChunkBoundsRenderer.renderOverlays` with `javap -p -c`: the radius loop draws `renderEdge`/`renderEdgeThick` posts at every boundary `-16-radius*16 .. radius*16` in `render_chunkEdgeColor` (red), the four `renderGrid`/`renderGridThick` calls then draw the current chunk's boundary in `render_chunkGridColor` (green), the middle cross (`chunk_ShowMiddle`) in `render_chunkMiddleColor` (yellow), and `render_chunkThick` selects the thick renderer for all of them.
- Pin surface: none new; the render hook and the config service are already used.

### Rule and TDD (hosted ladder logs)

The port had the GRID colours inverted against the bytecode (red on the current chunk, green on the neighbours) and the parsed `config loaded` line did not name the chunk settings. `plan_lines` now draws the jar's mapping: the radius lattice is red, the current chunk's four boundaries green; `support.rs` prints `chunkbounds.radius`, `chunkbounds.middle` and `rendersettings.chunk_line_thick` on every load.

- **Red first** (run **50569971179**): fmt EXIT:0, **69 passed; 2 failed**, `EXIT:101` - exactly `radius_two_extends_the_red_lattice` (`4 vs 4`) and `the_current_chunk_boundaries_are_the_grid_colour` (`got [4294901760, …]`); the e2e job was skipped by the `needs: ladder` gate.
- An intermediate ladder red **50571497865** was `fmt --check` only on this slice's own macro wrapping; fixed by hand, no code change.
- **Green** (run **50572134364**): **71 passed / 0 failed**, fmt EXIT:0, clippy `-D warnings` EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50572134364, default + inverted SELFTEST)

Default leg **PASS + EXIT:0**, the new `chunk_config_leg` on the fixed platform view (pitch 15 so the far ring stays in the sampled band) in GRID mode, each phase rewriting the config file (live reload) and asserting the parsed readback beside the frame:

- `chunkcfg-radius1`: red **3578**, green 3061, yellow **805**; parsed `… chunkbounds.radius=1 chunkbounds.middle=true rendersettings.chunk_line_thick=false`;
- `chunkcfg-radius2`: red **5653** (the extra red ring at the far boundary), parsed `chunkbounds.radius=2`;
- `chunkcfg-middleOff`: yellow **0**, red 5672, parsed `chunkbounds.middle=false`;
- `chunkcfg-thick`: red **7584**, green 6223, parsed `rendersettings.chunk_line_thick=true`.

The four-mode phase still passes with the corrected mapping (`grid` red 2012 / green 4587 / yellow 1210, `corners` red 460, `regions` red 766). Inverted **SELFTEST FAIL + EXIT:1**, **90 inverted assertions rejected** (77 before this slice), including `selftest-chunkcfg-radius2 widened the red lattice (selftest): … got 5653 > 3582`, `selftest-chunkcfg-middleOff yellow: … got 0`, `selftest-chunkcfg-thick widened the lines (selftest): … got 7584 > 5672` and four `chunk config log (selftest)` rejections.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `chunkbounds.radius` (`renderEdge` ring) | tested | unit `radius_two_extends_the_red_lattice`; e2e red 3578 → 5653; SELFTEST rejects |
| `chunkbounds.middle` | tested | unit `middle_cross_is_yellow_only_when_enabled`; e2e yellow 805 → 0; SELFTEST rejects |
| `rendersettings.chunk_line_thick` | tested | e2e red 5672 → 7584; SELFTEST rejects |
| GRID colour mapping (`renderEdge` red ring vs `renderGrid` green current chunk) | tested | unit `the_current_chunk_boundaries_are_the_grid_colour`; grid phase red 2012 / green 4587 |
| parsed readback of the three settings | tested | `check_chunk_log` in the four phases |

### Gaps

- The jar draws the radius lattice and the middle cross in EVERY mode (they precede the GRID branch); the port draws the lattice and middle cross only in GRID, as slice 1 established (CORNERS/REGIONS keep their own shape). Unchanged by this slice.
- The flattened line model keeps one line per boundary: the jar's red corner posts and its green lines offset by 0.005 are not separately drawn where they overlap.
- Unchanged from before: JEI item search `not ported`; config screen `not ported`; `simpleCheck` `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid half is not separately observable; the placement gate keeps its approximation; the line width's jar range is capped at 16 px.

### Package

`moreoverlays.hmod`, **40,432 B**, sha256 **`9b3d72f04ecff3e3f72a2d7af9281ac2734179310d7ccfb67e5a3cb6f84bfc42`**, two in-workflow builds `BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0), deployed by `gh-slice.sh mirror` from `hmod-package-50572134364`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 8 frame(s), sha256 b6eec0e01c00 chunkcfg-radius1, 58272caabc13 chunkcfg-radius2, ebf0b6e80799 chunkcfg-middleOff, d709accc446a chunkcfg-thick, 9d25c79d6c32 selftest-chunkcfg-radius1, e375a28c81f0 selftest-chunkcfg-radius2, a45eae780acb selftest-chunkcfg-middleOff, 9cf6faf852de selftest-chunkcfg-thick, verdict recorded, PNGs deleted

Verdicts: `chunkcfg-radius1` shows one red ring near the horizon with the green current-chunk lines and the yellow middle cross; `chunkcfg-radius2` adds a second red ring at the far boundary; `chunkcfg-middleOff` loses the yellow cross only; `chunkcfg-thick` draws every line twice as wide. The SELFTEST frames repeat the same scenes and their inverted assertions were rejected. Every image agrees with its parsed count (3578/5653/5672/7584 red, 805/0 yellow).

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 14 — the three chunk-boundary colours in game (0.1.12, pin 7ec3f5b, hosted)

Appended record. Slices 1–13 are not redone.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0** (`MIT status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6** ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carries `mods/moreoverlays.toml` with **0.1.10** as its newest record and the open PR is **#3182 "Update moreoverlays 0.1.11"** (`submit/moreoverlays-0.1.11`), so the next unused version is **0.1.12**. No registry or PR call was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 40,432 B sha256 `9b3d72f0…` manifest 0.1.11.
- Jar inventory unchanged (225,681 B, 75 entries). The colour rule was re-derived from `ChunkBoundsRenderer.renderOverlays` (read in slice 13): the radius lattice, corner legs and region borders take `render_chunkEdgeColor`, the current chunk's four boundaries `render_chunkGridColor`, the middle cross `render_chunkMiddleColor`.
- Pin surface: none new; the render hook and the config service are already used.

### Rule and TDD (hosted ladder logs)

The config parser already read the three colours (both spellings, slice 11), but `ChunkConfig` carried none of them and `plan_lines` drew the constants; the parsed `config loaded` line did not name them either. `ChunkConfig` now carries `edge_color`/`grid_color`/`middle_color` (renderer-ready: the glue applies `opaque()` exactly as the light renderer's colours do), `plan_lines` draws them in every mode, and the `config loaded`/`config defaults` lines name `render_chunkEdgeColor=0x… render_chunkGridColor=0x… render_chunkMiddleColor=0x…` as the parsed readback.

- **Red first** (run **50575016570**): fmt EXIT:0, **71 passed; 1 failed**, `EXIT:101` — exactly `chunk_lines_take_the_configured_colours` ("the radius lattice takes render_chunkEdgeColor"); the e2e job was skipped by the `needs: ladder` gate.
- **Intermediate e2e red** (run 50575849466, same family, recorded): ladder green (**72 passed / 0 failed**, clippy 0 warnings), e2e red on `chunkcfg-colour-middle yellow: expected no overlay pixels, got 84`. Root cause read from the frame: those 84 pixels are the vanilla crosshair, which inverts what sits under it — over the yellow middle line they read as 84 blue at baseline, over the blue line as 84 yellow. The assertion became a relative drop (`expect_ratio_below … 1 4`), still fail-capable: an unconsumed colour keeps its baseline ratio.
- **Green** (run **50577136161**): fmt EXIT:0, **72 passed / 0 failed**, clippy `-D warnings` EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50577136161, default + inverted SELFTEST, SHOT_GATE=PASS frames=82)

Default leg **PASS + EXIT:0**, the colour phases in GRID on the fixed platform view, each rewriting the file and asserting the parsed readback beside the frame:

- `chunkcfg-colour-default`: red **3586**, green **3068**, yellow **806**, blue 84;
- `chunkcfg-colour-edge` with only `rendersettings.chunk_edge_color=0x0000FF`: red **0**, blue **3467**, parsed `render_chunkEdgeColor=0x0000FF`;
- `chunkcfg-colour-middle` with only `chunk_mid_color=0x0000FF`: yellow **84** (the crosshair only), blue **824**, parsed `render_chunkMiddleColor=0x0000FF`;
- `chunkcfg-colour-grid` with only `chunk_grid_color=0x0000FF`: green **0**, blue **3212**, parsed `render_chunkGridColor=0x0000FF`.

Inverted **SELFTEST FAIL + EXIT:1**, **102 inverted assertions rejected** (90 before this slice), including `selftest-chunkcfg-colour-edge red: expected overlay pixels in the inverted run, got 0`, `selftest-chunkcfg-colour-edge blue (selftest): expected the inverted run to stay flat, got 3467 > 84`, `selftest-chunkcfg-colour-middle yellow: expected the inverted ratio, got 84/806 <= 1/4`, `selftest-chunkcfg-colour-grid green: expected overlay pixels in the inverted run, got 0`, `selftest-chunkcfg-colour-grid blue (selftest): … got 3212 > 84` and the `render_chunkEdgeColor`/`render_chunkGridColor` log rejections.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `render_chunkEdgeColor` (`[rendersettings] chunk_edge_color`) | tested | e2e `chunkcfg-colour-edge`: parsed `render_chunkEdgeColor=0x0000FF`, red 3586 → 0, blue 84 → 3467; SELFTEST rejects |
| `render_chunkMiddleColor` (`chunk_mid_color`) | tested | e2e `chunkcfg-colour-middle`: parsed `render_chunkMiddleColor=0x0000FF`, yellow 806 → 84 (crosshair only), blue rises to 824; SELFTEST rejects |
| `render_chunkGridColor` (`chunk_grid_color`) | tested | e2e `chunkcfg-colour-grid`: parsed `render_chunkGridColor=0x0000FF`, green 3068 → 0, blue rises to 3212; SELFTEST rejects |

### Gaps

- The crosshair inverts the line under it, so an overlay colour can never be asserted as an exact zero at the screen centre; the colour legs assert a relative drop plus the channel's rise instead.
- Unchanged from before: JEI item search `not ported`; config screen `not ported`; `simpleCheck` `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid half is not separately observable; the placement gate keeps its approximation; the line width's jar range is capped at 16 px; the jar's radius lattice and middle cross are drawn in every mode while the port draws them only in GRID.

### Package

`moreoverlays.hmod`, **40,921 B**, sha256 **`7c12f4cbd8f9b2db75fb274ffeaa3abca5ea365d3895868db751a8ab8868fad7`**, two in-workflow builds `BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0), deployed by `gh-slice.sh mirror` from `hmod-package-50577136161`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 8 frame(s), sha256 c536c86bcc2d chunkcfg-colour-default, 65e784fa6d9b chunkcfg-colour-edge, 0a7b2bae6b1a chunkcfg-colour-middle, c705490fed22 chunkcfg-colour-grid, 7245f632cb06 selftest-chunkcfg-colour-default, 474dd9a9ec99 selftest-chunkcfg-colour-edge, 0eb880d6bf60 selftest-chunkcfg-colour-middle, dffef27b7137 selftest-chunkcfg-colour-grid, verdict recorded, PNGs deleted

Verdicts: `chunkcfg-colour-default` shows the red lattice, green current-chunk lines and yellow middle cross; `chunkcfg-colour-edge` turns the lattice ring blue with no red ring left; `chunkcfg-colour-middle` turns the middle cross blue (the 84 residual "yellow" pixels are the crosshair inverting it); `chunkcfg-colour-grid` turns the current chunk's four boundaries blue with no green left. The SELFTEST frames repeat the same scenes and their inverted assertions were rejected. Every image agrees with its parsed count (3586/0/84/0 red-yellow, 3467/824/3212 blue). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50577136161/` (`shots-manifest.txt` + `verdict-visual-50577136161.txt`); PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 15 — the unconditional chunk lattice and middle cross (0.1.13, pin 7ec3f5b, hosted)

Appended record. Slices 1–14 are not redone. This section closes the gap of slices 1 and 13 (the jar draws the lattice and the middle cross in every mode; the port drew them only in GRID).

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0** (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6** ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carries `mods/moreoverlays.toml` with **0.1.12** as its newest record (PR **#3196 "Update moreoverlays 0.1.12" merged 2026-12-20T04:11:31Z**) and `gh pr list --state open --search moreoverlays` returned `[]`, so the next unused version is **0.1.13**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 40,921 B sha256 `7c12f4cb…8868fad7` manifest 0.1.12.
- Jar inventory unchanged (225,681 B, 75 entries). The rule was re-derived first-hand from `javap -p -c` of `ChunkBoundsRenderer.renderOverlays`: the radius `renderEdge` double loop (offsets 474–564) and the `chunk_ShowMiddle` cross (567–630) run **before** the mode dispatch (`getMode()` compared with `GRID` at 630 and `REGIONS` at 938). No new pin surface; the render hook and config service are already used.

### Rule and TDD (hosted ladder logs)

`plan_lines` now draws the radius lattice and the middle cross before its mode match, for every non-NONE mode; only GRID keeps the `renderGrid` green on the current chunk's four boundaries (the flattened one-line-per-boundary model, unchanged). `NONE` still draws nothing. The jar's CORNERS legs and REGIONS borders lie on the lattice lines in view, so those frames are byte-identical to the CORNERS ones at the same radius (measured sha256 equality).

- **Red first** (run **50579841986**): fmt EXIT:0, **72 passed; 3 failed**, `EXIT:101` — exactly `corners_and_regions_draw_the_unconditional_radius_lattice` ("Corners must draw the x=-16 lattice line"), `the_middle_cross_is_drawn_in_every_mode` ("left: 0, right: 2") and `chunk_lines_take_the_configured_colours` ("the middle cross takes render_chunkMiddleColor in CORNERS too"); the e2e job was skipped by the `needs: ladder` gate. The dispatch used `GHSLICE_ADMISSION_BYPASS=1` once because the GH queue backlog was at its cap (`ROUTE_ADMISSION backend=github allowed=yes reason=queue-backlog-bypassed`); the green dispatch was admitted normally (`reason=github-ok`).
- **Green** (run **50580870960**): fmt EXIT:0, **75 passed / 0 failed**, clippy `-D warnings` EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50580870960, default + inverted SELFTEST, SHOT_GATE=PASS frames=92)

Default leg **PASS + EXIT:0**, the new leg on the fixed platform view (pitch 15) in CORNERS then REGIONS, each phase rewriting the config file (live reload) and asserting the parsed readback beside the frame:

- `chunkuncond-corners-r0`: red **3109**, yellow 810, parsed `chunkbounds.radius=0 chunkbounds.middle=true`;
- `chunkuncond-corners-r1`: red **6631** (> 3109), yellow **806**, parsed `chunkbounds.radius=1`;
- `chunkuncond-corners-midOff`: yellow **0**, parsed `chunkbounds.middle=false`;
- `chunkuncond-regions-r0`: red **3109**; `chunkuncond-regions-r1`: red **6631** (> 3109), yellow **806**.

The four-mode phase now asserts the cross and lattice in CORNERS and REGIONS too (`corners` red 6572 / yellow 1200, `regions` red 6573 / yellow 1200, `grid` unchanged, `none` and the unmodded control 0/0/0). Inverted **SELFTEST FAIL + EXIT:1**, **112 inverted assertions rejected** (102 before this slice), including the five of the new leg: `selftest-chunkuncond corners lattice (selftest): expected the inverted run to stay flat, got 6631 > 3109`, `selftest-chunkuncond corners middle yellow: expected the inverted (absent) pixels, got 806 >= 25`, `selftest-chunkuncond corners middle off yellow: expected the inverted ratio, got 0/806 <= 1/4`, `selftest-chunkuncond regions lattice (selftest): … got 6631 > 3109`, `selftest-chunkuncond regions middle yellow: … got 806 >= 25`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| unconditional radius lattice (`renderEdge` before the mode switch) | tested | unit `corners_and_regions_draw_the_unconditional_radius_lattice`; e2e CORNERS red 3109 → 6631, REGIONS 3109 → 6631; SELFTEST rejects both |
| unconditional middle cross (`chunk_ShowMiddle`) | tested | unit `the_middle_cross_is_drawn_in_every_mode` + `middle_off_draws_no_cross_in_any_mode`; e2e yellow 806 in CORNERS/REGIONS, 0 with middle off; SELFTEST rejects |
| GRID's green current-chunk lines over the lattice | tested | unchanged tests `the_current_chunk_boundaries_are_the_grid_colour`, `radius_zero_draws_only_the_current_chunk` |

### Gaps

- The flattened line model keeps one line per boundary: the jar's red corner posts and its green lines offset by 0.005 are not separately drawn where they overlap.
- Unchanged from before: JEI item search `not ported`; config screen `not ported`; `simpleCheck` `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid half is not separately observable; the placement gate keeps its approximation; the line width's jar range is capped at 16 px.

### Package

`moreoverlays.hmod`, **41,683 B**, sha256 **`71d3fad44a3ac3fad11f6f67186ecfe22d67ee35c488e4309e90293136091610`**, two in-workflow builds `BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0), deployed by `gh-slice.sh mirror` from `hmod-package-50580870960`.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 12 frame(s), sha256 0b3b46ac2b41 chunkuncond-corners-r0, 640b733d32b2 chunkuncond-corners-r1, e218bfeac22e chunkuncond-corners-midOff, 0b3b46ac2b41 chunkuncond-regions-r0, 640b733d32b2 chunkuncond-regions-r1, b3809c891b74 selftest-chunkuncond-corners-r0, 7123498c8710 selftest-chunkuncond-corners-r1, ccd8ab632f90 selftest-chunkuncond-corners-midOff, b3809c891b74 selftest-chunkuncond-regions-r0, 7123498c8710 selftest-chunkuncond-regions-r1, cadc4fd41443 corners, ec3c6ae177f5 regions, verdict recorded, PNGs deleted

Verdicts: `chunkuncond-corners-r0` shows the red boundary lattice around the current chunk plus the yellow middle cross through the player; `chunkuncond-corners-r1` adds a second, farther red ring with the same cross; `chunkuncond-corners-midOff` keeps the lattice and loses the cross entirely; the REGIONS pair is byte-identical to the CORNERS pair (the region border and corner legs lie on the lattice lines). The SELFTEST frames repeat the same real scenes and their inverted assertions were rejected. Every image agrees with its parsed count (3109/6631 red, 810/806/0 yellow). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50580870960/` (`shots-manifest.txt`) plus `verdict-visual-50580870960.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 16 — the config screen (0.1.14, pin 7ec3f5b, hosted)

Appended record. Slices 1–15 are not redone. This section supersedes every earlier coverage row
`config screen (options/save/undo GUI) | not ported` and the matching gap-list entries.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carries
  `mods/moreoverlays.toml` with **0.1.12** as its newest record (PR #3196 merged
  2026-12-20T04:11:31Z), the open PR is **#3208 "Update moreoverlays 0.1.13"**
  (`submit/moreoverlays-0.1.13`), so the next unused version is **0.1.14**. No registry or
  PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 41,683 B sha256 `71d3fad4…` manifest 0.1.13.
- Jar inventory unchanged (225,681 B, 75 entries; the same renderer/GUI/config families).
- **Screen gate: PASS.** The pin stamps a client screen surface:
  `ClientHost::mod_screen_open(mod_id)` / `mod_screen_close` (`host/screens.rs`, `WorldOnly`),
  the screen hooks (`screen_opening`, `screen_closing`, `screen_init_post`,
  `screen_render_pre/background/foreground/post`, `screen_click`, `screen_key_pressed_pre`,
  `screen_mouse_button_pressed_pre`, `screen_mouse_button_released_pre`,
  `screen_mouse_dragged_pre`, `screen_char_typed_pre`, …), real widgets
  (`mod_api::client::widgets::{Button, TextField, Widgets, Outcome}`) and client command
  registration (`register_client_commands` + the client `command` hook). Nothing is
  `blocked`.

### Upstream shape (the jar's bytecode, read with javap)

`ConfigScreen` extends `Screen` over a `ModConfigSpec`: a `ConfigOptionList` of
`OptionCategory` / `OptionBoolean` (toggle button) / `OptionColor` (hex EditBox) /
`OptionGeneric` (EditBox) entries, with Undo Changes, Reset Settings, Save and Back; its title
is `gui.config.moreoverlays.title`. `OptionBoolean.buttonPressed` only edits the pending
value; `ConfigScreen.save` is the only writer (`optionList.save()` then `configSpec.save()`,
then `undo()`). The jar's en_us categories are lightoverlay, chunkbounds, itemsearch,
rendersettings and searchoverlay.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains the screen model `ConfigScreen` (a draft beside the file's baseline, the
jar's three ported categories with their labels and row kinds, paging at six rows) and
`apply_setting` (the one parse/clamp match now shared by the file reader and the screen, so a
screen edit clamps exactly like a file line). `support.rs` is the glue: `/moreoverlays config`
opens the mod's own screen (`mod_screen_open`), real `Widgets` (buttons for booleans, text
fields for numbers and colours), Undo/Reset/Save/Back, and Save writes the file through
`host.config_files()` so the live-reload poll prints the `config loaded` line.

- **Red first** (run **50585936834**): fmt EXIT:0, **78 passed; 11 failed**, `EXIT:101` —
  exactly the new tests (`a_colour_row_reads_hex_and_decimal`,
  `a_boolean_row_toggles_between_its_two_values`, `a_number_clamps_to_the_jar_range`,
  `a_long_category_pages_and_the_page_clamps`, `every_row_round_trips_through_its_text`,
  `reset_restores_the_jar_defaults`, `save_makes_the_draft_the_new_baseline`,
  `the_category_buttons_walk_all_three_and_wrap`, `the_config_screen_title_is_the_jars`,
  `toggling_changes_only_the_draft_not_the_baseline`, `undo_restores_the_baseline`).
  The e2e job was skipped by the `needs: ladder` gate.
- Intermediate ladder reds (recorded): **50587563901** (`fmt --check` only, four diffs on this
  slice's own imports and two call layouts), **50588408548** (clippy `unused_imports`:
  `RegisterClientCommandsEvent` in support.rs; the type is now used by
  `declare_client_commands(event)`), **50588751675** (clippy `manual_clamp` on the panel width,
  replaced with `.clamp(160.0, PANEL_MAX_WIDTH)`).
- **Green** (run **50589921200**): fmt EXIT:0, **89 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50589921200, default + inverted SELFTEST, SHOT_GATE=PASS frames=96)

Default leg **PASS + EXIT:0**:

- `ctl chat "/moreoverlays config"` → `ctl screen` `{"screen":"mod","buttons":10}`;
- the category `>` click reaches Chunk Boundaries; the `Show Mid Point: true` button click
  edits the draft;
- `Save` writes `chunkbounds.middle=false` to `config/moreoverlays/config.cfg`;
- the parsed readback follows: `moreoverlays: config loaded … chunkbounds.middle=false …`;
- Escape → `{"screen":"playing"}`.

Inverted **SELFTEST FAIL + EXIT:1**, **114 inverted assertions rejected** (112 before this
slice), including `selftest-cfgscreen: the toggle wrote chunkbounds.middle=false (selftest
rejects the real write)` and `selftest-cfgscreen config log (selftest): expected
chunkbounds.middle=false to be absent, got …`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `/moreoverlays config` opens the screen | tested | e2e `ctl screen` `{"screen":"mod"}` + 4 read-open frames |
| the jar's title and three ported category pages | tested | unit `the_config_screen_lists_the_three_ported_jar_categories`, `the_config_screen_title_is_the_jars`, `the_category_buttons_walk_all_three_and_wrap`; frames show "More Overlays Updated Settings" and "< Chunk Boundaries" |
| boolean toggle (`OptionBoolean`) | tested | unit `a_boolean_row_toggles_between_its_two_values`, `the_middle_row_is_the_boolean_of_the_chunk_bounds_page`; e2e Show Mid Point click |
| Save is the only writer (`ConfigScreen.save`) | tested | unit `toggling_changes_only_the_draft_not_the_baseline`, `save_makes_the_draft_the_new_baseline`; e2e the file after toggle+save |
| Undo / Reset | tested | unit `undo_restores_the_baseline`, `reset_restores_the_jar_defaults` |
| number and colour fields (`OptionGeneric`/`OptionColor`) | tested | unit `every_row_round_trips_through_its_text`, `a_number_clamps_to_the_jar_range`, `a_colour_row_reads_hex_and_decimal`, `an_unreadable_number_keeps_the_previous_value`; frames show the fields |
| paging a long category | tested | unit `a_long_category_pages_and_the_page_clamps`; frames page "1/2" vs "1/1" |
| itemsearch/searchoverlay categories | not ported | the JEI item-search family: no JEI in Horizon |

### Gaps

- The pin's mod screen has no title in `ctl screen`'s reply (it reports `screen: "mod"`): the
  jar's title is drawn and asserted from the port's parsed `config screen opened title=…` line
  and the read-open frame, not from the game's screen reply.
- The row set is the jar's three ported categories; the two JEI-only categories are absent
  because the item-search family is not ported.
- The jar's scroll bar is replaced by the page buttons; the e2e clicks widgets through
  `ctl click` by widget id, the same window-event path a mouse click takes.
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid
  half is not separately observable; the placement gate keeps its approximation; the line
  width's jar range is capped at 16 px; the flattened line model keeps one line per boundary.

### Package

`moreoverlays.hmod`, **55,063 B**, sha256
**`2440c34a69bac9ac0e43e881385594e20c1f12111e622199ea575ea8a296ec72`**, two in-workflow
builds `BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for`
(EXIT:0), deployed by `gh-slice.sh mirror` from `hmod-package-50589921200`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 4 frame(s), sha256 2587d8b1b24c cfgscreen-open, b8042e677166 cfgscreen-chunkbounds, 6db5dc693147 selftest-cfgscreen-open, 2f2b4099641f selftest-cfgscreen-chunkbounds, verdict recorded, PNGs deleted

Verdicts: `cfgscreen-open` shows the mod's own screen titled "More Overlays Updated Settings" over the world, the "< Light Overlay" category row with page "1/2" and the ^/v/> buttons, six rows of fields and toggle buttons, the "saved" status and Undo Changes / Reset Settings / Save / Back; `cfgscreen-chunkbounds` shows "< Chunk Boundaries", page "1/1", the Edge Radius field and the "Show Mid Point: true" toggle the e2e clicks before Save; the SELFTEST mirrors repeat the same real scenes and their inverted assertions were rejected. Every image agrees with the parsed counts and the parsed `config screen` readbacks. Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50589921200/` (`shots-manifest.txt`) plus `verdict-visual-50589921200.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the light overlay's on/off flag and its cross/number choice (`KeyBindings` F7 + `Config.render_spawnNumbers`; the jar's `enabled` boolean and its `spawn_numbers` setting). **Gap line:** the F7 coverage row and the Slice 16 gaps: the port's F7 cycles OFF → CROSS → NUMBER, while the jar's F7 toggles one `enabled` flag and the config's `spawn_numbers` decides which renderer draws. **Why it fits the tier:** `client` render logic already ported; this is a behaviour correction of the same two hooks (`input_key`, `render_level_stage`) with no new surface. **In-game assertion that would prove it:** with `rendersettings.spawn_numbers=true` in the file, one F7 press draws green number pixels and no red cross (parsed `Light Overlay: NUMBER`), while with `false` the same press draws red crosses (`Light Overlay: CROSS`), and a second press turns both off (`Light Overlay: OFF`); `SELFTEST=1` inverts each count pair. The `simpleCheck` type distinction stays `blocked(no-entity-type-dimensions)` until a per-entity-type spawn read exists.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays `not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`; `shouldCheck` is client-always-true; the headroom-liquid half is not separately observable; the placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px; the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries no title.

## Slice 17 — the F7 flag and the renderer choice (0.1.15, pin 7ec3f5b, hosted)

Appended record. Slices 1–16 are not redone. This section supersedes every earlier F7 row
("F7 cycle") and the `spawn_numbers` gap line of slice 16's `## Next slice`.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `47808327532cb4e93daf7c702f6f906c854b9d19`) carries `mods/moreoverlays.toml` with **0.1.14**
  as its newest record (PR **#3234** merged 2026-12-20T06:54:11Z) and
  `gh pr list --state open --search moreoverlays` returned `[]`, so the next unused version
  is **0.1.15**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 55,063 B sha256 `2440c34a…` manifest 0.1.14.
- Jar inventory unchanged (225,681 B uncompressed, 75 entries). The rule was re-derived
  first-hand with `javap -p -c` of the cached jar: `LightOverlayHandler` holds ONE
  `private static boolean enabled`; `setEnabled(boolean)` stores it, and
  `ClientRegistrationHandler` calls `setEnabled(!isEnabled())` on the F7 key;
  `reloadHandlerInternal()` picks `NumberOverlayRenderer` iff
  `Config.render_spawnNumbers.get()`, else `CrossOverlayRenderer`; its action bar says
  "Light Overlay Enabled"/"Disabled". `KeyBindings` binds the chunk key to GLFW 298 and
  the light key to GLFW 296.
- Pin surface: none new; `input_key` and `render_level_stage` are already used.

### Rule and TDD (hosted ladder logs)

The port had its own three-state cycle in `support.rs` (`LIGHT_MODE` 0/1/2 = off/cross/number,
with the number stop forcing the number renderer). `runtime.rs` now carries the jar's model:
`LightOverlay { Off, Cross, Number }` with `as_str`, and
`light_overlay(enabled, spawn_numbers)` = Off when disabled, else Number iff
`spawn_numbers`, else Cross. `support.rs` keeps one `AtomicBool LIGHT_ENABLED` (the jar's
`enabled`), F7 flips it and prints `Light Overlay: <state>` from the live config, and the
render hook draws with `light_config(cfg)` whose `numbers` field is the file's
`rendersettings.spawn_numbers` alone.

- **Red first** (run **50593939549**): fmt EXIT:0, **91 passed; 1 failed**, `EXIT:101` —
  exactly `runtime::tests::spawn_numbers_selects_the_renderer_not_the_key`
  (`left: Cross, right: Number`); the e2e job was skipped by the `needs: ladder` gate.
- **Green** (run **50594760868**): **92 passed / 0 failed**, fmt EXIT:0, clippy
  `-D warnings` EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50594760868, default + inverted SELFTEST, SHOT_GATE=PASS frames=98)

Default leg **PASS + EXIT:0**, the light phases on the sealed dark room, parsed readback beside
each frame:

- `light-cross-dark`: red **2309**, green 0, parsed `Light Overlay: CROSS` (the file's
  `spawn_numbers=false`);
- `light-off-dark`: red **0**, green 0, parsed `Light Overlay: OFF` (second press);
- `light-number-lit` (glowstone in the ceiling, file rewritten to `spawn_numbers=true`): red
  **0**, green **2368**, parsed `Light Overlay: NUMBER` (one press, same key);
- `light-off-lit`: red **0**, green 0, parsed `Light Overlay: OFF`.

Inverted **SELFTEST FAIL + EXIT:1**, **120 inverted assertions rejected** (114 before this
slice), including the light family's 8 pixel rejections
(`selftest-light-cross-dark red: … got 2309 >= 25`, `selftest-light-number-lit green: … got
2373 >= 25`, the zero pairs) and 4 mode-log rejections
(`light mode log (selftest): expected CROSS/NUMBER/OFF to be absent, got …`).

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| F7 toggles one `enabled` flag | tested | unit `light_overlay_is_off_until_the_key_enables_it`; e2e OFF↔CROSS↔OFF parsed readbacks |
| `spawn_numbers` selects the renderer | tested | unit `spawn_numbers_selects_the_renderer_not_the_key`; e2e same press CROSS red 2309 vs NUMBER green 2368 |
| parsed state names | tested | unit `the_light_readout_names_each_state`; e2e `check_light_mode` for CROSS/OFF/NUMBER/OFF |
| number renderer draws lit cells only | tested | e2e `light-number-lit` green 2368, red 0; SELFTEST rejects |

### Gaps

- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid
  half is not separately observable; the placement gate keeps its approximation; the line
  width's jar range is capped at 16 px; the flattened line model keeps one line per boundary;
  the mod screen's `ctl screen` reply carries no title.
- The jar's action bar message is "Light Overlay Enabled/Disabled"; the port's log readback
  also names the renderer, which is the parsed form the e2e asserts.

### Package

`moreoverlays.hmod`, **55,799 B**, sha256
**`1aedc1e71878e9041d43204a46e1fc6d84647f6dcf55cfb1fe1aa5c1c9fe0f35`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50594760868`.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 8 frame(s), sha256 59689642a9e4 light-cross-dark, 95367ea288ec light-off-dark, 2839e4a550db light-number-lit, 214f3ee5d477 light-off-lit, c4630a3153ed selftest-light-cross-dark, f837190b46f0 selftest-light-off-dark, 0620e42bb5fd selftest-light-number-lit, 0793889581f6 selftest-light-off-lit, verdict recorded, PNGs deleted

Verdicts: `light-cross-dark` shows a field of red diagonal crosses in the sealed dark room;
`light-off-dark` none at all; `light-number-lit` green seven-segment digits on the lit floor and
no red cross; `light-off-lit` the bright room with no overlay. The SELFTEST mirrors repeat the
same scenes and their inverted assertions were rejected. Every image agrees with its parsed
count (2309/0/2368/0). Recorded shot evidence:
`ports/_shared/evidence/moreoverlays/shots-50594760868/shots-manifest.txt` plus
`verdict-visual-50594760868.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the number renderer's mode colours (night yellow / always red numbers). **Gap line:**
slice 10 proved the cross colours for always and night, but a number's colour per spawn mode is
only unit-tested (`mode_color_in`); no in-game leg has drawn a night or always number. **Why it
fits the tier:** the same two hooks and config keys, no new surface. **In-game assertion that
would prove it:** with `light.saveLevel=8` and `rendersettings.spawn_numbers=true`, a cell at block
light 5 with sky 15 draws a yellow digit (parsed via the pixel classifier) and a cell at block
light 5 with sky 0 a red digit, while `saveLevel=1` makes both green (Safe); `SELFTEST=1` inverts
each count pair.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays
`not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`;
`shouldCheck` is client-always-true; the headroom-liquid half is not separately observable; the
placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px;
the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries
no title.

## Slice 18 — the number colours per spawn mode in game (0.1.15 stays, pin 7ec3f5b, hosted)

Appended record. Slices 1–17 are not redone. This section closes slice 17's `## Next slice`
(the number renderer's mode colours, proved as pixels instead of only by `mode_color_in`).

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `671e7a81df51f97991569d1f3c5f389fbd2231c8`) carries `mods/moreoverlays.toml` with **0.1.15**
  as its newest record and `gh pr list --state open --search moreoverlays` returned `[]`, so no
  version was cut: this is an evidence-only slice and the delivered package stays 0.1.15.
- Delivered package at gate: `moreoverlays.hmod` 55,799 B sha256 `1aedc1e7…` manifest 0.1.15.
- Jar inventory unchanged (225,681 B, 75 entries; 57 `at/ridgo8` classes). The rule was
  re-derived first-hand with `javap -p -c` of `NumberOverlayRenderer.renderOverlays`:
  `block >= saveLevel` → `0xFF000000 | render_spawnSafeColor`; else `sky >= saveLevel` →
  `… render_spawnNColor`; else `… render_spawnAColor`; the string drawn is the block light,
  skipped when `block == 0 && !scannerCache.contains(pos)`.
- Pin surface: none new; the render hook and config service are already used.

### What this slice is (evidence only)

The colour rule already shipped (`mode_color_in`, unit-tested) and only its in-game proof was
missing. `tools/` is not packed, so no package file changed: no version bump, and the workflow's
rebuild deployed the identical bytes (`BUILD_CMP=identical`, sha256 `1aedc1e7…`).

### Harness (tools/e2e.sh only)

`write_number_colour_config` writes number mode with an explicit `light.saveLevel`;
`read_number_colours` captures a frame and parses its red/green/yellow counts; `number_colour_leg`
runs four phases: the sealed room with a ceiling glowstone at saveLevel 15 (block light < 15 on
every lit cell, sky 0 → ALWAYS red), then saveLevel 1 (SAFE green); the open surface with a floor
glowstone at saveLevel 15 (sky 15 → NIGHT yellow), then saveLevel 1 (green). Each phase asserts
the F7 readback `Light Overlay: NUMBER` and a differential (the expected colour grows, the
replaced one falls), so the light block's own texture cannot carry an assertion.

### Red attempt (run 50599939331, branch `b12df43`)

Ladder **success**, e2e **failure**: `FAIL: number number always red: expected at least 25 overlay
pixels, got 0`. Read-open of the frame: no overlay pixels anywhere. The scan's veto line showed no
early-safe cells, so the magma block used as the light source had no stored light at the sampled
cells (its emission never reached the client light engine) and the number renderer skipped every
cell. Fixed in the harness only: glowstone (the source the earlier legs already prove) and save
levels 15/1 instead of 8/1.

### Green (run 50602570837, branch `77a3322`)

- ladder: `fmt` EXIT:0, `cargo test` **92 passed / 0 failed**, clippy `-D warnings` EXIT:0 (**0 warnings**).
- package: two in-workflow builds byte-identical (`BUILD_CMP=identical`), `cargo horizon-mod check`
  EXIT:0, `fits` EXIT:0 (`7ec3f5b  made for`), deployed `hmod-package-50602570837` 55,799 B sha256
  `1aedc1e71878e9041d43204a46e1fc6d84647f6dcf55cfb1fe1aa5c1c9fe0f35` (identical to the delivered bytes).
- default e2e **PASS** + `EXIT:0`, the new leg:
  `number-number-always` red **4548**, green 0 → `number-number-safe-dark` green **4357**, red 0;
  `number-number-night` yellow **11798**, green 0 → `number-number-safe-surface` green **9216**
  (the residual yellow 2555 is the glowstone texture).
- inverted **SELFTEST FAIL** + `EXIT:1`: **134 inverted assertions rejected** (120 before this slice).

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| number renderer · `render_spawnSafeColor` | tested | e2e `number-number-safe-dark` green 4357 (red 0), `number-number-safe-surface` green 9216; SELFTEST rejects |
| number renderer · `render_spawnNColor` | tested | e2e `number-number-night` yellow 11798, green 0; SELFTEST rejects |
| number renderer · `render_spawnAColor` | tested | e2e `number-number-always` red 4548, green 0; SELFTEST rejects |
| `getSpawnModeAt` light branch feeding the number colour | tested | saveLevel 15 → night/always, saveLevel 1 → safe on the same cells |

### Gaps

- The jar's number renderer iterates its own box (sturdy block below, not a full block, block
  light != 0 or a cached spawn cell) and does not run `checkCollision`/the placement gate, while
  the port draws numbers only for cells its spawn scanner accepted; a lit cell over liquid or
  under a ceiling can lose its number. Recorded, not this slice's family.
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid
  half is not separately observable; the placement gate keeps its approximation; the line
  width's jar range is capped at 16 px; the flattened line model keeps one line per boundary;
  the mod screen's `ctl screen` reply carries no title.

### Package

`moreoverlays.hmod` unchanged, **55,799 B**, sha256
**`1aedc1e71878e9041d43204a46e1fc6d84647f6dcf55cfb1fe1aa5c1c9fe0f35`**, manifest 0.1.15; the
hosted rebuild was byte-identical to the delivered archive.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 8 frame(s), sha256 958d366b70ae number-number-always, 72b28b2f1a86 number-number-safe-dark, 666c91eb0cb7 number-number-night, ccf6909dc0cb number-number-safe-surface, e4624847a6c2 selftest-number-number-always, 529231d83d77 selftest-number-number-safe-dark, fa1920e74283 selftest-number-number-night, 6a34477bf878 selftest-number-number-safe-surface, verdict recorded, PNGs deleted

Verdicts: `number-number-always` shows a field of red digits in the sealed room; `number-number-safe-dark` the same field in green; `number-number-night` yellow digits on the open surface with the glowstone visible; `number-number-safe-surface` the same field in green. The SELFTEST mirrors repeat the four scenes and their inverted assertions were rejected. Every image agrees with its parsed count (4548/4357/11798/9216). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50602570837/shots-manifest.txt` plus `verdict-visual-50602570837.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the number renderer's own cell set (the jar draws a number for any non-full cell with a
sturdy block below and block light != 0, or a block-0 cell the scanner cached, without running
`checkCollision` or the placement gate). **Gap line:** the Slice 18 gaps: the port draws numbers
only for cells its spawn scanner accepted, so a lit cell over liquid or under a ceiling loses its
number where the jar draws it. **Why it fits the tier:** same render hook, same config keys; the
scan keeps a few extra cells for number mode. **In-game assertion that would prove it:** on the
collision platform, hole A over a waterlogged bottom slab (the below-liquid veto) lit by a
headroom glowstone, `light.saveLevel=15` and `rendersettings.spawn_numbers=true`: the jar's rule
draws red digits at hole A (the port draws 0 today), while the dry hole B still draws; `SELFTEST=1`
inverts each count pair.

## Slice 19 — the number renderer's own cell set (0.1.16, pin 7ec3f5b, hosted)

Appended record. Slices 1–18 are not redone. This section closes slice 18's gap (the number
renderer iterates its own box and does not run `checkCollision`/the below tests/the placement
gate) and supersedes the matching gap lines.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carries
  `mods/moreoverlays.toml` with **0.1.15** as its newest record and
  `gh pr list --state open --search moreoverlays` returned `[]`, so the next unused version is
  **0.1.16**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 55,799 B sha256 `1aedc1e7…` manifest 0.1.15.
- Jar inventory unchanged (225,681 B, 75 entries). The rule was re-derived first-hand with
  `javap -p -c` of `NumberOverlayRenderer.renderOverlays`: its own triple loop `-hrange..hrange`
  (x and z, no behind clamp), `-downrange..uprange` (y); `below.isFaceSturdy(UP)` else skip;
  `isCollisionShapeFullBlock` else skip; block/sky light; `block == 0 && !cache.contains(pos)`
  else skip; colour per save level; `String.valueOf(block)` drawn. `LightScannerBase.update`
  builds the cache (mode != 0) inside its clamped box and clears it every update.
- Pin surface: `LevelRef::block_face_sturdy` (`host/levels.rs:581`) is **Side: server**, so it is
  not callable from a client render hook. The port reproduces `isFaceSturdy(UP, FULL)` from
  `Host::block_collision` (Side: both) with the pin's own face-shape semantics
  (`horizon-core/src/geometry/shape/face.rs`: sample just inside the boundary, XOR against the
  full face). Nothing is `blocked`.

### Brief/artefact conflicts, resolved in the artefact's favour (AGENTS.md)

- The brief's named scene (hole A over a **waterlogged bottom slab**) cannot prove this family:
  a bottom slab's upper face is empty (its shape stops at 0.5; the face sample at 0.9999999 finds
  nothing), so the jar's own `below.isFaceSturdy(UP)` test skips hole A too. The port's unit
  test pins that (a bottom slab is not sturdy; a top slab is). The in-game proof uses lit cells
  under full ceilings instead.
- The light pass's parsed veto tuple is not a stable readback in this scene: the pass restarts
  with the camera and its counters return to zero (measured in runs 50612161352/50618080633:
  `collide=1` then `collide=0` with the same blocks placed). The leg therefore asserts the
  number pass's own counters and the pixel differential; the cross renderer's headroom veto is
  already proven by the `collision-slab` leg.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `number_volume` (the unclamped hrange square), `is_sturdy_top` (exact union
coverage of the upper face from the collision boxes, via `rect_contains`), `number_cell` (the
jar's three tests) and `plan_numbers` (the digit planner, moved out of `plan_light`, which is now
the cross planner only). `support.rs` keeps the Scan's `cached` list (the jar's `overlayCache`,
mode != Safe, rebuilt at each completed pass, sorted for a binary search) and adds a budgeted
`NumberScan` over the unclamped box that prints `number scan … cells=` on restart and
`number pass cells= drawn= glyphs= zero=` when its counts change.

- **Red first** (run **50609555368**): fmt EXIT:0, **92 passed; 5 failed**, `EXIT:101` -
  exactly `top_face_is_sturdy_only_when_it_covers_the_whole_face`,
  `number_volume_is_the_unclamped_hrange_box`,
  `number_cell_follows_the_number_renderers_own_tests`,
  `number_planner_draws_a_cached_dark_cells_zero` and
  `number_planner_draws_the_digit_in_the_spawn_colour`. The e2e job was skipped by the
  `needs: ladder` gate. Three earlier fmt-only reds are recorded: 50607644839, 50608510496 and
  50611135003 (hand-written wrapping; fixed by hand, no code change).
- Intermediate e2e reds (recorded): **50612161352** (ladder green; e2e red at `number-ceiling
  veto log`, the first version of the leg), **50615327386** (e2e red at `light mode log:
  expected NUMBER, got CROSS` - the F7 press ran before the live-reload poll adopted the new
  file; fixed with a settle wait), **50618080633** (e2e red at the veto pattern - one ceiling
  block overlapped the player's own AABB, pushed them and restarted the pass; ceilings moved two
  blocks clear and the veto-counter assertion dropped for the reason above).
- **Green** (run **50621409728**): fmt EXIT:0, **98 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50621409728, default + inverted SELFTEST, SHOT_GATE=PASS frames=110)

Default leg **PASS + EXIT:0**, the new leg on the sealed-room floor:

- box: flat view, hrange 6 → parsed `light scan … north=5 … cells=156` (scanner clamped) and
  `number scan west=6 east=6 north=6 south=6 … cells=169` (number renderer unclamped);
- zero rule: hrange 4, saveLevel 15 → parsed `number pass … zero=79`, frame red **2939**
  (cached dark cells draw their `0`);
- no-veto rule: four ceiling glowstones → parsed `glyphs=158` (from 79), frame red **3953**
  (from 2939): the number renderer draws lit cells the scanner vetoes.

Inverted **SELFTEST FAIL + EXIT:1**, **141 inverted assertions rejected** (134 before this
slice), including `selftest-numbercell-zero red: … got 2939 >= 25`,
`selftest-numbercell-number-ceiling glyphs (selftest): … got 158 > 79` and
`selftest-numbercell-number-ceiling red (selftest): … got 3953 > 2939`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| number renderer · its own box (full hrange, no behind clamp) | tested | unit `number_volume_is_the_unclamped_hrange_box`; e2e `number scan … cells=169` vs `light scan … cells=156` |
| number renderer · sturdy block below | tested | unit `is_sturdy_top…` (bottom slab false, top slab true, split halves true, L-shape false) + `number_cell…`; in game the floor cells draw |
| number renderer · non-full cell | tested | unit `number_cell…` (a full cell is refused) |
| number renderer · block light != 0 or scanner-cached | tested | unit `number_cell…`, `number_planner_draws_a_cached_dark_cells_zero`; e2e `zero=79` + red 2939 |
| number renderer · no `checkCollision`/below/placement veto | tested | unit `number_cell…`; e2e glyphs 79 → 158 under ceilings, red 2939 → 3953; SELFTEST rejects |

### Gaps

- The number box uses the same camera-derived origin as the scanner (the feet cell is the eye's
  floored y minus one); a pose whose eye height crosses a block boundary can be off by one,
  exactly as the recorded scan approximation.
- `is_sturdy_top` reads the client collision shape; a dynamic support shape (a moving piston)
  is not consulted, because the pin's own `block_face_sturdy` is server-only.
- The number pass is budgeted (512 cells per frame) like the scan, so a large box fills in over
  frames; the jar iterates the whole box every frame.
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid
  half is not separately observable; the placement gate keeps its approximation; the line
  width's jar range is capped at 16 px; the flattened line model keeps one line per boundary;
  the mod screen's `ctl screen` reply carries no title.

### Package

`moreoverlays.hmod`, **59,227 B**, sha256
**`2a1e160659acefdde982d766e35aec47cb90bba6cb299c03c9babf3a6b1130aa`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50621409728`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 4 frame(s), sha256 48e5735a7ad2 numbercell-zero, 8a962182ae39 numbercell-ceiling, d845d0e26f35 selftest-numbercell-zero, cbfc6c0b1844 selftest-numbercell-ceiling, verdict recorded, PNGs deleted

Verdicts: `numbercell-zero` shows the dark room floor covered by a grid of red seven-segment `0`
glyphs; `numbercell-ceiling` the same floor lit by the four ceiling glowstones with red
multi-digit numbers around them; the SELFTEST mirrors repeat the two scenes and their inverted
assertions were rejected. Every image agrees with its parsed count (2939/3953 red). Recorded shot
evidence: `ports/_shared/evidence/moreoverlays/shots-50621409728/shots-manifest.txt` plus
`verdict-visual-50621409728.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the jar's action-bar messages for the two toggles (`ChunkBoundsRenderer` /
`LightOverlayHandler` announce "Chunk Border Overlay: <MODE>" and "Light Overlay
Enabled/Disabled"). **Gap line:** slice 1's "No action bar on a client hook" and slice 17's
"The jar's action bar message is … the port's log readback". **Why it fits the tier:** the pin
now stamps `ClientHost::show_action_bar` (`host/client_view.rs`, Side: client, WorldOnly); the
same two key hooks and no new surface. **In-game assertion that would prove it:** pressing F9
once shows "Chunk Border Overlay: CORNERS" in the HUD frame (read-open screenshot of the action
bar region) beside the parsed log line, and F7 shows "Light Overlay Enabled" then "Disabled";
`SELFTEST=1` inverts each pixel/log assertion.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays
`not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`;
`shouldCheck` is client-always-true; the headroom-liquid half is not separately observable; the
placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px;
the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries
no title; the number box shares the scanner's camera-derived origin.

## Slice 20 — the action-bar messages of the two toggles (0.1.17, pin 7ec3f5b, hosted)

Appended record. Slices 1–19 are not redone. This section closes slice 1's "No action bar on a
client hook" and slice 17's "The jar's action bar message is … the port's log readback".

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `a8d0af3e42047e268660f8721b996f5bffdbc24f`) carries `mods/moreoverlays.toml` with **0.1.16**
  as its newest record (sha256 `2a1e1606…`, the delivered bytes) and
  `gh pr list -R horizon-rust/horizon-mods --state open --search moreoverlays` returned `[]`,
  so the next unused version is **0.1.17**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 59,227 B sha256 `2a1e1606…` manifest 0.1.16.
- Jar inventory unchanged (225,681 B, 75 entries). The rule was re-derived first-hand with
  `javap -p -c/-v` of the cached jar:
  - `ChunkBoundsHandler.toggleMode` concatenates `String.valueOf(ChatFormatting.RED)` and the
    mode's `name()` onto `"Chunk Border Overlay: "` (BootstrapMethods recipe
    `\u0001Chunk Border Overlay: \u0001`) and calls
    `LocalPlayer.displayClientMessage(component, true)` (true = the action bar);
  - `LightOverlayHandler.setEnabled(boolean)` announces `\u0001Light Overlay Enabled` /
    `\u0001Light Overlay Disabled` with `ChatFormatting.YELLOW`, the same display call;
  - `ChatFormatting.toString()` is the legacy code, so the jar's prefixes are red and yellow.
- Pin surface: `ClientHost::show_action_bar` (`host/client_view.rs:37`, Side: client,
  `#[access(WorldOnly)]`: "replacing the previous overlay message and restarting its normal
  60-tick lifetime. Available while playing, including from local key callbacks on a remote
  server"); `input_key` fires in the World phase, where `access_allowed` admits every operation
  (`world/phase.rs:413-417`). Nothing is `blocked`.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `chunk_action_bar(mode)` (`"Chunk Border Overlay: <MODE>"`) and
`light_action_bar(enabled)` (`"Light Overlay Enabled"`/`"Light Overlay Disabled"`);
`support.rs` gains `announce(host, line, colour)`, which styles the `Text`
(`text.style.color`), calls `host.show_action_bar(text)` and logs a refusal. Both key hooks call
it; the light hook now takes `&mut dyn ClientHost` because the host write is `&mut self`.

- **Red first** (run **50629005996**): fmt EXIT:0, **98 passed; 2 failed**, `EXIT:101` - exactly
  `the_chunk_action_bar_names_the_mode_the_jar_announces` (`left: "CORNERS", right: "Chunk Border
  Overlay: CORNERS"`) and `the_light_action_bar_is_the_jars_enabled_or_disabled`
  (`left: "Light Overlay: ON", right: "Light Overlay Enabled"`); the e2e job was skipped by the
  `needs: ladder` gate.
- Intermediate reds (recorded): **50630560779** (`fmt --check` only, on the new tests'
  `assert_eq!` wrapping), **50631055890** (clippy `unused_imports`: `ClientViewClientHost`;
  `show_action_bar` resolves through `ClientHost` without it), **50631485053** (e2e red at the
  leg's own log check: `check_light_bar` compared the parsed line against `Enabled` instead of
  `Light Overlay Enabled`; both pixel differentials had already passed, red 3105 / yellow 2151).
- **Green** (run **50635381986**): fmt EXIT:0, **100 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50635381986, default + inverted SELFTEST, SHOT_GATE=PASS frames=122)

Default leg **PASS + EXIT:0**, the new `action_bar_leg` in the sealed lit room; each frame pair is
"message shown" vs the same scene 70 ticks later (after the jar's 60-tick lifetime), so static
world and HUD pixels cancel and the delta is the text's own coloured pixels:

- F9 once: `chunkbar chunk action bar: red 3105 more than the expired frame (0 static)`, parsed
  `Chunk Border Overlay: CORNERS`;
- F7 once: `chunkbar light action bar: yellow 2151 more than the expired frame (0 static)`,
  parsed `Light Overlay Enabled`;
- F7 again: `chunkbar light off action bar: yellow 2223 more than the expired frame`, parsed
  `Light Overlay Disabled`.

Inverted **SELFTEST FAIL + EXIT:1**, **147 inverted assertions rejected** (141 before this
slice), including `chunk action-bar log (selftest): expected CORNERS to be absent` and the three
inverted deltas.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| F9 action bar · `Chunk Border Overlay: <MODE>` (red) | tested | pixel differential red 3105 over the expired frame + parsed mode `CORNERS`; SELFTEST rejects both |
| F7 action bar · `Light Overlay Enabled`/`Disabled` (yellow) | tested | pixel differentials yellow 2151 / 2223 + both parsed lines; SELFTEST rejects all |

### Gaps

- The jar sends a legacy-formatted component (`§c`/`§e` prefix); the port sets the component
  colour to the matching hex (`#FF5555` red, `#FFFF55` yellow) with plain literal text. The
  visible words and colours are the same; the legacy prefix is not carried.
- The action bar is HUD: it needs a renderer, so it is proved under `--offscreen` and does not
  draw under `--headless`.
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid
  half is not separately observable; the placement gate keeps its approximation; the line
  width's jar range is capped at 16 px; the flattened line model keeps one line per boundary;
  the mod screen's `ctl screen` reply carries no title; the number box shares the scanner's
  camera-derived origin.

### Package

`moreoverlays.hmod`, **60,347 B**, sha256
**`652b82466c328caa721e72236172d9383643a26110f2a7abbc191796532eb492`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50635381986`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 12 frame(s), sha256 7ee45aa68582 chunkbar-chunk-shown, b3870746854e chunkbar-chunk-expired, b11dbe50ebba chunkbar-light-shown, 669242a0b2f7 chunkbar-light-expired, cea2fe2ad956 chunkbar-light-off-shown, e36d4ae482d1 chunkbar-light-off-expired, f26eeb550d93 selftest-chunkbar-chunk-shown, 096345998eb7 selftest-chunkbar-chunk-expired, e97db193cdd7 selftest-chunkbar-light-shown, 9868a6beb374 selftest-chunkbar-light-expired, 60a08c08ea14 selftest-chunkbar-light-off-shown, a9225efe9668 selftest-chunkbar-light-off-expired, verdict recorded, PNGs deleted

Verdicts: `chunkbar-chunk-shown` shows the red "Chunk Border Overlay: CORNERS" above the hotbar
over the CORNERS lattice, `chunkbar-chunk-expired` the same scene without it; `chunkbar-light-shown`
the yellow "Light Overlay Enabled" with the green number field, `chunkbar-light-expired` the
numbers alone; `chunkbar-light-off-shown` the yellow "Light Overlay Disabled" with no numbers,
`chunkbar-light-off-expired` neither. The six SELFTEST mirrors repeat the same real scenes (the
mod is not inverted, only the assertions are) and every image agrees with its parsed delta
(3105/2151/2223). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50635381986/`
(`shots-manifest.txt`) plus `verdict-visual-50635381986.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the scan's update cadence (`LightOverlayHandler` throttles `LightScannerBase.update`
to every `Math.max(1, Config.light_UpdateIntervalFrames.get())` client ticks, read from the
bytecode; the port currently uses that key only for the config file stat poll). **Gap line:** slice
11's "`update_interval_frames` is read" rows and the port's `should_stat` use. **Why it fits the
tier:** same render/tick hooks and config keys, no new surface. **In-game assertion that would
prove it:** in the sealed room with the light overlay on and `light.update_interval_frames=1`,
`ctl setblock 8 56 8 minecraft:glowstone`, `ctl wait 6`, capture: the parsed
`moreoverlays: light pass … safe=` count has risen from its pre-placement value; rewrite the file to
`=20`, reset with `ctl setblock 8 56 8 minecraft:air`, `ctl wait 40`, place the glowstone again,
`ctl wait 6`: the parsed `safe=` is unchanged; `ctl wait 120` then converges both; `SELFTEST=1`
inverts each count pair.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays
`not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`;
`shouldCheck` is client-always-true; the headroom-liquid half is not separately observable; the
placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px;
the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries
no title; the number box shares the scanner's camera-derived origin.

## Slice 21 — the scan's update cadence (0.1.18, pin 7ec3f5b, hosted)

Appended record. Slices 1–20 are not redone. This section closes slice 20's `## Next slice` (the
scan's update cadence) and supersedes slice 11's framing of `update_interval_frames` as a poll-only key.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `979adc04e1155a691adda5222dc3d5089ecac2be`) carries `mods/moreoverlays.toml` with **0.1.17**
  as its newest record and `gh pr list --state open --search moreoverlays` returned `[]`, so the
  next unused version is **0.1.18**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 60,347 B sha256 `652b8246…eb492` manifest 0.1.17.
- Jar inventory unchanged (225,681 B, 75 entries). The rule was re-derived first-hand with
  `javap -p -c` of `LightOverlayHandler.onClientTick`: `clientTickCounter += 1` while the overlay
  is enabled, a level and player exist and no pause screen is open; `interval =
  Math.max(1, Config.light_UpdateIntervalFrames)`; `scanner.update(player)` runs when the player's
  block position changed, `Math.abs(yaw - lastYaw) > 15.0` (or a NaN last yaw), or
  `clientTickCounter % interval == 0`; the block position and yaw are stored after each update.
  `setEnabled(true)` runs one update at once and sets the counter to 0; `setEnabled(false)` clears
  the scanner.
- Pin surface: none new; `client_tick_post`, `render_level_stage`, `is_paused` and the config
  service are already used.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `scan_due(counter, interval, moved, yaw_changed)` (the jar's condition with
`max(1, interval)`, and "no tick has run" never due) and `yaw_turned(last, current)` (an absolute
turn wider than `YAW_UPDATE_DEGREES = 15`; a NaN last yaw is the first sighting and turns).
`support.rs` keeps the jar's counter in `LIGHT_TICKS` (reset, with one pass owed, by the F7 enable),
sets `LIGHT_PENDING` on each cadence tick in `client_tick_post` (a paused client does not tick it,
the jar's pause-screen check), and the render hook runs one budgeted pass per owed update
(`Scan::updating`), still restarting on a moved/turned camera or a config reload. `printed` is now
`Option`, cleared at every restart, so the first completed pass after one always prints a fresh
readback.

- **Red first** (run **50645637005**): fmt EXIT:0, **100 passed; 4 failed**, `EXIT:101` — exactly
  `scan_updates_every_interval_ticks`, `scan_interval_is_clamped_to_one`,
  `scan_updates_at_once_when_the_player_moved_or_turned` and
  `yaw_turns_are_measured_against_the_jars_fifteen_degrees`; the e2e job was skipped by the
  `needs: ladder` gate.
- Intermediate e2e reds (recorded): **50647026657** and **50649852092**, both
  `cadence interval=200 safe unchanged: expected 63 == 0`. Root cause read from the added probes:
  the ceiling cell was cleared to air, the room sits under a water body, the water poured in and
  pushed the player (`pos` 8,8 → 5.5,5.9 with liquid counts rising). The harness now seals that
  cell with stone. (The first run also showed the 6-tick window is shorter than a frame under
  llvmpipe, so the unchanged window is 30 ticks at interval 200.)
- **Green** (run **50653750857**): fmt EXIT:0, **104 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50653750857, default + inverted SELFTEST, SHOT_GATE=PASS frames=128)

Default leg **PASS + EXIT:0**, the new cadence leg in the sealed room, the parsed
`light pass … safe=` readback beside each frame:

- interval=1: baseline safe **0** → **79** after the ceiling glowstone (a bounded wait; a frame is
  about a second under llvmpipe);
- interval=200: baseline **0**, 30 ticks after the same placement still **0** (no due tick), then
  converged **79** (equal to the interval-1 value);
- the player stayed at `[8,51,8]` in every probe (the origin/yaw readback on the scan line).

Inverted **SELFTEST FAIL + EXIT:1**, **152 inverted assertions rejected** (147 before this slice),
including this leg's five: `selftest-cadence interval=1 baseline: expected overlay pixels in the
inverted run, got 0`, `selftest-cadence interval=1 safe rose (selftest): expected the inverted run
to stay flat, got 79 > 0`, `selftest-cadence interval=200 safe unchanged (selftest): expected the
values to differ, got 0 == 0`, `selftest-cadence interval=200 converged (selftest): expected the
inverted run to stay flat, got 79 > 0` and `selftest-cadence converged to the interval-1 value
(selftest): expected the values to differ, got 79 == 79`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| update cadence · `clientTickCounter % max(1, update_interval_frames)` | tested | unit `scan_updates_every_interval_ticks`, `scan_interval_is_clamped_to_one`; e2e interval=1 rose vs interval=200 unchanged then converged; SELFTEST rejects |
| forced update · block move / yaw turn wider than 15° | tested | unit `scan_updates_at_once_when_the_player_moved_or_turned`, `yaw_turns_are_measured_against_the_jars_fifteen_degrees`; in game a moved camera still restarts the pass (origin/yaw on the scan line) |
| counter reset + immediate update on enable | tested | e2e F7 off/on before each half; the first pass after enable is the baseline readback |

### Gaps

- The pause gate is `ClientHost::is_paused` (the applied pause state), close to the jar's
  `screen == null || !screen.isPauseScreen()` but not identical.
- The cadence leg's PASS message still says "waited at 20" while the leg uses interval 200
  (wording only; the assertion lines name the real values).
- The file poll keeps its own existing use of the same key (a separate counter), so with a large
  interval a config edit is adopted only at the next poll.
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; `shouldCheck` client-always-true; the headroom-liquid
  half is not separately observable; the placement gate keeps its approximation; the line
  width's jar range is capped at 16 px; the flattened line model keeps one line per boundary;
  the mod screen's `ctl screen` reply carries no title; the number box shares the scanner's
  camera-derived origin.

### Package

`moreoverlays.hmod`, **62,356 B**, sha256
**`c737337aa719207a41e6db6b469d8f87ef05a8b85135cbca8e17600389d7122a`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50653750857`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 6 frame(s), sha256 1067cb2caa93 cadence-interval1, c47675cac343 cadence-interval200-baseline, 7e171a9a82ba cadence-interval200, f724b40d94c9 selftest-cadence-interval1, 3a6667167297 selftest-cadence-interval200-baseline, 6e999ae5f027 selftest-cadence-interval200, verdict recorded, PNGs deleted

Verdicts: `cadence-interval1` shows the lit sealed room with no red crosses (safe=79);
`cadence-interval200-baseline` the dark room with a field of red crosses and "Light Overlay
Enabled" (safe=0); `cadence-interval200` the lit room again (safe=79). The SELFTEST mirrors repeat
the same real scenes and their inverted assertions were rejected. Every image agrees with its
parsed count (79/0/79). Recorded shot evidence:
`ports/_shared/evidence/moreoverlays/shots-50653750857/shots-manifest.txt` plus
`verdict-visual-50653750857.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the jar's spawn-list gate (`shouldCheck(ignoreSpawnList)` and `simpleCheck`'s
entity-type distinction, both fed by the biome's monster spawners). **Gap line:** the
`shouldCheck client-always-true` and `simpleCheck blocked(no-entity-type-dimensions)` rows.
**Why it fits the tier:** same scan/render hooks; the pin now stamps `LevelRef::biome` /
`Host::level_client_biome` and `Host::level_biome_spawners` (`host/levels.rs`, Side: both,
`#[access(WorldOnly)]`), so the client can read the biome's own spawn list where the jar does.
**In-game assertion that would prove it:** in a cell of the spawn biome with
`light.ignoreSpawnList=false`, the parsed `moreoverlays: biome=<id> monsters=<n>` readback names
the biome and a non-zero monster count and the cell draws its cross; teleported to a
monster-free biome cell (or with `ignoreSpawnList=true`) the same cell draws none, and
`simpleCheck=true` refuses a cell whose entity-type list is empty while the default keeps it;
`SELFTEST=1` inverts each count pair. Gate first: grep the pin for the two reads; if the biome read
is absent at the cell, record `blocked(<symbol>)` instead.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays
`not ported` (no JEI in Horizon); the headroom-liquid half is not separately observable; the
placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px;
the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries
no title; the number box shares the scanner's camera-derived origin; the pause gate is
`is_paused`, not the jar's pause-screen test.

## Slice 22 — the spawn-list gate (0.1.19, pin 7ec3f5b, hosted)

Appended record. Slices 1–21 are not redone. This section closes the
`shouldCheck client-always-true` row as tested and keeps
`simpleCheck blocked(no-entity-type-dimensions)` with the exact pin symbols.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` ->
  **exit 6** ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods`
  `main` (head `0410e66f222a5a4e75afe2178fbaa0fd86360ab6`) carries
  `mods/moreoverlays.toml` with **0.1.18** as its newest record and
  `gh pr list --state open --search moreoverlays` returned `[]`, so the next
  unused version is **0.1.19**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 62,356 B sha256 `c737337a…`
  manifest 0.1.18.
- Jar inventory unchanged (225,681 B, 75 entries).
- Pin surface, grepped at `ports/_shared/pins/horizon-7ec3f5b`:
  `Host::level_client_biome` (`host/levels.rs:175`, Side: client, WorldOnly) and
  `Host::level_biome_spawners` (`:182`, Side: both, WorldOnly), with
  `BiomeSpawners`/`SpawnEntry` in `world/biome.rs`. Gate **PASS**.
  `entity_type_classification` (`host/entities.rs:180`) and
  `entity_type_key_id` (`host/keys.rs:130`) are `EntitiesBackend`/`KeysBackend`
  methods, not `Host`, so the jar's `typesToCheck` list is not readable from a
  mod; `SpawnPlacementType.isSpawnPositionOk` has no host read either.

### Upstream rule (the jar's bytecode, read with javap)

- `LightScannerBase.shouldCheck`: `Level.isClientSide` -> true;
  `light_IgnoreSpawnList` -> true; else the biome's
  `MobSpawnSettings.getCreatureProbability() > 0 && !getMobs(MONSTER).isEmpty()`.
- `LightScannerVanilla.<init>`: `typesToCheck` = every built-in entity type with
  `canSummon() && getCategory() == MONSTER`.
- `LightScannerVanilla.getSpawnModeAt` placement gate: the default branch tries
  `SpawnPlacementTypes.ON_GROUND.isSpawnPositionOk(level, pos, type)` for every
  type in `typesToCheck`; `light.simpleCheck` tries the zombie alone.
- **Brief/artefact conflict, resolved in the artefact's favour (AGENTS.md):**
  the brief expects `ignoreSpawnList=true` (or a monster-free biome cell) to
  draw none. On a client the jar returns true *before* reading the setting or
  the biome, so the client always draws. The brief's "simpleCheck=true refuses
  an empty list while the default keeps it" is also inverted: the default
  refuses an empty list, simple keeps a zombie-passing cell.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `monster_entries` (the MONSTER category's entry sum),
`biome_has_monsters` and `spawn_list_readback`. `support.rs` reads the gate at
every scan restart (`read_spawn_gate`: `LevelRef::client_biome`, then
`LevelRef::biome_spawners`), prints the parsed
`moreoverlays: biome=<id> monsters=<n> shouldCheck=<bool>` line, and gates the
pass on `should_check(cfg.ignore_spawn_list, true, monsters > 0)`; a refused
pass clears the jar's cache and draws nothing. `tools/e2e.sh` gains
`spawn_gate_leg` (three phases: default, ignoreSpawnList=true,
simpleCheck=true) with `check_gate_field`/`check_scan_setting`, in the default
and SELFTEST sequences.

- **Red first** (run **50660558673**): fmt EXIT:0, **104 passed; 3 failed**,
  `EXIT:101` - exactly `monster_entries_counts_only_the_monster_category`,
  `biome_has_monsters_is_the_non_empty_monster_list` and
  `spawn_list_readback_names_every_gate_field`; the e2e job was skipped by the
  `needs: ladder` gate.
- Intermediate reds (recorded): **50662756253** (`fmt --check` only: the
  readback literal and the import order), **50664899919** (compile error
  `E0599`: `entity_type_classification`/`entity_type_key_id` are backend-only,
  so the readback was narrowed to the jar's `shouldCheck` inputs and the
  `monsterTypes` field dropped), **50666239811** (`fmt --check` only: one
  `println!` layout).
- **Green** (run **50667190584**): **107 passed / 0 failed**, fmt EXIT:0,
  clippy `-D warnings` EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50667190584, default + inverted SELFTEST, SHOT_GATE=PASS frames=134)

Default leg **PASS + EXIT:0**, the spawn-list phases in the sealed dark room,
the parsed readback beside each frame (red **3233** in all three):

- default file: `moreoverlays: biome=minecraft:plains monsters=9 shouldCheck=true`;
- `light.ignoreSpawnList=true`: the same readback; the cross count is unchanged,
  which is the jar's client early return (the brief expected none);
- `light.simpleCheck=true`: the same readback; the placement distinction is not
  observable, recorded below.

Inverted **SELFTEST FAIL + EXIT:1**, **163 inverted assertions rejected** (152
before this slice), including `selftest-spawngate client always true (selftest):
expected shouldCheck=true to be absent, got …`, `biome named`, `monsters read`,
the three `scan settings log (selftest)` rejections and the three
`selftest-spawngate-* red` pixel rejections.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `shouldCheck` · client early true, biome readback | tested | e2e three phases: `biome=minecraft:plains monsters=9 shouldCheck=true` with `ignoreSpawnList` either way, red 3233 each; SELFTEST rejects |
| `shouldCheck` · server path (`ignoreSpawnList \|\| creatureProbability > 0 && monster list`) | unit-tested only | unit `should_check_follows_the_jars_client_and_spawn_list_branches`; the manifest is `side = "client"`, so that path is unreachable in game |
| biome MONSTER list feed (`level_biome_spawners`) | tested | e2e parsed `monsters=9`; unit `monster_entries_counts_only_the_monster_category`, `biome_has_monsters_is_the_non_empty_monster_list` |
| `simpleCheck` · per-entity-type `ON_GROUND` placement | blocked(no-entity-type-dimensions) | no host read: `entity_type_classification`/`entity_type_key_id` are backend-only and `SpawnPlacementType.isSpawnPositionOk` is absent; unit `placement_ok` only |
| biome `creatureProbability` | approximation | no pin read; the non-empty MONSTER list is the monster test |

### Gaps

- The jar's `shouldCheck` also requires `creatureProbability > 0`; the pin has
  no read for it, so the port treats a non-empty MONSTER list as the test. On a
  client the branch is constant true anyway.
- `simpleCheck`'s per-type placement stays blocked: the pin exposes no
  `isSpawnPositionOk` per entity type, and the type category/key-id reads are
  backend-only.
- A monster-free biome cell was not reached: the world's spawn biome is
  `minecraft:plains` with 9 monster entries, so the readback's `monsters=0`
  case is unit-tested only.
- Unchanged from before: JEI item search `not ported`; the headroom-liquid half
  is not separately observable; the placement gate keeps its approximation;
  the line width's jar range is capped at 16 px; the flattened line model keeps
  one line per boundary; the mod screen's `ctl screen` reply carries no title;
  the number box shares the scanner's camera-derived origin; the pause gate is
  `is_paused`, not the jar's pause-screen test.

### Package

`moreoverlays.hmod`, **64,354 B**, sha256
**`0696c5cd4238924e5eb1766be5e7e7f4f80b56034d298c02ab33ff836a79dcc8`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for`
(EXIT:0), deployed by `gh-slice.sh mirror` from `hmod-package-50667190584`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 6 frame(s), sha256 ee4d670638be spawngate-list-on, 9788d9dc8529 spawngate-list-ignored, b07c2a6e2e5c spawngate-simple, f091c483a678 selftest-spawngate-list-on, 423c7b5a2f57 selftest-spawngate-list-ignored, 382b79c29509 selftest-spawngate-simple, verdict recorded, PNGs deleted

Verdicts: the three default frames show the dark sealed room covered by a field of red crosses (3233 red parsed each); `spawngate-list-on` also shows the yellow "Light Overlay Enabled" action bar right after the F7 press, the other two after it expired. The SELFTEST mirrors repeat the same real scenes and their inverted assertions were rejected. Every image agrees with its parsed count and the parsed `biome=minecraft:plains monsters=9 shouldCheck=true` readback. Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50667190584/shots-manifest.txt` plus `verdict-visual-50667190584.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the light overlay's pause gate (`LightOverlayHandler.onClientTick`:
`screen == null || !screen.isPauseScreen()`). **Gap line:** slice 21's "the pause
gate is `is_paused`, not the jar's pause-screen test". **Why it fits the tier:**
the pin stamps the topmost screen's identity (`ScreensClientHost::current_screen()`
-> `ScreenIdentity { id, menu }`, `observed_screen_id() -> ScreenId`), so the
client can name the actual screen where the jar tests `isPauseScreen`, with the
same tick hook and no new surface. **In-game assertion that would prove it:** with
the light overlay on and `light.update_interval_frames=1`, capture the parsed
`safe=` count, then press Escape (the pause menu) and place a ceiling glowstone:
the parsed `safe=` stays unchanged while the pause screen is open; close it and
the value rises. Open the inventory instead and the same placement raises it
(an inventory is not a pause screen). A `SELFTEST=1` run inverts each count pair.
If `current_screen()` cannot distinguish the pause screen in game, record it and
keep `is_paused` with the exact reason.

**Also still open (carry forward, do not silently drop):** JEI item search / slot
highlight stays `not ported` (no JEI in Horizon); `simpleCheck` stays
`blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately
observable; the placement gate keeps its recorded approximation; the line width's
jar range is capped at 16 px; the flattened line model keeps one line per
boundary; the mod screen's `ctl screen` reply carries no title; the number box
shares the scanner's camera-derived origin.

## Slice 23 — the pause gate (0.1.20, pin 7ec3f5b, hosted)

Appended record. Slices 1–22 are not redone. This section closes slice 21's gap line "the pause gate
is `is_paused`, not the jar's pause-screen test" and supersedes it.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `8c6445957e0632da0963ebb82331846840ee5b24`) carries `mods/moreoverlays.toml` with **0.1.18** as
  its newest record and the open PR is **#3433 "Update moreoverlays 0.1.19"**
  (`submit/moreoverlays-0.1.19`), so the next unused version is **0.1.20**. No registry or PR call
  was made.
- Delivered package at gate: `moreoverlays.hmod` 64,354 B sha256 `0696c5cd…` manifest 0.1.19.
- Jar inventory unchanged (225,681 B, 75 entries, 57 `at/ridgo8` classes). The rule was
  re-derived first-hand with `javap -p -c` of `LightOverlayHandler.onClientTick`: the update is
  skipped while `client.screen != null && client.screen.isPauseScreen()`.
- Pin surface: `ScreensClientHost::current_screen()` (`host/screens.rs:186`,
  `#[access(ClientSetup)]`, returns `ScreenIdentity { id, menu }`, `client/types.rs:794`) and
  `observed_screen_id()` (`:177`). In the World phase every operation is admitted
  (`world/phase.rs:413-417`), so both are callable from `client_tick_post`. The pin's own
  `Screen::is_pause_screen` table (`game/interface/screens.rs:45-100`, tested at `:1150-1190`) is
  the 26.3 rule: **the class default is true**, and only the container screens (creative and
  inventory), chat, death, the game-mode switcher, social interactions, `Win` (`!poem`, handled by
  the game) and Horizon's over-the-world screens override it false.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `is_pause_screen(screen: Option<&str>) -> bool` and the pin's
`NON_PAUSING_SCREENS` table; an unknown id takes the jar's true default, and `None` (no screen) is
the jar's `screen == null` branch. `support.rs` replaces `host.is_paused()` with the screen test
(`host.current_screen()` -> id -> `is_pause_screen`) and prints
`moreoverlays: light pause screen=<id|none> paused=<bool>` on every change as the parsed readback.

- **Red first** (run **50672986793**): fmt EXIT:0, **108 passed; 2 failed**, `EXIT:101` -
  exactly `the_pause_screen_test_is_the_jars_not_the_applied_pause_state` and
  `an_unknown_screen_id_takes_the_jars_default_of_pausing` (the third new test pins the `None`
  branch and is green against the stub by construction). The e2e job was skipped by the
  `needs: ladder` gate.
- Intermediate ladder red **50674424920**: `fmt --check` only, on the new import list's hand
  wrapping; fixed by hand, no behaviour change.
- **Green** (run **50675838049**): fmt EXIT:0, **110 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50675838049, default + inverted SELFTEST, SHOT_GATE=PASS frames=140)

Default leg **PASS + EXIT:0**, the new `pause_gate_leg` in the sealed room at
`light.update_interval_frames=1`, the parsed pause readback beside each phase:

- baseline safe **0**;
- `ctl key escape tap` -> `{"screen":"paused"}`, parsed `light pause screen=paused paused=true`;
  the ceiling glowstone placed while paused did not land (`ctl block` read back
  `minecraft:stone`), and 60 ticks later safe was still **0**;
- `ctl key escape tap` closed it -> safe **81** (the placement then applied and the scan ran);
- `ctl key e tap` -> `{"screen":"creative"}` (the creative inventory),
  parsed `light pause screen=creative paused=false`, and the same placement raised safe to **81**.

Inverted **SELFTEST FAIL + EXIT:1**, **169 inverted assertions rejected** (163 before this
slice), including `selftest-pause safe unchanged while paused (selftest): expected the values to
differ, got 0 == 0`, `selftest-pause safe rose after closing (selftest): … got 81 > 0`,
`selftest-pause safe rose with the inventory open (selftest): … got 81 > 0` and the two
`pause-gate log (selftest)` rejections (`paused/true`, `creative/false`).

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `LightOverlayHandler.onClientTick` pause test (`screen == null \|\| !screen.isPauseScreen()`) | tested | unit `the_pause_screen_test_is_the_jars_not_the_applied_pause_state`, `no_screen_is_not_a_pause_screen`, `an_unknown_screen_id_takes_the_jars_default_of_pausing`; e2e parsed `paused/true` then `creative/false`, the inventory kept scanning; SELFTEST rejects |
| the applied pause state is not the test | tested | the rule reads the screen identity, not `ClientHost::is_paused` (the pin's own doc: "not whether a pause screen is open") |

### Gaps

- The pause half's count pair cannot fail on its own: `ctl setblock` is deferred while the world
  is paused (measured readback `minecraft:stone`), so the unchanged safe count is corroborated by
  the parsed `paused=true` readback, not by a lit-but-unscanned cell. The inventory half is the
  fail-capable count differential, and the SELFTEST leg rejects both. Proposed follow-up in
  `## Next slice`: put the tick counter in the readback so the pause half is fail-capable.
- `Win`'s `!poem` state and a dialog's own `pause` flag are not readable from the screen id; `win`
  is treated as non-pausing (the pin's `is_pause_screen` does the same, the game decides the poem
  separately) and an unknown dialog id takes the true default.
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable;
  the placement gate keeps its approximation; the line width's jar range is capped at 16 px; the
  flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries
  no title; the number box shares the scanner's camera-derived origin.

### Package

`moreoverlays.hmod`, **66,139 B**, sha256
**`11428fb067bb15c96706244734889e19e2a7490e41b97ee4d91ac939e9dd577c`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50675838049`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 6 frame(s), sha256 3089584077c0 pause-paused, 8c75be6aeb81 pause-closed, a903ec54bf54 pause-inventory, c1ea8ef85558 selftest-pause-paused, f99ac99ccfa1 selftest-pause-closed, 95c82ddd68d3 selftest-pause-inventory, verdict recorded, PNGs deleted

Verdicts: `pause-paused` shows the Game Menu over the dark room with the red light crosses behind it; `pause-closed` the world again with the yellow "Light Overlay Enabled" action bar and no crosses (the room is lit, safe=81); `pause-inventory` the creative inventory ("Building Blocks") open over the world with the scan still running; the three SELFTEST frames repeat the same real scenes (only the assertions invert). Every image agrees with its parsed readback (`paused/true`, `creative/false`) and count (0/81/81). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50675838049/shots-manifest.txt` plus `verdict-visual-50675838049.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the pause gate's counter readback (the jar's `clientTickCounter` does not advance while
`isPauseScreen()` is true). **Gap line:** Slice 23's gap: the `ctl setblock` is deferred while
paused, so the "safe unchanged" pair cannot fail on its own. **Why it fits the tier:** the same
tick hook and one extra parsed field in the readback line; no new surface. **In-game assertion
that would prove it:** the pause readback carries `ticks=<n>`; with the pause menu open for 60
ticks the entry and exit lines carry the same value (the gate kept the counter still), while the
creative inventory's entry/exit pair rises (the counter ran); `SELFTEST=1` inverts each pair.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays
`not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`; the
headroom-liquid half is not separately observable; the placement gate keeps its recorded
approximation; the line width's jar range is capped at 16 px; the flattened line model keeps one
line per boundary; the mod screen's `ctl screen` reply carries no title; the number box shares the
scanner's camera-derived origin; the `Win` poem and a dialog's own `pause` flag are not readable
from the screen id.

## Slice 24 — the pause gate's tick counter readback (0.1.21, pin 7ec3f5b, hosted)

Appended record. Slices 1–23 are not redone. This section closes slice 23's gap line "the pause half's count pair cannot fail on its own" by carrying the jar's `clientTickCounter` in the parsed pause readback.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `8c6445957e0632da0963ebb82331846840ee5b24`) carries `mods/moreoverlays.toml` with **0.1.18** as
  its newest record, and the open PR **#3433 "Update moreoverlays 0.1.20"**
  (`submit/moreoverlays-0.1.19`, carrying 0.1.19 and 0.1.20), so the next unused version is
  **0.1.21**. No registry or PR call was made.
- Delivered package at gate: `moreoverlays.hmod` 66,139 B sha256 `11428fb0…` manifest 0.1.20.
- Jar inventory unchanged (225,681 B, 75 entries, 57 `at/ridgo8` classes). The rule was
  re-derived first-hand with `javap -p -c` of `LightOverlayHandler.onClientTick`: after the
  `enabled` test and the `screen != null && screen.isPauseScreen()` return it runs
  `clientTickCounter++`, and `setEnabled(true)` resets the counter to 0.
- Pin surface: none new; the `client_tick_post` hook and `ScreensClientHost::current_screen()`
  are already used.
- Pre-edit harness check (owner screenshot ruling): `tools/e2e.sh` already launches with
  `--offscreen` and captures through `ctl screenshot "$path"` into `$SHOT_DIR`; no capture call
  had to be added.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `tick_counter_advances(enabled, screen)` (the jar's `enabled &&
(screen == null || !screen.isPauseScreen())` increment condition) and
`pause_readback(screen, pauses, ticks)` (the parsed line, now carrying `ticks=<n>`).
`support.rs` increments `LIGHT_TICKS` only when that rule admits the tick and prints the counter
with each screen-change readback.

- **Red first** (run **50682320600**): fmt EXIT:0, **111 passed; 2 failed**, `EXIT:101` - exactly
  `the_tick_counter_freezes_while_a_pause_screen_is_open` and
  `the_pause_readback_carries_the_tick_counter` (the third new test pins the disabled branch and
  is green by construction against the stub). The e2e job was skipped by the `needs: ladder` gate.
- **Green** (run **50683097643**): fmt EXIT:0, **113 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50683097643, default + inverted SELFTEST, SHOT_GATE=PASS frames=140)

Default leg **PASS + EXIT:0**, the pause-gate leg with the counter in each parsed line:

- pause menu open: `light pause screen=paused paused=true ticks=24`; after 60 ticks and closing
  it: `light pause screen=none paused=false ticks=24` - the entry/exit pair is equal, so the gate
  kept the counter still and the deferred `setblock` no longer has to carry the assertion alone;
- creative inventory open: `light pause screen=creative paused=false ticks=75`; after closing:
  `light pause screen=none paused=false ticks=124` - the pair rises, so the counter ran.

Inverted **SELFTEST FAIL + EXIT:1**: **173 inverted assertions rejected** (169 before this
slice), including `selftest-pause pause ticks entry/exit (the gate kept the counter still)
(selftest): expected the values to differ, got 25 == 25` and `selftest-pause inventory ticks rose
(the counter ran) (selftest): expected the inverted run to stay flat, got 118 > 73`, plus the
three `pause-gate log (selftest)` rejections.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `clientTickCounter++` after the pause return | tested | unit `the_tick_counter_freezes_while_a_pause_screen_is_open`, `a_disabled_overlay_does_not_advance_the_tick_counter`; e2e paused entry/exit 24 == 24 while the inventory pair 75 -> 124; SELFTEST rejects both |
| the counter in the pause readback | tested | unit `the_pause_readback_carries_the_tick_counter`; e2e every `check_pause_line` parses `ticks=<n>` |

### Gaps

- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable;
  the placement gate keeps its approximation; the line width's jar range is capped at 16 px;
  the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply
  carries no title; the number box shares the scanner's camera-derived origin; the `Win` poem
  and a dialog's own `pause` flag are not readable from the screen id.

### Package

`moreoverlays.hmod`, **66,992 B**, sha256
**`59dd6e6707b6a6373e29bb85c05f4d0100e128213da8833559434e6b71b92ec5`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50683097643`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 6 frame(s), sha256 c5dbbe7fbff2 pause-paused, 45b33bdee638 pause-closed, 7000491c82b6 pause-inventory, 8df2aff709fd selftest-pause-paused, fd48cd6299c6 selftest-pause-closed, 2f0da94ed25b selftest-pause-inventory, verdict recorded, PNGs deleted

Verdicts: `pause-paused` shows the Game Menu over the dark room with the red light crosses behind it; `pause-closed` the world again with the yellow "Light Overlay Enabled" action bar and no crosses (the room is lit, safe=81), the ticks readback unchanged (24); `pause-inventory` the creative inventory ("Building Blocks") open over the world with the scan still running (ticks 75 -> 124 after closing); the three SELFTEST frames repeat the same real scenes (only the assertions invert). Every image agrees with its parsed readback (`paused/true`, `none/false`, `creative/false`) and count (0/81/81). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50683097643/shots-manifest.txt` plus `verdict-visual-50683097643.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

The GitHub queue sat at its admission cap when this slice dispatched (Sengi credits-exhausted and Groundbox quota-exhausted, both unavailable), so the run went through the documented GitHub queued fallback with `GHSLICE_ADMISSION_BYPASS=1` (`ROUTE_ADMISSION backend=github allowed=yes reason=queue-backlog-bypassed`).

## Next slice

**Family:** the number renderer's box origin (the jar's `NumberOverlayRenderer` centres its box on `player.blockPosition()`, while the port reuses the scanner's camera-derived feet cell). **Gap line:** slice 19's gap "The number box uses the same camera-derived origin as the scanner (the feet cell is the eye's floored y minus one); a pose whose eye height crosses a block boundary can be off by one". **Why it fits the tier:** the same render hook and the same `LightSample` list; no new surface. **In-game assertion that would prove it:** with the player standing on a bottom slab (eye height half a block up), the parsed `number scan … origin=x,y,z` equals the floored `ctl state` player position (the jar's `blockPosition`), while today it reads one block higher in y; `SELFTEST=1` inverts the equality.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays `not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable; the placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px; the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the screen id.

## Slice 25 — the number renderer's box origin (0.1.22, pin 7ec3f5b, hosted)

Appended record. Slices 1–24 are not redone. This section closes slice 19's gap
"The number box uses the same camera-derived origin as the scanner (the feet cell is the
eye's floored y minus one); a pose whose eye height crosses a block boundary can be off by one".

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `8c6445957e0632da0963ebb82331846840ee5b24`) carries `mods/moreoverlays.toml` with **0.1.18**
  as its newest record and the open PR is **#3433 "Update moreoverlays 0.1.21"**
  (`submit/moreoverlays-0.1.19`, carrying 0.1.19 through 0.1.21), so the next unused version is
  **0.1.22**. No registry or PR call was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 66,992 B sha256 `59dd6e67…` manifest 0.1.21.
- Jar inventory unchanged (225,681 B, 75 entries, 57 `at/ridgo8` classes). The rule was
  re-derived first-hand with `javap -p -c` of `NumberOverlayRenderer.renderOverlays`:
  `Minecraft.player` (offsets 87-91), then `Player.blockPosition()` (121-126) is the box centre;
  the three loops add `-hrange..hrange`, `-downrange..uprange`, `-hrange..hrange` to it.
  `LightScannerBase.update(Player)` floors the player's feet position too
  (`getX/getY/getZ` -> `Math.floor`), which the scanner's camera-derived origin only
  approximates (recorded gap).
- Pin surface: no client-side entity position read at this pin - `Entity.position` and
  `Entity.blockPosition` are `EntitiesBackend` methods (backend-only, as slice 22 found for the
  type reads), and `local_player()` is a `PlayerRef` handle with no position method. The feet
  cell therefore comes from the camera frame: `Camera.position` is the eye
  (the `WorldRenderView.camera` "camera origin", vanilla's `Entity.getEyePosition`) and
  `Camera.eye_height` is the distance down to the feet (`Entity.getEyeHeight`, interpolated).
  Nothing is `blocked`: flooring the eye minus the eye height is `BlockPos.containing` of the
  feet, the jar's `blockPosition`.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `feet_block_position(eye, eye_height)` (the floor of x/z and of the eye minus
the eye height); `support.rs` derives the number box origin from it (`host.camera()`'s position
and eye height, the standing 1.62 only for a frame with no camera), centres the number pass on it
and prints it as `origin=x,y,z` on the parsed `number scan` line.

- **Red first** (run **50720141030**): fmt EXIT:0, **113 passed; 2 failed**, `EXIT:101` - exactly
  `number_box_origin_is_the_floored_feet_cell` and
  `number_box_origin_floors_negative_coordinates`; the e2e job was skipped by the
  `needs: ladder` gate.
- Intermediate reds (recorded): **50689497725** (`fmt --check` only, on this slice's own assert
  wrapping), **50711385577** (compile: `entity_position` is backend-only on `ClientHost`, and an
  ambiguous float literal), **50712795853** (the same backend-only read after an unused trait
  import), **50716786903** (`fmt --check` only). All fixed by hand, no behaviour change.
- **Green** (run **50747586460**): fmt EXIT:0, **115 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50747586460, default + inverted SELFTEST, SHOT_GATE=PASS frames=142)

The new leg in the sealed room, standing the player on a bottom slab (feet y=51.5):

- parsed readback beside the frame: `origin scene: player y=51.5 feet cell=51 camera-derived
  cell=52`, then `parsed number origin: 8 51 8 (player block position: 8 51 8)` and frame red
  **5660** - the origin equals the floored `ctl state` position, one below the camera-derived
  cell;
- inverted **SELFTEST FAIL + EXIT:1**, **176 inverted assertions rejected** (175 before this
  slice), including `number origin (selftest): expected the origin to differ from the player
  block, got 8 51 8`.

A first green attempt (run 50732151947) failed the frame assertion with red 0: on the slab the
scanner's origin sits one layer above the number box, so its cache holds none of the number
cells and the dark room drew nothing. Fixed in the harness only (a ceiling glowstone gives the
cells block light, waited for a non-empty number pass); no product change.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| number renderer · box origin (`Player.blockPosition`) | tested | unit `number_box_origin_is_the_floored_feet_cell`, `number_box_origin_floors_negative_coordinates`; e2e origin 8,51,8 == floored ctl state on a slab (camera cell 52), frame red 5660; SELFTEST rejects |

### Gaps

- The origin is the camera's eye minus its interpolated eye height, not a player handle's exact
  `blockPosition`: in spectator mode the camera entity can differ from the local player, and a
  partial-tick boundary crossing can still differ by one (the camera frame is the only client
  position surface at this pin).
- The light scanner keeps its own camera-derived cell (recorded since slice 2; the jar floors
  the player's feet), unchanged by this slice.
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable;
  the placement gate keeps its approximation; the line width's jar range is capped at 16 px;
  the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply
  carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the
  screen id.

### Package

`moreoverlays.hmod`, **68,106 B**, sha256
**`3b5bfb634bdf8e76baad6f8fd0eb3941f5448f435121d00b2449e36d627d655b`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50747586460`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 2 frame(s), sha256 ed995a8f numberorigin-origin, f1e69925 selftest-numberorigin-origin, verdict recorded, PNGs deleted

Verdicts: `numberorigin-origin` shows the player standing on the oak bottom slab with the number renderer's red seven-segment field around it on the feet layer; `selftest-numberorigin-origin` repeats the same real scene (only the assertions invert) and its inverted assertions were rejected. Both images agree with the parsed count (red 5660) and the parsed origin (8 51 8 == the floored ctl state). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50747586460/shots-manifest.txt` plus `verdict-visual-50747586460.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Next slice

**Family:** the light scanner's box origin (the jar's `LightScannerBase.update` floors the player's feet position; the port still uses the camera's eye cell, the gap this slice's sibling line records). **Gap line:** slice 25's "The light scanner keeps its own camera-derived cell (recorded since slice 2; the jar floors the player's feet)". **Why it fits the tier:** the same render hook, the same `feet_block_position` rule just added; no new surface. **In-game assertion that would prove it:** with the player on a bottom slab, the parsed `light scan … origin=x,y,z` equals the floored `ctl state` position, while today it reads one block higher in y (52 vs 51); `SELFTEST=1` inverts the equality.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays `not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable; the placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px; the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the screen id.

## Slice 26 — the light scanner's box origin (0.1.23, pin 7ec3f5b, hosted)

Appended record. Slices 1–25 are not redone. This section closes slice 25's gap line
"The light scanner keeps its own camera-derived cell (recorded since slice 2; the jar floors
the player's feet)".

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `71d0f82a7eea0c1d65f72717904c3df00f15a294`) carries `mods/moreoverlays.toml` with **0.1.18**
  as its newest record, the open PR is **#3433 "Update moreoverlays 0.1.21"**
  (`submit/moreoverlays-0.1.19`, carrying 0.1.19 through 0.1.21), so the next unused version is
  **0.1.23**. No registry or PR call was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 68,106 B sha256 `3b5bfb63…` manifest 0.1.22.
- Jar inventory unchanged (225,681 B, 75 entries, 57 `at/ridgo8` classes). The rule was
  re-derived first-hand with `javap -p -c` of the cached jar's
  `api/lightoverlay/LightScannerBase.update(Player)`: `Player.getX/getY/getZ` each go through
  `Math.floor` into the box's centre, the y loop runs `y-downrange..y+uprange`, and the x/z
  halves are `hrange` with the behind clamp. `NumberOverlayRenderer` centres on
  `Player.blockPosition()`, the same cell.
- Pin surface: none new; `Camera.position` and `Camera.eye_height` were already used by the
  number pass, and the render hook is unchanged. Nothing is `blocked`.
- Pre-edit harness check (owner screenshot ruling): `tools/e2e.sh` already launches with
  `--offscreen` and captures through `ctl screenshot "$path"` into `$SHOT_DIR`; no capture call
  had to be added.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `scan_origin(eye, eye_height)` (the origin both client passes take, the
floored feet); `support.rs`'s separate `camera_feet_cell` (the eye's floor minus one) and
`number_origin` fold into one `feet_origin(host, camera)` used by the light scan and the number
pass, so the scanner's box is centred where the jar centres it. `scan_y` in the harness follows
the same rule (`$py | floor`).

- **Red first** (run **50760555934**): fmt EXIT:0, **115 passed; 1 failed**, `EXIT:101` -
  exactly `scan_origin_is_the_floored_feet_cell` (`left: [8, 52, 8] right: [8, 51, 8]`); the
  e2e job was skipped by the `needs: ladder` gate.
- **Green** (run **50761727860**): fmt EXIT:0, **116 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50761727860, default + inverted SELFTEST, SHOT_GATE=PASS frames=144)

Default leg **PASS + EXIT:0**, the new leg standing the player on a bottom slab in the sealed
room, the parsed `light scan … origin=` readback beside the frame:

- `scan origin scene: player y=51.5 feet cell=51 eye-derived cell=52` - the pose
  discriminates the two rules (the harness refuses it otherwise);
- `parsed light scan origin: 8 51 8 (player block position: 8 51 8)` and
  `scanorigin-origin` red **3518** - the scanner's origin is the floored feet, one below the
  old eye-derived cell.

Inverted **SELFTEST FAIL + EXIT:1**, **179 inverted assertions rejected** (176 before this
slice), including `selftest-scanorigin light scan origin (selftest): expected the origin to
differ from the player block, got 8 51 8` and `selftest-scanorigin-origin red: expected the
inverted (absent) pixels, got 3518 >= 25`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `LightScannerBase.update` · box origin is the floored feet | tested | unit `scan_origin_is_the_floored_feet_cell`; e2e origin 8,51,8 == floored `ctl state` on a slab (eye-derived 52), red 3518; SELFTEST rejects |
| `NumberOverlayRenderer` · same origin | tested | slice 25's leg still runs in the same e2e: `numberorigin-origin` red 3822 with parsed origin 8 51 8 |

### Gaps

- The origin is the camera's eye minus its interpolated eye height, not a player handle's exact
  `blockPosition`: in spectator mode the camera entity can differ from the local player, and a
  partial-tick boundary crossing can still differ by one (the camera frame is the only client
  position surface at this pin).
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable;
  the placement gate keeps its approximation; the line width's jar range is capped at 16 px;
  the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply
  carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the
  screen id.

### Package

`moreoverlays.hmod`, **68,311 B**, sha256
**`2f4359f7a6a6899bade1441d3eb2421a5165762e4265c13e0ef305dc3af9a6c8`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-50761727860`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 2 frame(s), sha256 22b6959433e2 scanorigin-origin, e769de456711 selftest-scanorigin-origin, verdict recorded, PNGs deleted

Verdicts: `scanorigin-origin` shows the dark sealed room covered by a field of red crosses at the scan layer with the player standing on the slab under the crosshair; `selftest-scanorigin-origin` repeats the same real scene (only the assertions invert) and its inverted assertions were rejected. Every image agrees with its parsed count (red 3518) and the parsed origin (`8 51 8` == the floored `ctl state`, the eye-derived cell 52). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50761727860/shots-manifest.txt` plus `verdict-visual-50761727860.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

The dispatch admission was refused once (`ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled …`, the shared 41-run GitHub backlog), so the run is the push-triggered twin of the prepared branch (`gh-slice.sh prepare`), not a `workflow_dispatch`; GitHub was the only backend (Sengi credits-exhausted, Groundbox quota-exhausted, Circle token invalid).

## Next slice

**Family:** the chunk-boundary renderer's plane height (the jar derives its line y from the player position in `ChunkBoundsRenderer.renderOverlays`, while the port draws at a fixed `camera[1] - 1.5` in `plan_lines`). **Gap line:** slice 1's "The overlay is drawn at a plane just below the player's eyes; its exact height is a rendering detail, not gameplay". **Why it fits the tier:** the same render hook and the same `plan_lines` rule; no new surface. **In-game assertion that would prove it:** with the player on a bottom slab (feet y=51.5) the jar's plane (re-derived first with `javap -p -c` at the gate; the bytecode's eye-relative offset, not a guess) lands in a different block than the port's `camera[1] - 1.5` (= 51.62), and the GRID frame's red line rows move with it; the parsed plane readback must name the adopted y and `SELFTEST=1` inverts the equality.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays `not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable; the placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px; the flattened line model keeps one line per boundary; the mod screen's `ctl screen` reply carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the screen id; the origin is the camera frame's eye minus its eye height, not an exact `blockPosition`.

## Slice 27 — the chunk plane (0.1.24, pin 7ec3f5b, hosted)

Appended record. Slices 1–26 are not redone. This section closes slice 1's "The overlay is drawn at a
plane just below the player's eyes; its exact height is a rendering detail, not gameplay".

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` (head
  `71d0f82a7eea0c1d65f72717904c3df00f15a294`) carries `mods/moreoverlays.toml` with **0.1.18** as
  its newest record, the open PR is **#3433 "Update moreoverlays 0.1.21"** (`submit/moreoverlays-0.1.19`,
  carrying 0.1.19 through 0.1.21), so the next unused version is **0.1.24**. No registry or PR call was
  made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 68,311 B sha256 `2f4359f7…` manifest 0.1.23.
- Jar inventory unchanged (225,681 B, 75 entries, 42 class files).
- Rule re-derived first-hand with `javap -p -c` of
  `ChunkBoundsRenderer.renderOverlays`: `int y = (int) player.getY()` (a `d2i`, truncation),
  `minY = Math.min(levelHeight, y - 16)`, `maxY = Math.min(levelHeight, y + 16)`,
  `bottomY = Math.min(minY, 0)`; `renderEdge` takes `(x, z, y1, y2)` and `renderGrid` takes
  `(x1, y1, z1, x2, y2, z2, width)`, both drawing **vertical** segments: the radius lattice and
  the middle cross span `bottomY..levelHeight`, the four current-chunk grid lines `minY..maxY`.
- Pin surface: none new; `render_level_stage` and `Camera`/`Camera.eye_height` are already used.
- Pre-edit harness check (owner screenshot ruling): `tools/e2e.sh` already launches with
  `--offscreen` and captures through `ctl screenshot "$path"` into `$EVIDENCE`/`$SHOT_DIR`; no
  capture call had to be added.

### Brief/artefact conflict, resolved in the artefact's favour (AGENTS.md)

The brief expected "the bytecode's eye-relative offset" and a plane that "lands in a different block
than the port's `camera[1] - 1.5` (= 51.62)". The bytecode has no eye-relative offset: `Player.getY()`
is the **feet** position, truncated. On a bottom slab (feet 51.5) it is 51, and `floor(51.62)` is also
51, so the old and new planes share a block there; what discriminates them is the exact y and the
projected rows. The slice is implemented against the measured bytecode and the in-game legs assert the
equality of the parsed plane on a slab plus the row move, not a block change.

### Rule and TDD (hosted ladder logs)

`runtime.rs` gains `plane_y(feet_y)` (the jar's `(int) Player.getY()`: `trunc`, not `floor`) and
`plan_lines` now takes the eye and the eye height, computing the one plane as
`plane_y(eye[1] - eye_height)` (the span's centre; the flattened port keeps one horizontal line per
boundary). `support.rs` reads `Camera.eye_height` and prints
`moreoverlays: chunk plane y=<n>` when the mode or the plane changes, as the parsed readback.
`tools/png_counts.py` now also reports `red_rows` and `red_mean` so a vertical plane move is
assertable even when the pixel count changes.

- **Red first** (run **50774874781**): fmt EXIT:0, **116 passed; 3 failed**, `EXIT:101` - exactly
  `plane_y_is_the_jars_truncated_feet_y`, `the_slab_keeps_the_jars_plane` and
  `chunk_lines_lie_on_the_player_plane`; the e2e job was skipped by the `needs: ladder` gate.
- Intermediate reds (recorded): **50777115315** (`fmt --check` only, on this slice's own
  `plan_lines` call wrapping) and **50780033446** (ladder green, package built and deployed; e2e red
  at `chunkcfg-middleOff yellow: expected no overlay pixels, got 5` - the plane moved onto the
  floor's top face and the red lattice now blends over the green current-chunk corner at their
  crossing. The assertion became the relative drop `5/798 <= 1/4`, the same form slice 14 adopted for
  the crosshair; the SELFTEST leg rejects it: `selftest-chunkcfg-middleOff yellow: expected the
  inverted ratio, got 5/798 <= 1/4`).
- **Green** (run **50792027269**): fmt EXIT:0, **119 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 50792027269, default + inverted SELFTEST, SHOT_GATE=PASS frames=148)

Default leg **PASS + EXIT:0**, the new `chunk_plane_leg` on the fixed platform view at pitch 15 in
GRID mode, the parsed readback beside each frame:

- floor pose (feet 70): `chunk plane y=70`, frame red **2876**, `red_rows` [240,259],
  `red_mean` 255;
- bottom slab (feet 70.5): `chunk plane y=70` (unchanged - the jar truncates), frame red 2126,
  `red_rows` [245,270], `red_mean` **264**: the camera rose by half a block while the plane stayed,
  so every red line projects lower.

Inverted **SELFTEST FAIL + EXIT:1**, **181 inverted assertions rejected** (176 before this slice),
including `selftest-chunkplane slab plane (selftest): expected the planes to differ, got 70 == 70`
and `selftest-chunkplane plane rows (selftest): expected the inverted run to stay flat, got 264 > 255`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| chunk renderer · line y derived from the player (`(int) Player.getY()`) | tested | unit `plane_y_is_the_jars_truncated_feet_y`, `the_slab_keeps_the_jars_plane`, `chunk_lines_lie_on_the_player_plane`; e2e plane 70 == 70 on the slab with `red_mean` 255 → 264; SELFTEST rejects both |
| chunk renderer · vertical line spans (`minY..maxY`, `bottomY..levelHeight`) | carried gap | the flattened port keeps one horizontal line per boundary; the jar draws vertical segments (recorded below) |

### Gaps

- The flattened line model draws horizontal lines through the span's centre; the jar's own lines are
  vertical segments spanning `minY..maxY` (grid) and `bottomY..levelHeight` (lattice, middle cross).
  Closing that is the next slice's family.
- The plane's block can coincide with the old eye-1.5 block (on a bottom slab both truncate to 51);
  the discrimination is the parsed equality and the projected rows, not a block index.
- Unchanged from before: JEI item search `not ported`; `simpleCheck`
  `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable; the
  placement gate keeps its approximation; the line width's jar range is capped at 16 px; the mod
  screen's `ctl screen` reply carries no title; the `Win` poem and a dialog's own `pause` flag are
  not readable from the screen id.

### Package

`moreoverlays.hmod`, **69,358 B**, sha256
**`4b88a3586bf80560b6047952d13f6c08ecb74e896f5235a31355ae3ab1c2c590`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `7ec3f5b  made for` (EXIT:0), deployed
by `gh-slice.sh mirror` from `hmod-package-50792027269`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 5 frame(s), sha256 a27a130663d8 chunkplane-floor, 76aa61ae3896 chunkplane-slab, ee448c988a41 selftest-chunkplane-floor, b244b8c64d2a selftest-chunkplane-slab, 4f06b8469311 chunkcfg-middleOff, verdict recorded, PNGs deleted

Verdicts: `chunkplane-floor` shows the flat GRID lattice (red radius rows, green current-chunk lines, yellow middle cross) around the horizon; `chunkplane-slab` the same lattice visibly lower in the frame while the parsed plane is unchanged (the camera rose on the slab, the plane stayed); `chunkcfg-middleOff` loses the yellow middle cross while the lattice and green boundaries remain (the 5 residual yellow pixels are the red-over-green crossing, not the cross); the two SELFTEST mirrors repeat the same real scenes (only the assertions invert) and their inverted assertions were rejected. Every image agrees with its parsed count (2876/2126 red, `red_mean` 255/264). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-50792027269/shots-manifest.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

The dispatch admission was refused once (`ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled …`), so every run of this slice is the push-triggered twin of `gh-slice.sh prepare`; the GitHub queue stalled twice more during the wait and each run was re-awaited after the queue resumed. Sengi was credits-exhausted and Groundbox quota-exhausted, so GitHub was the only backend.

## Next slice

**Family:** the chunk renderer's vertical spans (the jar draws every chunk line as a vertical segment: the radius posts and middle cross from `min(minY, 0)` to `levelHeight`, the current chunk's four grid lines from `minY` to `maxY`, all centred on the player's truncated y; the port flattens them to one horizontal line per boundary). **Gap line:** slice 27's "The flattened line model draws horizontal lines through the span's centre; the jar's own lines are vertical segments". **Why it fits the tier:** the same render hook and the same `plan_lines` rule; no new surface. **In-game assertion that would prove it:** on the fixed platform view the parsed span readback names `y-16..y+16` for the grid lines and `0..levelHeight` for the lattice; the frame's red pixels then occupy many rows (a vertical post) instead of one band, and the count grows with `chunkbounds.radius` along the columns as well as the rows; `SELFTEST=1` inverts each count pair.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays `not ported` (no JEI in Horizon); `simpleCheck` stays `blocked(no-entity-type-dimensions)`; the headroom-liquid half is not separately observable; the placement gate keeps its recorded approximation; the line width's jar range is capped at 16 px; the mod screen's `ctl screen` reply carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the screen id; the plane's block can coincide with the old eye-1.5 block; the origin is the camera frame's eye minus its eye height, not an exact `blockPosition`.

## Slice 28 — the placement gate's entity dimensions (0.1.26, pin c666da0, hosted)

Appended record. Slices 1–27 are not redone. This section closes the recorded `simpleCheck`
`blocked(no-entity-type-dimensions)` row and re-cuts the port at the campaign pin `c666da0`.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` → exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` → **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carries
  `mods/moreoverlays.toml` with **0.1.24** as its newest record and there is **no open
  `submit/moreoverlays-*` PR** at the gate, so the next version is the dispatch's **0.1.26**
  (0.1.25 is the local delivered package, never published). No registry or PR call was made
  by this slice.
- Delivered package at gate: `moreoverlays.hmod` 69,358 B sha256 `4b88a358…`, manifest 0.1.25.
- Re-cut: `ports/tools/repin-port.sh moreoverlays --apply` →
  `[native] horizon = c666da0ce8ba…`, `mixins = 4b21053b…`, `.horizon/sdk/build = c666da0…`;
  `tools/e2e.sh`'s CTL default re-pointed to `ports/_shared/bin/horizon-c666da0/horizon-ctl`.
- Jar rule re-derived first-hand (`javap -p -c` of `LightScannerVanilla`): `typesToCheck` is
  every summonable MONSTER type; after `checkCollision`, `getSpawnModeAt` runs
  `ON_GROUND.isSpawnPositionOk(level, pos, type)` for each type, or for `EntityType.ZOMBIE`
  alone when `light.simpleCheck`, and only then reads the sky layer.
- Pin surface used: **new** `ItemsHost::entity_type_dimensions` + `EntityTypeDimensions`
  (`host/items.rs:82`, `entity/entity_type_dimensions.rs:14`), **new** `BlockStates::is_valid_spawn`
  (`block/block_states.rs:584`), `KeysHost::registry_entries`, `EntitiesHost::entity_type_is_enemy`.

### Rule, and the brief/artefact conflicts resolved in the artefact's favour

`runtime.rs` gains `SpawnDims`, `spawn_dimensions_scale` (`getSpawnAABB`'s 4.0 for slime and
magma cube, 2.0 for sulfur cube, else 1.0), `spawn_box` (the centred AABB), `sorted_by_box`
(smallest first, so an open cell stops after one collision query), `candidate_ids` (the zombie
alone under simpleCheck), `coord_text`, `dims_readback` and `placement_readback`. `support.rs`
builds the candidate list once per pass, runs the gate in `read_cell` (below-block
`is_valid_spawn` + spawn-AABB `has_collisions`), counts its vetoes on the
`light pass veto … placement=N` line, names `placementTypes=N` on the `light scan` line, and
adds `/moreoverlays dims <entity>` and `/moreoverlays placement <entity> [x y z]`.

- The dispatch expected `minecraft:cow` `height=1.3`; the pin's own
  `entity_type_dimensions_read_the_registered_size_without_spawning`
  (`native_item_places.rs:2852`) and the in-game readback both say **1.4** (1.3 is the eye
  height). The port asserts 1.4.
- Recorded approximation: the pin has no id -> `MobCategory` read (a key's category is
  readable, its id is backend-only), so the full list is the registry's ids filtered by
  `entity_type_is_enemy` (`instanceof Enemy`): the monster set minus zombie horse, camel husk
  and zombie nautilus. The empty-spawn halves of `ON_GROUND` stay the existing
  replaceable/collision checks.

### Harness corrections (the vertical-span model invalidated flat-line assertions)

The port's chunk lines are vertical spans (0.1.25), so:

- `aim_middle` stands off on both axes and faces the middle post: a vertical post exactly 90°
  aside never projects (yaw 0 is south, pin `rotation_faces_south_at_zero_yaw`), while the old
  flat horizontal line crossed the frame from the side. The (5,7) stand keeps the ray off the
  integer GRID posts, which draw after the middle and would cover it.
- the chunk-plane red-row-mean corroboration is retired (posts span every row in both poses);
  the parsed plane equality is the fail-capable proof, and it stayed 70 == 70.
- the span leg's row-count growth became the saturation check (`red_row_count >= 100`); the
  column count is the growth discriminator.
- the collision water/slab veto counters are matched as ranges (`liquid=[1-9]`,
  `collide=[1-9]`): measured 2 and 1 at c666da0, the game's flow bookkeeping; the pixel
  differentials carry the behaviour proof.

### TDD (hosted)

- **Red first** (run **51344025257**): fmt EXIT:0, **128 passed; 7 failed**, `EXIT:101` - exactly
  `spawn_box_is_the_types_spawn_aabb`, `spawn_dimensions_scale_names_the_vanilla_scales`,
  `smallest_first_orders_by_height_then_width`, `simple_check_tries_the_zombie_alone`,
  `coord_text_keeps_three_decimals_at_most`, `dims_readback_names_every_field`,
  `placement_readback_names_the_box_and_fit`; the e2e job skipped by `needs: ladder`.
- Intermediate reds (recorded): **51346549758** and **51348494095** (fmt only), **51350203891**
  (unit compile: E0382 moved `t`), **51355628092** (e2e `corners yellow … got 0`),
  **51371411920** (e2e `grid yellow … got 0`), **51374813556** (e2e `chunkplane plane rows`),
  **51380226040** (e2e `collision-water … liquid=2`), **51384786714** (e2e `collision-slab … liquid=1`).
- **Green** (run **51391777667**): fmt EXIT:0, **135 passed / 0 failed**, clippy `-D warnings`
  EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 51391777667, default + inverted SELFTEST)

Default leg **PASS + EXIT:0**; the workflow's screenshot gate: `81 PNG frame(s) captured in the
default e2e leg`. The new `dims` leg:

- `/moreoverlays dims minecraft:cow` → `dims minecraft:cow width=0.9 height=1.4 eye_height=1.3`;
- `/moreoverlays dims minecraft:zombie` → `dims minecraft:zombie width=0.6 height=1.95 eye_height=1.74`;
- `/moreoverlays dims minecraft:not_a_real_entity` → `dims minecraft:not_a_real_entity unknown`;
- under a top slab (1.5 blocks of space) at 4,51,4:
  `placement minecraft:cow pos=4,51,4 box=4.05,51,4.05,4.95,52.4,4.95 validSpawn=true fits=true`
  and `placement minecraft:zombie … box=4.2,51,4.2,4.8,52.95,4.8 validSpawn=true fits=false`;
  the open cell at 8,51,8 keeps `fits=true` for the zombie;
- `simpleCheck=true` → `placementTypes=1` and **7** placement vetoes under the roof;
  `simpleCheck=false` → `placementTypes=41` and **0** vetoes.

Inverted **SELFTEST FAIL + EXIT:1**, **197 inverted assertions rejected** (181 before),
including every dims one: `selftest-dims cow … expected width=0.9 height=1.4 eye_height=1.3 to
be absent`, `… zombie slab … fits=false`, `… simple list … placementTypes=1`, `… full placement
… expected the inverted run not to drop, got 0 < 7`. The dispatch's "cow height 0" is the
impossible counterpart the real readback refutes; the harness convention asserts the real
value's absence, which is the same proof.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `simpleCheck` · per-type `ON_GROUND` dimensions | tested | unit `spawn_box_is_the_types_spawn_aabb`, `spawn_dimensions_scale_names_the_vanilla_scales`, `smallest_first_orders_by_height_then_width`, `simple_check_tries_the_zombie_alone`, `coord_text_keeps_three_decimals_at_most`, `dims_readback_names_every_field`, `placement_readback_names_the_box_and_fit`; e2e dims/placement readbacks, slab cow fits / zombie not, simpleCheck types 1 vs 41 and 7 vs 0 vetoes; SELFTEST rejects all |
| `typesToCheck` · exact MONSTER category | approximated | `blocked(no-entity-type-key-id)`: the pin lists ids and reads a key's category, but has no key→id read; `entity_type_is_enemy` stands in (recorded above) |
| `ON_GROUND` · empty-spawn halves | carried gap | the port keeps its replaceable/collision approximation |

### Gaps

- No id -> `MobCategory` read at c666da0: the full candidate list uses `instanceof Enemy`
  (three monster-category types absent). The zombie-alone path is exact.
- The `ON_GROUND` empty-spawn halves remain approximated by the replaceable/collision checks.
- Unchanged from before: JEI item search `not ported`; the headroom-liquid half is not separately
  observable; the line width's jar range is capped at 16 px; the mod screen's `ctl screen` reply
  carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the
  screen id; the plane's block can coincide with the old eye-1.5 block; the origin is the camera
  frame's eye minus its eye height, not an exact `blockPosition`.

### Package

`moreoverlays.hmod`, **77,495 B**, sha256
**`6fd75f80cc6d43c0d8204bcfa8d87671eb073c7acfb6fc4c5b775e4523cc35b7`**, two in-workflow builds
identical (`BUILD1_SHA256 == BUILD2_SHA256`), `cargo horizon-mod check` EXIT:0, `fits`
`c666da0  made for` (EXIT:0), deployed by `gh-slice.sh mirror` from `hmod-package-51391777667`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 7 frame(s), sha256 564320615ef9 corners, 8084aa0f3247 grid, 126ea706a02d regions, c81d4028760a chunkplane-slab, 2cc937191a36 chunkspan-radius1, 6468e20064b5 chunkuncond-corners-r1, 7eff33247800 selftest-chunkcfg-middleOff, verdict recorded, PNGs deleted

Verdicts: `corners` shows the red lattice plus the yellow middle post (the aimed view this slice restored) and the red CORNERS action bar; `grid` the dense green grid posts with red lattice and yellow middle; `regions` the far red region borders with the yellow middle and no green; `chunkplane-slab` the GRID lattice at the slab pose with the parsed plane unchanged at 70 (posts span every row, so the retired row mean could not move); `chunkspan-radius1` green grid and the wider red radius posts as full-height segments; `chunkuncond-corners-r1` the unconditional lattice and yellow middle in CORNERS (red 3528 > radius 0's 1537); `selftest-chunkcfg-middleOff` the inverted mirror losing the yellow post entirely while red and green remain. Every image agrees with its parsed counts (3458/0/1272, 1973/17303/1283, 3190/0/1294). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-51391777667/shots-manifest.txt` and `verdict-visual-51391777667.txt`; PNGs deleted locally.

CI: backend=github (run 51391777667 on AdLf0208/moreoverlays `test/github-actions-moreoverlays`, runner ubuntu-24.04; the run is the push-triggered twin of `gh-slice.sh prepare`, so no dispatch `ROUTE_DECISION` line was printed this session); single backend: no other backend tried

## Next slice

**Family:** the line width's jar range (the port caps the drawn world-line width at 16 px, while the jar's `Config.class` declares its own range for `rendersettings.spawn_line_width` and the chunk thick flag). **Gap line:** "the line width's jar range is capped at 16 px". **Why it fits the tier:** the same two render hooks and the same `WorldLine` submission; no new surface. **In-game assertion that would prove it:** with `rendersettings.spawn_line_width` at the jar's declared maximum (re-derived from `javap -p -c` of `Config.class` at the gate, not guessed), the parsed `config loaded` readback names the adopted value and the cross frames' red pixel count grows past the count the current 16-px cap produces; a value the jar clamps is read back clamped; `SELFTEST=1` inverts the growth.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays `not ported` (no JEI in Horizon); the full `simpleCheck` type list is `blocked(no-entity-type-key-id)` (approximated with `instanceof Enemy`); the `ON_GROUND` empty-spawn halves stay approximated; the headroom-liquid half is not separately observable; the line width's jar range is capped at 16 px; the mod screen's `ctl screen` reply carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the screen id; the plane's block can coincide with the old eye-1.5 block; the origin is the camera frame's eye minus its eye height, not an exact `blockPosition`.

## Slice 29 — the line width's jar range (0.1.27, pin c666da0, hosted)

Appended record. Slices 1–28 are not redone. This section closes slice 27's carry-forward gap
"the line width's jar range is capped at 16 px" and supersedes every earlier "16 px cap" line.

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carries
  `mods/moreoverlays.toml` with **0.1.26** as its newest record (PR #3792 merged) and
  `gh pr list -R horizon-rust/horizon-mods --state open --search moreoverlays` returned `[]`,
  so the next unused version is **0.1.27**. No registry or PR call was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 77,495 B sha256 `6fd75f80…cc35b7`,
  manifest 0.1.26.
- Jar inventory unchanged (225,681 B, 75 entries). The range was re-derived first-hand with
  `javap -p -c` of the cached jar's `Config.class`: `spawn_line_width` is a `DoubleValue`
  pushed as `ldc2_w 2.0d`, `dconst_0`, `ldc2_w 1.7976931348623157E308d` into
  `defineInRange(name, 2.0, 0.0, f64::MAX)` - the whole non-negative double line.
- Pin surface: `WorldLine.width` is an **f32** documented "Finite, positive width in pixels"
  (`client/world_draw.rs:25`), refused as `DrawError::NonFinite`/`InvalidWidth`
  (`world_geometry.rs`). The pin's `vs_debug_line` expands the quad as
  `offset = perpendicular * width / screen` (`terrain.wgsl`), so the width is screen-space
  pixels and there is no SDK-side upper cap.
- Pre-edit harness check (owner screenshot ruling): `tools/e2e.sh` already launches with
  `--offscreen` and captures through `ctl screenshot "$path"` into `$SHOT_DIR`/`$EVIDENCE`;
  the new leg captures in the same default leg, no capture call had to be added.

### Rule and TDD (hosted ladder logs)

`LINE_WIDTH_MIN` is now the jar's **0.0** and `LINE_WIDTH_MAX` the jar's f64 ceiling
**saturated to `f32::MAX`**; `set_float` parses the jar's f64 first, clamps in f64 space and
only then narrows, so the jar's own max literal saturates instead of being dropped as
non-finite by an f32 parse. `renderable_width` keeps the draw valid: a non-positive width
draws at `LINE_WIDTH_RENDER_FLOOR` (0.1, the SDK refuses `<= 0`) and everything else draws
as configured up to `MAX_DRAW_WIDTH`.

- **Red first** (run **51409033420**): fmt EXIT:0, **135 passed; 3 failed**, `EXIT:101` -
  exactly `number_scale_and_line_width_clamp_to_their_declared_ranges`,
  `line_width_takes_the_jars_declared_range` and
  `a_maximum_width_reaches_the_planned_line_uncapped`. The e2e job was skipped by the
  `needs: ladder` gate. The preceding run **51407971289** was red at `fmt --check` only, on
  this slice's own `assert_eq!` wrapping; fixed by hand, no code change.
- **Intermediate e2e measurement red** (run **51410762586**, recorded): ladder green
  (**138 passed / 0 failed**), package built and deployed, e2e red at
  `widthrange-width-max: expected more than 6175, got 2543`. The frame at the literal
  `f32::MAX` width showed only a **35-column band** at the screen centre
  (`red_cols [605, 639]`, `red_row_count 136`): the GPU line expansion collapses at that
  magnitude instead of covering the view. This is a brief/artefact conflict resolved in the
  artefact's favour: the jar's ceiling is adopted by the **config**, but the **draw** is
  bounded at `MAX_DRAW_WIDTH = 4096` px (a line wider than twice the view already covers it,
  and 4096 is far below the measured breakdown). The unit test was refined accordingly
  (`a_maximum_width_draws_at_the_measured_draw_bound`).
- **Green** (run **51415078585**): fmt EXIT:0, **138 passed / 0 failed**, clippy
  `-D warnings` EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 51415078585, default + inverted SELFTEST, SHOT_GATE=PASS frames=158)

Default leg **PASS + EXIT:0**, the new `line_width_range_leg`, the parsed `config loaded`
readback beside each frame:

- `widthrange-width-16` (the old cap): red **6175**, readback `spawn_line_width=16`;
- `widthrange-width-max` (the jar's own `1.7976931348623157E308` literal): red **88391**,
  readback `spawn_line_width=340282350000000000000000000000000000000` (the f64 ceiling
  saturated at the platform's f32);
- `widthrange-width-64`: red **19779**, readback `spawn_line_width=64`;
- `rendersettings.spawn_line_width=-5`: readback `spawn_line_width=0` (the jar's minimum).

Inverted **SELFTEST FAIL + EXIT:1**, **203 inverted assertions rejected** (197 before this
slice), including `selftest-widthrange-width-max (selftest): … got 88391 > 6175`,
`selftest-widthrange-width-64 (selftest): … got 19779 > 6175` and
`width ceiling log (selftest): expected the ceiling to be absent, got 3402823…`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `rendersettings.spawn_line_width` declared range (`defineInRange(2.0, 0.0, f64::MAX)`) | tested | unit `line_width_takes_the_jars_declared_range`, `number_scale_and_line_width_clamp_to_their_declared_ranges`; e2e readbacks 16 / f32 max / 64 / 0; SELFTEST rejects each |
| the 16 px draw cap is gone | tested | e2e max red 88391 > 16 px red 6175, 64 px red 19779 > 6175; SELFTEST rejects both |
| the jar minimum 0 | tested | e2e `-5` reads back 0; the draw floors at 0.1 (unit `a_zero_width_still_draws_at_the_smallest_renderable_width`) |
| the platform's f32 ceiling | tested (readback) + measured draw bound | readback 340282350000000000000000000000000000000; the literal ceiling collapsed the quad (run 51410762586: 2543 < 6175), so the draw is bounded at 4096 px (unit `a_maximum_width_draws_at_the_measured_draw_bound`) |

### Gaps

- `MAX_DRAW_WIDTH = 4096` is a measured platform bound, not the jar's declared range: the jar
  declares no upper bound, but the GPU path collapsed at the f32 ceiling (measured above). A
  viewport-size read in a world draw hook would make the bound exact; none exists at
  `c666da0`.
- The number renderer strokes its seven-segment glyphs with `spawn_line_width`; the jar's
  `NumberOverlayRenderer` draws the block-light string with the `Font` and never reads
  `render_spawnLineWidth` (0 references in its bytecode). Carried to `## Next slice`.
- Unchanged from before: JEI item search `not ported`; the full `simpleCheck` type list is
  `blocked(no-entity-type-key-id)`; the `ON_GROUND` empty-spawn halves stay approximated; the
  headroom-liquid half is not separately observable; the mod screen's `ctl screen` reply
  carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the
  screen id; the plane's block can coincide with the old eye-1.5 block; the origin is the
  camera frame's eye minus its eye height, not an exact `blockPosition`.

### Package

`moreoverlays.hmod`, **78,674 B**, sha256
**`756edd661ba67e525522b1e997ee6caaddd1adafdaba27739f27e5289730cf0a`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `c666da0  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-51415078585`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 6 frame(s), sha256 2fdfa054 widthrange-width-16, ccc4b1d7 widthrange-width-max, ec818df5 widthrange-width-64, fdd84f87 selftest-widthrange-width-16, 43dc2dec selftest-widthrange-width-max, fd468c58 selftest-widthrange-width-64, verdict recorded, PNGs deleted

Verdicts: `widthrange-width-16` shows two moderately thick red crosses; `widthrange-width-max` the same crosses as broad red bands covering most of the frame; `widthrange-width-64` thick red X blobs, wider than 16 but far from the max. The SELFTEST mirrors repeat the same real scenes and their inverted assertions were rejected. Every image agrees with its parsed count (6175/88391/19779 red). Recorded shot evidence: `ports/_shared/evidence/moreoverlays/shots-51415078585/shots-manifest.txt` plus `verdict-visual-51415078585.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

The dispatched run was the push-triggered twin of `gh-slice.sh prepare` (the dispatch printed the ROUTE_DECISION but resolved no numeric run id; `gh run list` names run 51415078585 on the prepared sha). Sengi was circuit-open (queue-stalled), Groundbox probe-failed and Circle's token invalid, so GitHub was the only backend.

## Next slice

**Family:** the number renderer's independence from `spawn_line_width` (the jar draws the block-light string with the `Font` and never reads `render_spawnLineWidth`; the port strokes its seven-segment glyphs with it, so at the adopted range a number can become a screen-filling band). **Gap line:** the Slice 29 gaps: "The number renderer strokes its seven-segment glyphs with `spawn_line_width`; the jar's `NumberOverlayRenderer` … never reads it". **Why it fits the tier:** the same render hook and config key; a fixed glyph stroke width in `plan_numbers`. **In-game assertion that would prove it:** in number mode on the lit cell, capture at `rendersettings.spawn_line_width=2` and at 64: the green count is unchanged (the jar ignores the width for numbers), while the cross leg on the same platform grows (already proven); `SELFTEST=1` inverts the equality.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays `not ported` (no JEI in Horizon); the full `simpleCheck` type list is `blocked(no-entity-type-key-id)`; the `ON_GROUND` empty-spawn halves stay approximated; the headroom-liquid half is not separately observable; the `MAX_DRAW_WIDTH` bound is measured, not the jar's; the mod screen's `ctl screen` reply carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the screen id; the plane's block can coincide with the old eye-1.5 block; the origin is the camera frame's eye minus its eye height, not an exact `blockPosition`.

## Slice 30 — the number renderer's independence from spawn_line_width (0.1.28, pin c666da0, hosted)

Appended record. Slices 1–29 are not redone. This section closes slice 29's gap line
"The number renderer strokes its seven-segment glyphs with `spawn_line_width`; the jar's
`NumberOverlayRenderer` … never reads it".

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0**
  (`moreoverlays: MIT  status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6**
  ("OURS on main"), correct: GitHub `horizon-rust/horizon-mods` `main` carried **0.1.27** as its
  newest record (PR #3820 "Update moreoverlays 0.1.27" merged during the gate read) and
  `gh pr list --state open --search moreoverlays` returned `[]`, so the next unused version is
  **0.1.28**. No registry or PR call was made by this slice.
- Delivered package at gate: `moreoverlays.hmod` 78,674 B sha256 `756edd66…cf0a`, manifest
  0.1.27 - the verified bytes publishing as 0.1.27, kept evidence-only (no version cut for them).
- Jar inventory unchanged (225,681 B, 75 entries). The rule was re-derived first-hand with
  `javap -p -c` of the cached jar's `NumberOverlayRenderer.class`: it reads `Minecraft.font`,
  scales the pose by `render_spawnNumberScale` and draws the block-light string with the
  `Font` - **0 references** to `render_spawnLineWidth`.
- Pin surface: none new; the render hook and `Camera` are already used.
- Pre-edit harness check (owner screenshot ruling): `tools/e2e.sh` already launches with
  `--offscreen` and captures through `ctl screenshot "$path"` into `$SHOT_DIR`/`$EVIDENCE`;
  the new leg captures in the same default leg, no capture call had to be added.

### Rule and TDD (hosted ladder logs)

`plan_numbers` no longer reads the width setting: the new `NUMBER_STROKE_WIDTH` (2 px, the
jar's default line width, so the shipped look at the defaults is unchanged) strokes every
glyph. `plan_light` (the cross renderer) keeps following `spawn_line_width`.

- **Red first** (run **51431418483**): fmt EXIT:0, **138 passed; 1 failed**, `EXIT:101` -
  exactly `number_glyphs_do_not_follow_the_line_width`; the e2e job was skipped by the
  `needs: ladder` gate.
- **Green** (run **51432790688**): fmt EXIT:0, **139 passed / 0 failed**, clippy
  `-D warnings` EXIT:0 (**0 warnings**).

### In-game proof (hosted e2e, run 51432790688, default + inverted SELFTEST, SHOT_GATE=PASS frames=162)

Default leg **PASS + EXIT:0**, the new number-width phases in `scale_width_leg` while the hole
is lit (the parsed `config loaded` readback beside each frame):

- `scale-number-width-2`: green **983**, readback `spawn_number_scale=0.07 spawn_line_width=2`;
- `scale-number-width-64`: green **983** (unchanged), readback `… spawn_line_width=64`;
- the cross phases of the same leg still grow with the width: `scale-width-default` red
  **837** -> `scale-width-wide` red **3270** (width 8).

Inverted **SELFTEST FAIL + EXIT:1**, **207 inverted assertions rejected** (203 before this
slice), including `selftest-scale-number-width (selftest): expected the values to differ, got
897 == 897` and `selftest-scale-number-width-64 green: expected the inverted (absent) pixels,
got 897 >= 10`.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| number renderer · never reads `render_spawnLineWidth` | tested | unit `number_glyphs_do_not_follow_the_line_width`; e2e green 983 == 983 at width 2 vs 64; SELFTEST rejects |
| cross renderer · still follows it | tested | e2e red 837 -> 3270 at width 8 (same leg, unchanged family) |

### Gaps

- The glyph stays a seven-segment world-line stand-in for the jar's Font text (recorded since
  slice 2); its fixed stroke is 2 px, the jar's default line width.
- Unchanged from before: JEI item search `not ported`; the full `simpleCheck` type list is
  `blocked(no-entity-type-key-id)`; the `ON_GROUND` empty-spawn halves stay approximated; the
  headroom-liquid half is not separately observable; the `MAX_DRAW_WIDTH` bound is measured,
  not the jar's; the mod screen's `ctl screen` reply carries no title; the `Win` poem and a
  dialog's own `pause` flag are not readable from the screen id; the plane's block can coincide
  with the old eye-1.5 block; the origin is the camera frame's eye minus its eye height, not an
  exact `blockPosition`.

### Package

`moreoverlays.hmod`, **79,212 B**, sha256
**`cf6825849807f8739a93a580f2232b1cee7a02979b610808bfa62ee8e7d95b79`**, two in-workflow builds
`BUILD_CMP=identical`, `cargo horizon-mod check` EXIT:0, `fits` `c666da0  made for` (EXIT:0),
deployed by `gh-slice.sh mirror` from `hmod-package-51432790688`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 8 frame(s), sha256 c085df57cb77 scale-number-width-2, 27b661c305e8 scale-number-width-64, 4588790f1e89 scale-width-default, ee2758e18bb1 scale-width-wide, 712d6da4d181 selftest-scale-number-width-2, 21b1bfe6c2b8 selftest-scale-number-width-64, 3e0a93c9bacf selftest-scale-width-default, 657866c79c33 selftest-scale-width-wide, verdict recorded, PNGs deleted

Verdicts: `scale-number-width-2` shows two thin green seven-segment glyphs beside the
crosshair; `scale-number-width-64` the identical glyphs at the same stroke thickness (the width
setting changed nothing); `scale-width-default` two thin red crosses; `scale-width-wide` the
same crosses visibly thicker (the cross renderer still follows the width). The SELFTEST mirrors
repeat the same real scenes (only the assertions invert) and their inverted assertions were
rejected. Every image agrees with its parsed count (983/983 green, 837/3270 red). Recorded shot
evidence: `ports/_shared/evidence/moreoverlays/shots-51432790688/shots-manifest.txt` plus
`verdict-visual-51432790688.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

### Evidence cleanup (2026-12-23, follow-up before publication)

The 57 residual PNGs of the intermediate measurement run 51410762586 under
`ports/_shared/evidence/moreoverlays/shots-51410762586/` were read-open against that run's
mirrored parsed lines (`github-actions-probes/moreoverlays/run-51410762586/e2e-human.log`) and
deleted; each frame's verdict and full sha256 is recorded in the same directory's
`visual-verdict.txt` (the `shots-manifest.txt` stays). That run is red at
`widthrange-width-max: expected more than 6175, got 2543`, and the frame shows exactly the
collapsed narrow centre band; its other phases agree with their parsed counts. Nothing was
re-run and the 0.1.28 package bytes are unchanged.

## Next slice

**Family:** the `ON_GROUND` empty-spawn halves (the jar's `isSpawnPositionOk` also requires the spawn cell to be empty and liquid-free for the type's box; the port still approximates them with its replaceable/collision checks). **Gap line:** slice 28's "The `ON_GROUND` empty-spawn halves remain approximated by the replaceable/collision checks". **Why it fits the tier:** the same scan/render hooks and the same `BlockStates::is_valid_spawn`/`block_collision`/`fluid_shape` reads this port already uses; no new surface. **In-game assertion that would prove it:** a spawn cell holding a replaceable-but-non-empty block (tall grass) draws no cross after the fix while the same cell cleared draws one, and a liquid cell is refused where today only the collision boxes veto; the parsed veto line names the new counter, and `SELFTEST=1` inverts each count pair.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays `not ported` (no JEI in Horizon); the full `simpleCheck` type list is `blocked(no-entity-type-key-id)`; the headroom-liquid half is not separately observable; the `MAX_DRAW_WIDTH` bound is measured, not the jar's; the mod screen's `ctl screen` reply carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the screen id; the plane's block can coincide with the old eye-1.5 block; the origin is the camera frame's eye minus its eye height, not an exact `blockPosition`; the glyph is a seven-segment stand-in for the jar's Font text.

## Slice 31 — the ON_GROUND empty-spawn halves (0.1.29, pin ee172b7, hosted)

Appended record. Slices 1–30 are not redone. This section closes slice 30's gap line "the
`ON_GROUND` empty-spawn halves (the jar's `isSpawnPositionOk` also requires the spawn cell to be
empty and liquid-free for the type's box; the port still approximates them with its
replaceable/collision checks)" and re-cuts the port to the 2026-12-24 campaign pin
`ee172b7b26ebc080a62d0914363e5e3c4de68c84` + mixins `4b21053b491513f3991272cca1898e39889de06c`
(launcher 0.2.123, game 26.4.1).

### Gate first (quoted)

- Licence **MIT rank 0**: `licence-gate.py moreoverlays` -> exit **0** (`moreoverlays: MIT
  status=pending -> dispatchable`). `dispatch-gate.py` -> **exit 6** ("OURS on main"), correct:
  registry `main` carried **0.1.28** (sha256 `cf6825849807f8739a93a580f2232b1cee7a02979b610808bfa62ee8e7d95b79`)
  as its newest record and no open `submit/` request for the id, so the next unused version is
  **0.1.29**. No registry or PR call was made by this slice.
- **Pin gate:** `ports/_shared/sdk/ee172b7/sdk.json` present (`game = "26.4.1"`),
  `ports/tools/repin-port.sh` and `ports/tools/repin_plan.py` target `ee172b7`. The re-cut ran
  first: `ports/tools/repin-port.sh moreoverlays --bump patch --apply` -> exit **0**, bumping
  `horizon-mod.toml`/`Cargo.toml` 0.1.28 -> **0.1.29**, `[native] game = "26.4.1"`,
  `horizon = "ee172b7b26ebc080a62d0914363e5e3c4de68c84"`, mixins unchanged `4b21053b...`, and
  restaging `.horizon/sdk/` from `ports/_shared/sdk/ee172b7/`. The hosted workflow template was
  on launcher **0.2.123** with dynamic 26.4.1 resources at dispatch.
- Jar rule re-derived first-hand (`javap -p -c` of `at/ridgo8/moreoverlays/lightoverlay/LightScannerVanilla.class`
  in the cached jar): `getSpawnModeAt` calls `SpawnPlacementTypes.ON_GROUND.isSpawnPositionOk`
  after its own `checkCollision`; the pin's `spawn_rules::is_spawn_position_ok` for `OnGround`
  is `is_valid_spawn(below) && is_valid_empty_spawn(cell) && is_valid_empty_spawn(above)`, and
  `is_valid_empty_spawn_state` is `!full_collision && signal_source == 0 && fluid == None &&
  !prevent_mob_spawning_inside && !dangerous(burning/other)`. Readable host half at ee172b7:
  `BlockStates::is_valid_spawn`, `Host::block_collision` (`is_full_block`), `LevelRef::fluid_shape`.
  The signal-source, prevent-tag and burning-block conjuncts still have no host read (`BlockClass`
  at ee172b7 only carries `Fallable`) — recorded approximation.
- Pre-edit harness check (owner screenshot ruling): `tools/e2e.sh` already launches `--offscreen`
  and captures through `ctl screenshot "$SHOT_DIR/..."`; the new leg captures in the same default
  leg.

### Brief/artefact conflict resolved in the artefact's favour (AGENTS.md)

The brief and the slice-30 prompt expected a "replaceable-but-non-empty spawn cell (e.g. tall
grass)" to draw **no** cross. The pin's own rule says the opposite for a non-full, dry plant:
`is_valid_empty_spawn_state` passes a flower or short grass (not a full cube, no fluid, not a
dangerous/signal/prevent state), so `ON_GROUND` accepts it and the jar's cross stays. The port
follows the pin and the jar; the e2e measures `emptyCell=true emptyAbove=true cellLiquid=false
fits=true` for the oxeye daisy and short grass cells and both keep their red crosses (837 = dry
837). The slice still proves both empty-spawn halves: a waterlogged slab cell is refused
(`emptyCell=false cellLiquid=true fits=false`) and a full stone headroom is vetoed even with
`ignoreLayer=true` (`emptyAbove=false`, parsed veto `placement=1 empty=1`, pixels 837 -> 421).
This is the artefact winning over the brief, as the campaign rule requires; the e2e comment and
this section record the conflict.

### Rule and TDD (hosted ladder logs)

- `src/runtime.rs`: `spawn_candidate(cell_empty_spawn, below_empty, below_liquid)`,
  `empty_spawn(full_collision, liquid) = !full_collision && !liquid`, and
  `on_ground(below_valid, cell_empty, above_empty) = below_valid && cell_empty && above_empty`;
  unit tests `empty_spawn_needs_no_full_collision_and_no_liquid`,
  `on_ground_needs_the_surface_and_both_empty_cells` (red first).
- `src/support.rs`: the scan reads `empty_spawn` for the feet cell and headroom, passes both to
  `on_ground` inside the placement fit, counts the new `empty=<n>` veto field on the parsed
  `light pass veto` line, and prints `emptyCell`/`emptyAbove`/`cellLiquid`/`aboveLiquid` in
  `/moreoverlays placement`. The `use crate::runtime::{empty_spawn, on_ground};` import sits
  after the second runtime import block (fmt-ordered).
- `tools/e2e.sh`: `empty_spawn_leg` (dirt support under hole A, flower + short grass kept,
  waterlogged slab refused, full headroom covered with `ignoreLayer=true` and `empty=[1-9]`);
  `layer_leg` re-scenes the ignoreLayer cavity with a bottom-slab valid-empty-spawn ceiling and a
  stone light seal (the pin-faithful rule now vetoes a full-stone headroom even with ignoreLayer);
  `expect_same_within` (2% tolerance) for the `scale-number-width` pair after a 5-px (0.5%)
  rasterisation difference in run 51615797151 (the equality is still inverted by `SELFTEST=1`);
  CTL default `ports/_shared/bin/horizon-ee172b7/horizon-ctl`, RES default 26.4.1.
- **Red first** (run **51454013080**): fmt `EXIT:0`, **139 passed; 2 failed** (`EXIT:101`) —
  exactly `empty_spawn_needs_no_full_collision_and_no_liquid` and
  `on_ground_needs_the_surface_and_both_empty_cells`; e2e skipped by `needs: ladder`.
- Intermediate hosted iterations on the re-cut (all ladder green except the first): **51607895331**
  fmt import order (`EXIT:1`, e2e skipped); **51608669348**, **51612581333**, **51615797151**
  e2e-only failures at harness scene/ordering/tolerance points (layer_leg slab ceiling, placement
  readback wait, number-width tolerance) with the ladder green; each fixed in the next prepare.
- **Green** (run **51624114195**, branch `test/github-actions-moreoverlays`, sha `9b10903`):
  fmt `EXIT:0`, `cargo test` **141 passed / 0 failed**, clippy `-D warnings` `EXIT:0`
  (**0 warnings**), package build twice `BUILD_CMP=identical`, `cargo horizon-mod check`
  `EXIT:0`, `fits` `EXIT:0` (`ee172b7  made for`).

### In-game proof (hosted e2e, run 51624114195, default + inverted SELFTEST, SHOT_GATE=PASS frames=170)

Default leg **PASS + `EXIT:0`**, new phase `empty_spawn_leg`:

- `emptyspawn-dry` red **837**; `emptyspawn-flower` red **837** with parsed placement
  `validSpawn=true emptyCell=true emptyAbove=true cellLiquid=false aboveLiquid=false fits=true`;
- `emptyspawn-grass` red **837** with `emptyCell=true ... fits=true` (the artefact's answer, see
  the conflict section);
- waterlogged slab cell: parsed placement `emptyCell=false emptyAbove=true cellLiquid=true
  aboveLiquid=false fits=false`;
- `emptyspawn-full-above` red **421** (the right cross removed) with parsed placement
  `emptyCell=true emptyAbove=false cellLiquid=false fits=false` and parsed veto
  `moreoverlays: light pass veto collide=0 liquid=1 below=0 safe=0 placement=1 empty=1`.

Inverted **SELFTEST FAIL + `EXIT:1`**, **216 inverted assertions rejected** (207 before this
slice), including `selftest-emptyspawn-dry red: expected the inverted (absent) pixels, got 847 >= 50`,
`selftest-emptyspawn-flower kept the cross: expected the inverted ratio, got 847/847 >= 3/4`,
`selftest-emptyspawn-grass kept the cross: ... 847/847 >= 3/4`,
`selftest-emptyspawn-full-above removed the covered cross: ... 424/847 <= 3/4`,
`selftest-emptyspawn full above veto log ... placement=1 empty=1`, the three placement-field
inversions (`emptyCell=true emptyAbove=true`, `emptyCell=true`, `emptyCell=false emptyAbove=true
cellLiquid=true`) and the full-above `emptyAbove=false` inversion.

### Coverage of this slice's families

| Jar family | Status | Proof |
|---|---|---|
| `ON_GROUND` · empty-spawn feet + headroom (`isValidEmptySpawnBlock` readable half) | tested | unit `empty_spawn_needs_no_full_collision_and_no_liquid`, `on_ground_needs_the_surface_and_both_empty_cells`; e2e flower/grass readbacks `emptyCell=true emptyAbove=true` + crosses 837 = 837; SELFTEST rejects both |
| `ON_GROUND` · liquid cell refused | tested | unit `empty_spawn` liquid case; e2e waterlogged slab `emptyCell=false cellLiquid=true fits=false`; SELFTEST rejects the readback |
| `ON_GROUND` · covered headroom veto with `ignoreLayer=true` | tested | e2e full stone above: `emptyAbove=false`, veto `placement=1 empty=1`, pixels 837 -> 421; SELFTEST rejects the field, the `empty=[1-9]` pattern and the ratio |
| `light pass veto` · parsed `empty=` counter | tested | e2e veto line `collide=0 liquid=1 below=0 safe=0 placement=1 empty=1`; SELFTEST rejects |
| `/moreoverlays placement` readback | tested | e2e parsed fields `emptyCell`, `emptyAbove`, `cellLiquid`, `aboveLiquid`, `fits`; unit `placement_readback_names_the_box_and_fit`; SELFTEST rejects |
| `isValidEmptySpawnBlock` · signal-source / prevent-tag / burning conjuncts | blocked(no-block-class-or-tag-read) | approximated by `!full_collision && !liquid`; `BlockClass` only has `Fallable` at ee172b7 |
| `typesToCheck` · exact `canSummon && MONSTER` list | blocked(no-entity-type-key-id) | `entity_type_is_enemy` stands in (`placementTypes=42` at ee172b7); ee172b7 adds `entity_type_classification(kind) -> Option<MobCategory>` (next-slice candidate) |
| headroom-liquid half of `checkCollision` | not separately observable | rule-level unit `check_collision_vetoes_liquid_in_the_headroom_box`; recorded gap |

### Gaps

- The `isValidEmptySpawnBlock` signal-source, `prevent_mob_spawning_inside` tag and
  burning/dangerous conjuncts have no host read at ee172b7 and stay approximated (recorded).
- The headroom-liquid half of `checkCollision` is not separately observable in game.
- `simpleCheck`'s exact `canSummon && MONSTER` type list stays approximated with
  `entity_type_is_enemy`; ee172b7's `entity_type_classification` is the candidate unblocker.
- Unchanged: JEI item search `not ported` (no JEI in Horizon); `MAX_DRAW_WIDTH` measured, not the
  jar's; mod screen `ctl screen` reply carries no title; `Win` poem and dialog `pause` flag not
  readable; plane block can coincide with old eye-1.5 block; origin is camera eye minus eye height,
  not exact `blockPosition`; glyph is a seven-segment stand-in for the jar's Font text.

### Package

`moreoverlays.hmod`, **80,692 B**, sha256
**`a11db19b383dd34b6854596ee515eeca16cae32bb385c06686cfe360ec977aef`**, two in-workflow builds
`BUILD_CMP=identical` (`BUILD1_SHA256 == BUILD2_SHA256`), `cargo horizon-mod check` `EXIT:0`,
`fits` `ee172b7  made for` (`EXIT:0`), manifest
`moreoverlays 0.1.29 (native-mod, format native-1/ee172b7b26ebc080a62d0914363e5e3c4de68c84/4b21053b491513f3991272cca1898e39889de06c, for 26.4.1)`,
deployed by `gh-slice.sh mirror` from `hmod-package-51624114195`.

Skills: superpowers=using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 8 frame(s), sha256 70117ee342ed emptyspawn-dry, ec462cca5635 emptyspawn-flower, 7dc9c6d82eb6 emptyspawn-grass, abf97bac10bf emptyspawn-full-above, 000e77686982 selftest-emptyspawn-dry, 2d53f88274bd selftest-emptyspawn-flower, 6f35694a7303 selftest-emptyspawn-grass, c7edc9034496 selftest-emptyspawn-full-above, verdict recorded, PNGs deleted

Verdicts: `emptyspawn-dry`, `emptyspawn-flower` and `emptyspawn-grass` show two red crosses
(left and right of the crosshair) on the dark platform; the flower and grass cells are not full
cubes and dry, so the jar-faithful empty-spawn test keeps the right cross. `emptyspawn-full-above`
shows only the left cross (the covered-headroom right cross is gone). The four SELFTEST mirrors
repeat the same real scenes (only the assertions invert). Every image agrees with its parsed
count (837/847 two crosses, 421/424 one cross). Recorded shot evidence:
`ports/_shared/evidence/moreoverlays/shots-51624114195/shots-manifest.txt` plus
`verdict-visual-51624114195.txt`; PNGs deleted locally.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

### Evidence cleanup

The 8 read-open slice frames (and the rest of the 170 frames of run 51624114195) were deleted
locally after the verdict, leaving `shots-51624114195/shots-manifest.txt`. The residual PNGs of
the three failed hosted iterations (runs 51608669348, 51612581333, 51615797151: 41, 51 and 59
frames) were swept and their relative path + sha256 + size recorded in
`ports/_shared/evidence/SCREENSHOT-HASHES.txt`; no PNG remains under
`ports/_shared/evidence/moreoverlays/`.

## Next slice

**Family:** the `simpleCheck` type list's exact `canSummon && getCategory() == MONSTER` filter
(the port filters the registered entity types with `entity_type_is_enemy` (`instanceof Enemy`),
while the jar builds `typesToCheck` from `EntityType.canSummon() && getCategory() == MONSTER`).
**Gap line:** slice 28/30/31's "the full `simpleCheck` type list is `blocked(no-entity-type-key-id)`
(approximated with `instanceof Enemy`)". **Why it fits the tier:** the same placement scan and
`light scan` readback; ee172b7 exposes `EntitiesHost::entity_type_classification(&str) ->
Option<MobCategory>` (Side: both, PublishedResources), so the MONSTER half is readable without a
new surface; the remaining `canSummon` flag is checked at the gate and reported honestly if it is
still missing. **In-game assertion that would prove it:** with `light.simpleCheck=false`, the
parsed `moreoverlays: light scan ... simpleCheck=false ... placementTypes=<N>` line's `N` equals
the count of registered entity types whose `entity_type_classification(id)` is `Monster`
(re-derived at the gate; the current `instanceof Enemy` approximation reports `placementTypes=42`
at ee172b7), and the same scan with `simpleCheck=true` reports `placementTypes=1`; a
`ctl chat "/moreoverlays placement minecraft:<type> ..."` or the scan's type list names a
MONSTER-category type the approximation got wrong, with the parsed `N` and the placement veto
count asserted as a differential pair; `SELFTEST=1` inverts both counts.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays
`not ported` (no JEI in Horizon); the `isValidEmptySpawnBlock` signal-source / prevent-tag /
burning conjuncts stay approximated (no host read); the headroom-liquid half is not separately
observable; the `MAX_DRAW_WIDTH` bound is measured, not the jar's; the mod screen's `ctl screen`
reply carries no title; the `Win` poem and a dialog's own `pause` flag are not readable from the
screen id; the plane's block can coincide with the old eye-1.5 block; the origin is the camera
frame's eye minus its eye height, not an exact `blockPosition`; the glyph is a seven-segment
stand-in for the jar's Font text.
