# More Overlays Updated — port notes

**Class:** client-ui · **Tier:** client · **Approach:** native client mod (the jar has no blocks,
items, recipes or loot; every family is a renderer or a GUI). The class/tier come from
`ports/ledger.csv` and `ports/_shared/source-map/atm10-sources.csv` (row: `moreoverlays,More Overlays
Updated,client-ui,client,MIT,...`).

**Licence:** MIT, rank 0, read from the artefact's own `META-INF/neoforge.mods.toml`
(`license="The MIT License (MIT)"`; authors `feldim2425, RiDGo8`). The package stays at
**0.1.1** (verified but never published — upstream `horizon-rust/horizon-mods` answers HTTP 404),
so it is **verified-but-held** — this agent makes no registry or PR calls. The version was not
bumped because this slice's game half is blocked by a campaign-wide launcher asset failure
(§ "Slice 3").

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
the brief and the previous `## Next slice` both said the torch-lit cell shows
red (`spawn_always_color`) and the dark cell shows green (`spawn_safe_color`).
The jar's own bytecode says the opposite — a lit cell is *safe* (no cross /
green number), a cell with block light 0 and sky light 0 is *always spawn*
(red cross). The port implements the jar's rule and the e2e asserts it; a
port that followed the brief would have shipped the colours swapped. The
brief's red and green constants are used verbatim, just at the artifact-correct
cells.

**Deviation, recorded:** the jar chooses cross vs number with the `spawn_numbers`
config value and uses F7 only as an on/off toggle. No config screen is ported,
so F7 cycles `OFF → CROSS → NUMBER → OFF`; this is the only way to reach both
shipped renderers and prove them in game.

**Harness adaptations (no port behaviour change):** the sealed room uses a
flame-free glowstone ceiling light instead of a torch because a torch's
rendered flame is itself counted as red/yellow by the pixel oracle; the light
legs sample below y=30 % of the frame to exclude a "New Recipe(s) Unlocked!"
toast that overlaps the original box.

### TDD evidence

Red first (`sdk-test-red-slice2.log`): the seven new light-rule tests were
stubs (`spawn_mode → Safe`, `mode_color → 0`, `plan_light → empty`) and failed
verbatim — `dark_cell_without_sky_is_always_spawn` (left Safe, right Always),
`dark_cell_with_sky_is_night_spawn` (left Safe, right Night),
`always_mode_is_red` (left 0, right 4294901760), `night_mode_is_yellow`
(left 0, right 4294967040), `safe_mode_is_green` (left 0, right 4278255360),
`cross_mode_skips_safe_cells_and_marks_always_in_red` and
`number_mode_marks_a_lit_cell_in_green`; `11 passed; 7 failed`. Green
(`sdk-test.log`, regenerated after the final build): **18 passed / 0 failed**;
`clippy-slice2.log` 0 warnings exit 0; `fmt-slice2.log` exit 0.

## Slice 3 — the config reader/writer (held at version 0.1.1)

### Client config-write gate — PASS

`ports/_shared/sdk/0a875da/crates/horizon-mod-vocab/src/host/config.rs` stamps a client-callable,
**readable and writable** file service:

- `fn config_files(&self) -> &'static dyn ConfigFiles` — `#[access(WorldOnly)]`, `#[static_call]`
  (line 50): "the calling mod's own files in the game's `config/` folder … its folder
  `config/<mod id>/` and the files beside it named `<mod id>.<ext>`".
- `ports/_shared/sdk/0a875da/crates/horizon-mod-vocab/src/content/config_files.rs:18-37`:
  `ConfigFiles::{read, write, list, stat}`; `write` "replaces the file's bytes … making its folders
  when missing", with `ConfigPath::new` checking the relative path and `owned_by` binding it to
  the calling mod.
- `set_setting` (config.rs:38) is a second, raw key writer. The port uses `config_files().read`
  because the artefact's settings live in one config file.
- Render hooks run in `ModPhase::World`, so `WorldOnly` is allowed — the slice-2 light scan already
  proved that access path in game. On disk the root is `<game-dir>/config/` (verified in the pin's
  `native_hooks.rs:8421` `config_dir`), so the e2e writes
  `<game-dir>/config/moreoverlays/config.cfg` before launch.

So the gate is **PASS**, not `blocked(no-client-config-write)`.

### Rule and TDD

`runtime.rs` gains `Config` (all `Config.class` settings this port consumes, with the jar's own
defaults), `parse_config` (a `key=value` reader that ignores unknown keys, keeps defaults on a bad
value and clamps each number to its declared range) and `opaque(rgb)` (jar RGB → renderer ARGB).
The glue reads the file once with `host.config_files().read(...)` and feeds the values to both
overlays.

Red first (`sdk-test-red-slice3.log`): six new tests were stubs (`parse_config` returned
`Config::default()`), giving **19 passed / 5 failed**. Verbatim failures include
`config_reads_spawn_safe_color_from_file` (left `65280`, right `255`),
`config_clamps_save_level_to_the_jar_range` (left `1`, right `15`),
`config_reads_chunkbounds_and_render_colours` (left `1`, right `2`),
`config_reads_numbers_and_scan_ranges` (`spawn_numbers=true must be read`) and
`number_mode_uses_the_configured_safe_colour`. Green (**`sdk-test.log`**): **24 passed / 0 failed**;
`clippy-slice3.log` 0 warnings exit 0; `fmt-slice3.log` exit 0.

**Artefact's colour-to-cell rule (kept from slice 2, not inverted):** a lit cell is *safe* — no cross
in cross mode, and a **green** number by default in number mode; a cell with block light 0 and sky
light 0 is *always spawn* — a **red** cross/number. The earlier brief had this backwards; the port
follows the jar and the e2e asserts it. Slice 3 changes only the *colour value* (blue instead of
green), never which cell gets it.

## Verification — slice 1 / 0.1.0 (all evidence re-read before recording)

- **Red first:** `sdk-test-red.log`, 2 passed / 7 failed, stub returned no lines (verbatim failures
  for the mode order and all four line families). **Green at 0.1.0:** 9 passed / 0 failed (that
  log was replaced by the 18-test slice-2 run in the current `sdk-test.log`).
- `clippy.log`: 0 warnings (`cargo clippy --all-targets -- -D warnings`, exit 0). `fmt.log`:
  `cargo fmt --check` exit 0. `check.log`: **"Made for 0a875da"**, 50 API items, 2 hooks.
- **Build:** `Compiling moreoverlays (1 of 1)` in `launcher-build.log` (launcher native-build against
  Nightly 2026-11-20-0a875da). Package at the port root: `moreoverlays.hmod`, **10,084 B**, SHA-256
  **`6bf3dd47b866ba353d08bf1c7eb1b2588c18fc3e310981ba2f1562970056213b`**, **8 entries**, no
  `Cargo.lock` (R9/R10).
- **Both `fits` with the full 40-hex shas** via `HORIZON_SDK_BASE=ports/_shared/sdk` (the release API
  answers 404): `0a875da91dbb0fdcb7ba8c42c11341aa229af51a` → **`0a875da  made for`**;
  `0b14f8acfd97fa2c750e42795249dcc981178ca4` → **`0b14f8a  fits`** (`fits.log`, `fits-other.log`).
- **Package gate:** `python3 ports/tools/verify-sdk-package.py moreoverlays` → **1/1**, every row ok
  including "package matches the tree" (notes.md is not packed, so doc edits do not drift the hash).
- **Fail-capable e2e** (`ports/_shared/evidence/moreoverlays-e2e/`): `e2e.log` ends **PASS + EXIT:0**.
  Parsed PNG counts over the world region (1280×720, x 256..1024, y 108..468): `none` red/green/
  yellow 0/0/0; `corners` 232/0/0; `grid` 2676/1948/602; `regions` 592/0/0; cycle back to `none`
  0/0/0. The parsed mode readback `Chunk Border Overlay: GRID` was found in the game's stdout log
  after two F9 taps. The unmodded `CONTROL_GAME` showed 0/0/0 and named no mode.
  `e2e-selftest.log` ends **FAIL + EXIT:1** with **12 inverted assertions rejected**.
  `check-e2e-logs.py moreoverlays-e2e --strict` → `logs=2 ok=2 missing-exit=0 bad-exit=0`.
- Harness facts worth keeping: ctl spells the function key `key.keyboard.f9` (plain `f9` is
  "unknown key") but the SDK reports that same physical name to `input_key`; Horizon's pitch is
  positive downward, so `ctl look 0 25` (not `turn 0 -50`) puts the chunk grid in frame; a native
  mod's `println!` lands in the game's stdout log beside the socket, not in `ctl logs`.
- **Stale-brief boilerplate resolved against the SDK layout (AGENT_MOD_STRUCTURE §0 wins):** the
  brief's `horizon.py stage/check/test/build` and `build-slot.sh e2e` steps are retired `.hnmod`
  tooling; this port used `cargo horizon-mod check/build`, `cargo test`, and
  `build-slot.sh run --step e2e` after `launcher-game.sh build`, exactly as `launcher-game.sh run`
  does. Rust steps forwarded to `AdLf-PC`; `BUILD_LOCAL=1` was used only for the local-only package
  `fits` and launcher native-build steps.

## Verification — slice 2 / 0.1.1 (all evidence re-read before recording)

- **Gate:** PASS — `LevelRef::brightness` + `host.level(dimension)` are Side: both and
  WorldOnly; grep evidence and the in-game 2137-red-pixel proof are in the gate section above.
- **Check:** `check-slice2.log` — **"Made for 0a875da"**, 63 API items (up from 50), 2 hooks.
- **Build:** `Compiling moreoverlays (1 of 1)` in `launcher-build-slice2.log` (launcher
  native-build, tag `native-0a875da-992ecf6f95d0`, all six stale `native-*` tags removed first).
  Package at the port root: `moreoverlays.hmod`, **14,817 B**, SHA-256
  **`106a166ebfce5920522081a991c0bffe890ce65652f6fce161532286969b9a03`**, **8 entries**,
  no `Cargo.lock` (R9/R10).
- **Both `fits` on that sha** via `HORIZON_SDK_BASE=ports/_shared/sdk` (release API 404):
  `0a875da91dbb0fdcb7ba8c42c11341aa229af51a` → **`0a875da  made for`**;
  `0b14f8acfd97fa2c750e42795249dcc981178ca4` → **`0b14f8a  fits`**
  (`fits.log`, `fits-other.log`).
- **Package gate:** `verify-sdk-package.py moreoverlays` → **1/1**, every row ok including
  "package matches the tree" and "no packed Cargo.lock" (`package-gate-slice2.log`).
- **Fail-capable e2e** (`ports/_shared/evidence/moreoverlays-e2e/`, box x 256..1024,
  y 108..468 for chunk legs and y 216..468 for light legs): `e2e.log` ends **PASS + EXIT:0**.
  Chunk legs unchanged (none 0/0/0, corners 232/0/0, grid 2676/1948/602, regions 592/0/0,
  none-again 0/0/0). Light legs: `light-cross-dark` **red 2137**, `light-cross-lit` **0/0/0**,
  `light-number-lit` **green 1699**; parsed game-log readout `Light Overlay: NUMBER` after two
  F7 taps. The unmodded control showed 0/0/0 on all three light legs and named no mode.
  `e2e-selftest.log` ends **FAIL + EXIT:1** with **18 inverted assertions rejected**.
  `check-e2e-logs.py moreoverlays-e2e --strict` → `logs=2 ok=2 missing-exit=0 bad-exit=0`.
- Harness facts worth keeping: the sealed room must be at x/z 8 (already-loaded chunks) —
  a far-away `ctl tp` is silently refused; the scan's `replaceable` filter removes wall cells
  that would otherwise get dark crosses; a recipe-unlock toast overlaps the old sample box.

## Verification — slice 3 / config reader (held at 0.1.1; game half blocked)

- **Gate:** PASS — `ConfigFiles::{read,write}` in `host/config.rs:50` and
  `content/config_files.rs:18-37`, `#[access(WorldOnly)]` render-hook call proven in slice 2.
- **Red first:** `sdk-test-red-slice3.log`, **19 passed / 5 failed**, stub `parse_config` returned
  the defaults; verbatim failures: `config_reads_spawn_safe_color_from_file` (left `65280`, right
  `255`), `config_clamps_save_level_to_the_jar_range` (left `1`, right `15`),
  `config_reads_chunkbounds_and_render_colours` (left `1`, right `2`),
  `config_reads_numbers_and_scan_ranges` (`spawn_numbers=true must be read`),
  `number_mode_uses_the_configured_safe_colour`. Green (`sdk-test.log`, regenerated after the final
  build): **24 passed / 0 failed**; `clippy-slice3.log` 0 warnings exit 0; `fmt-slice3.log` exit 0.
- **Check:** `check-slice3.log` — **"Made for 0a875da"**, 77 API items, 2 hooks.
- **Build:** two `cargo horizon-mod build` runs (`build-slice3-a.log`, `build-slice3-b.log`) are
  **cmp byte-identical**. Package at the port root: `moreoverlays.hmod`, **18,481 B**, SHA-256
  **`3c9dd18ad9416eec69a09732892868a12b54405355a4d4d242932840571f220c`**, **8 entries**, no
  `Cargo.lock`. The version was deliberately **not** bumped: the game half is blocked, so the
  slice is held at 0.1.1.
- **Both `fits` with full 40-hex shas** via `HORIZON_SDK_BASE=ports/_shared/sdk` (release API 404):
  `0a875da91dbb0fdcb7ba8c42c11341aa229af51a` → **`0a875da  made for`** (`fits.log`);
  `0b14f8acfd97fa2c750e42795249dcc981178ca4` → **`0b14f8a  fits`** (`fits-other.log`). The first
  attempt was red because a private struct named `Config` collided with a type in the other build;
  renaming it to `OverlayConfig` removed the collision without changing behaviour.
- **Package gate:** `verify-sdk-package.py moreoverlays` → **1/1**, every row ok including
  "package matches the tree".
- **Fail-capable harness, no green game leg.** `launcher-game.sh build moreoverlays` was retried
  four times (`launcher-build-slice3.log`, `-retry2/3.log`); every time it stopped before compiling
  with the verbatim error:
  `error: The mod tools for the Nov 20 update were refused: missing SDK assets: runtime-x86_64-unknown-linux-gnu.tar.xz`
  (`launcher-game.sh: horizon-launcher native-build failed for moreoverlays 10`). This is the
  campaign-wide outage also recorded in `smithingtemplateviewer/notes.md`; the orchestrator
  confirmed no valid copy of the asset exists. **No 0.1.1/0.1.2 game leg of this config slice ran;
  nothing in-game is claimed green.** The harness was still run against the *previous* exported
  0.1.1 game in a separate evidence dir: `moreoverlays-e2e-slice3/e2e-against-0.1.1.log` keeps the
  two existing families green (corners 232 red; grid 2676/1948/602; light-cross-dark 3168 red,
  light-cross-lit 0, light-number-lit 1699 green) and **fails** the new config leg
  (`config-cfg: red 0 green 0 blue 0`, `FAIL: config-cfg blue: expected at least 25 overlay pixels,
  got 0`, `EXIT:1`) — so the new assertion demonstrably inverts. The
  `e2e-selftest-against-0.1.1.log` also ends `EXIT:1`.
  `check-e2e-logs.py moreoverlays-e2e-slice3 --strict` → `logs=2 ok=2 missing-exit=0 bad-exit=0`.
  These are negative/blocked legs, **not** a green gameplay result.

## Verification — slice 4 / 0.1.2 at pin `11cd443` (2026-12-09, all evidence re-read)

### Re-cut

`ports/tools/repin-port.sh moreoverlays --bump patch --apply` moved the manifest from
`0a875da` to `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` (targeted line edit: the hand-wrapped
`description` is byte-identical), raised `version` `0.1.1` → `0.1.2`, staged `.horizon/sdk/`
from `ports/_shared/sdk/11cd443/` and dropped the two retired-pin download caches. Evidence
`ports/_shared/evidence/moreoverlays/repin-11cd443/`.

### Slice 4 — the config writer and the live reload (the family `## Next slice` named)

**Family:** the mod now writes its own `config/moreoverlays/config.cfg` from the jar's defaults when
none exists, and re-reads that file while the game runs, so an edit made mid-game takes effect
without a relaunch.

**Gate (as the previous `## Next slice` required):** PASS. `client_tick_post` is stamped
(`surface.json` hooks[139], side **client**, contract **listen**, NeoForge `ClientTickEvent.Post`);
`ConfigFiles::{read,write,stat}` are in `horizon-mod-vocab/src/content/config_files.rs`
(`stat` returns `ConfigStat { kind, len, modified_millis }`). No `blocked(...)` stop was needed.

**Rule (pure, `runtime.rs`):** `FileStamp` + `reload_decision(previous, current)`:
`Keep` when the file is gone either side or the stamp is identical, `Read` on first sighting, on a
length change **and on a same-length rewrite decided by `modified_millis`** (the e2e's
`0x00FF00`→`0x0000FF` edit keeps the length, so a length-only check would miss it);
`should_stat(tick, interval)` paces the poll on the jar's `light.update_interval_frames` and
starts at `tick == interval`, not `0`. `config_text(&OverlayConfig)` writes all 19 keys the reader
consumes.

**TDD:** red first — `reload_is_paced_by_the_jars_update_interval` failed on
`should_stat(0, 10)` returning `true` (0 is a multiple of 10), which would have stat'd on the very
first tick after the loader's own read. Fix: `tick >= interval && tick.is_multiple_of(interval)`.
Green: **33 passed / 0 failed** (`unit-slice4-green.log`, `unit-slice4-glue.log`).

### Gates at the pin

- **Unit:** 33 passed / 0 failed, no warnings.
- **Clippy:** `cargo clippy --all-targets -- -D warnings` exit 0, **0 warnings** (`clippy-slice4.log`).
- **fmt:** `cargo fmt` exit 0 (`fmt-slice4.log`).
- **Check:** `check-slice4.log` — **"Made for 11cd443"**, **94 API items** (up from 77: +3 hooks,
  +2 types, +3 methods), 3 hooks (input_key, client_tick_post, render_level_stage).
- **Fits:** `fits-slice4.log` — **`11cd443  made for`**.
- Both run with `HORIZON_SDK_BASE=ports/_shared/sdk/11cd443/channel` (the release path 404s).

### Package

`moreoverlays.hmod`, **22,582 B**, SHA-256
**`564ed023b56b5124c2976d313e7739d7d55014f008a08e127ff60920bde3cdfe`**, **8 entries**, no
`Cargo.lock` (R9/R10 — the build packs one for its `[dependencies]` probe, so it is stripped from
the delivered archive; `runtime byte-identical` and `package matches the tree` both ok).

### Fail-capable in-game proof (two legs, `ports/_shared/evidence/moreoverlays/repin-11cd443/e2e/`)

Default leg `e2e.log` → **`PASS:` × 3 + `EXIT:0`**:
- chunk modes unchanged (none/corners/grid/regions/none-again; parsed `Chunk Border Overlay: GRID`);
- light overlay unchanged (dark crosses, none once lit, green numbers; parsed `Light Overlay: NUMBER`);
- **new config leg** `config-cfg`: parsed PNG blue **1207**, green **0** — the lit number drew in the
  file's `0x0000FF`, with no default-green pixel. Unmodded control `config-control-cfg`: **0/0/0/0**.

Counterfactual `SELFTEST=1` → **`FAIL:` + `EXIT:1`**, **20 inverted assertions rejected**, the new
one included: `config-selftest-cfg blue: expected the inverted (absent) pixels, got 1207 >= 25`.

`check-e2e-logs.py moreoverlays --strict` → **`logs=2 ok=2 missing-exit=0 bad-exit=0`**.
`check-skills.py --notes ports/moreoverlays --strict` → **PASS**.

### Screenshot (opened with the `read` tool, not only counted)

`e2e/config-cfg.png`: looking down into the sealed stone light room, rows of **blue seven-segment
digit outlines** drawn flat on the lit floor tiles, no green anywhere, dark tiles bare on the side
away from the ceiling glowstone. `e2e/config-control-cfg.png`: the same room, same glowstone, same
two F7 taps — **no digit outlines at all**, only stone and the tutorial toast. The image and the
parsed count agree (1207 blue vs 0).

### Upstream defects fixed / harness corrections

The first default leg failed at `config-cfg blue: expected at least 25, got 0`. The game log proved
the mod was right (`config loaded render_spawnSafeColor=0x0000FF`) and the harness was wrong:
`config_leg` never lit the room, and the jar's `NumberOverlayRenderer` **skips a cell whose block
light is 0**, so a sealed dark room draws no numbers in any colour. `light_phases` already placed a
glowstone before its number check; `config_leg` now does the same. This is a harness correction, not
a behaviour change — and it is why slice 3's config leg could never have passed.

### Tool note (not worked around)

`verify-sdk-package.py moreoverlays` → **10/11 rows ok**, the single FAIL being its `check` row:
line 195 looks for `bytes, SHA-256` / `native-mod, format` / `no code: content only` in a
`*check*.log`, but the pin's `check` prints none of those for a native `.hmod` — it prints
`Made for 11cd443`, which the tool accepts only for the `fits` row. The check itself exited 0 and
names the pin (`check-slice4.log`). Recorded in `verify-sdk-package.log`; the log was not edited to
satisfy the marker.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**Family:** the light overlay's **scan volume** — the two `light.*range` settings the config already
reads but the renderer does not yet honour. Gap line, from this slice's own record:
`Radius of the per-frame light scan around the camera, in blocks. The jar scans a larger volume
(hrange 16); this is the visible window, and it keeps the number of host light reads per frame modest.`
The jar's `LightScannerBase` scans `uprange`×`downrange`×`hrange` (defaults 4/16/16); the port
hard-codes `LIGHT_SCAN_RADIUS = 6` in one axis and one layer.

**Why it fits the tier:** `client`, same `render_level_stage` + parsed-screenshot oracle as the four
delivered families, and the settings are *already parsed* (`OverlayConfig::{uprange,downrange,hrange}`)
— this slice only has to spend them. No new SDK surface: the scan already calls
`LevelRef::brightness` per cell, so widening is a loop-bounds change with a cost the slice must
measure, not assume.

**Gate first:** no new grep is needed for API (the scan path is proven in game four times); the gate
this slice needs is a **cost** one — count host light reads per frame at the jar's defaults and at
the current radius, and refuse a scan whose read count would stall a frame. If the widened scan
names any symbol the pin lacks, stop `blocked(<symbol>)` with the grep.

**In-game assertion that would prove it:** in the sealed dark room, set
`light.hrange=12` in the running config (the live reload delivers it) and assert a dark cross appears
at a cell **9–12 blocks** from the camera that has **none** at `light.hrange=6` — same room, same
frame, only the setting changed. A `SELFTEST=1` leg expecting the far cross to be absent ends
`EXIT:1`. Keep the two legs' parsed counts in the evidence.

**Also still open (carry forward, do not silently drop):** JEI item search / slot highlight stays
`not ported` (Horizon has no JEI and no oracle for a foreign GUI); the config **screen** GUI stays
`not ported` (only the file is read and written — this slice added the writer and the live reload,
not a screen); `ignoreLayer`/`ignoreSpawnList`/`simpleCheck` are parsed and written but the scan does
not yet act on them, which belongs with the scan-volume slice above.
