# More Overlays Updated — Horizon port

A clean-room Rust rewrite of More Overlays Updated 1.24.2 (MIT; original authors
feldim2425 and RiDGo8) for Minecraft Java 26.4.1 at the campaign pin
`ee172b7b26ebc080a62d0914363e5e3c4de68c84`.

Version 0.1.29 carries two client renderers, both drawn through the SDK's
`render_level_stage` hook. Their settings come from the package's own config file
`config/moreoverlays/config.cfg` (the jar's key names, `key=value` lines), read
with `host.config_files()` and re-read live while the game runs; a missing file is
written from the jar's measured defaults. The jar's own TOML paths are accepted
as aliases too: the `[lightoverlay]`, `[chunkbounds]` and `[rendersettings]`
table headers with their bare keys, and the dotted forms
(`lightoverlay.saveLevel`/`hrange`/…, `rendersettings.spawn_always_color`,
`spawn_night_color`, `spawn_safe_color`, `chunk_edge_color`, `chunk_grid_color`,
`chunk_mid_color`), so a pack carrying the Java mod's file keeps its values:

- **chunk-boundary overlay** — four modes (`NONE`, `CORNERS`, `GRID`, `REGIONS`)
  toggled with the jar's F9 key; edge red `0xFF0000`, grid green `0x00FF00`,
  middle yellow `0xFFFF00`, each read from the config
  (`render_chunkEdgeColor`/`GridColor`/`MiddleColor` or the jar's
  `[rendersettings]` `chunk_edge_color`/`chunk_grid_color`/`chunk_mid_color`).
  As the jar's `ChunkBoundsRenderer` does, the radius lattice
  (`chunkbounds.radius` chunks of `renderEdge` boundary around the current
  chunk) and the yellow middle cross (`chunkbounds.middle`) are drawn in
  **every** mode, before the mode switch; `GRID` then paints the current
  chunk's four boundaries in the green `renderGrid` colour, `CORNERS` its
  corner legs, `REGIONS` the 512-block region borders, and
  `rendersettings.chunk_line_thick` doubles every line width. Every line is
  the jar's vertical segment, not a flattened horizontal one: the lattice
  posts and the middle marker span `min(minY, 0)..levelHeight`, the current
  chunk's grid boundary `minY..maxY`, all centred on the truncated
  `Player.getY()` of the feet (a bottom slab keeps it) with `levelHeight` the
  level's own height. The parsed `chunk spans` readback names both spans; the
  parsed plane stays the jar's y for the corner legs and region borders,
  which are still drawn flat.
- **light / mob-spawn overlay** — F7 toggles it on and off (the jar's one
  `enabled` flag; as in the jar, the action bar says "Light Overlay Enabled/Disabled"),
  and `rendersettings.spawn_numbers` selects its renderer: crosses, or numbers
  (the port's parsed readback names the state `OFF`/`CROSS`/`NUMBER`). Each
  cell's stored block and sky light is read with `LevelRef::brightness` (Side: both) and
  classified by the jar's `getSpawnModeAt` rule: a lit cell is safe (no cross /
  green number), a dark cell with sky light is a night spawn (yellow), and a dark
  cell without sky light spawns always (red). The scan covers the jar's
  configured volume — `light.uprange`/`downrange`/`hrange` with the jar's
  behind-the-player clamp — spread over frames by a measured read budget. A pass
  starts on the jar's own cadence (`LightOverlayHandler.onClientTick`): one scan
  every `max(1, light.update_interval_frames)` client ticks, at once when the
  player moved a block or turned more than 15 degrees, and the tick counter
  restarts when F7 enables the overlay. As the jar's `onClientTick` does, the
  cadence is skipped while a pause screen is open: the open screen's identity is
  read with `ClientHost::current_screen()` and tested with 26.4.1's
  `Screen.isPauseScreen` table (true by default; the container screens, chat,
  death, the game-mode switcher, social interactions, the win screen and
  Horizon's over-the-world screens override it false), not the applied pause
  state, so the overlay keeps scanning in the inventory and stops in the pause
  menu. The parsed pause readback carries the jar's tick counter
  (`ticks=<n>`): it stands still while a pause screen is open and runs in the
  inventory, so a paused entry/exit pair reads the same value while the
  inventory's pair rises. A
  cell's collision test is the jar's exact `checkCollision`: the cell and its
  headroom must not be full blocks, and its `TEST_BB` middle column
  (`0.3..0.7`, one block tall) and its one-block-up copy are walked with
  `LevelRef::has_collisions` and tested for liquid with
  `LevelRef::fluid_shape` (a non-empty shape is a fluid), so water or a snow
  layer at a cell stops its cross. `light.ignoreLayer` skips the headroom half,
  as the jar does. The two below-block tests are exact too:
  `Level.isEmptyBlock(below)` over the three air blocks, and
  `containsAnyLiquid(new AABB(below))` over its inclusive floored 2x2x2 cells,
  each read with `LevelRef::fluid_shape`; a waterlogged slab under a spawnable
  cell therefore stops its cross. The block light is tested before all of those
  vetoes, as the jar's `getSpawnModeAt` returns Safe first: a cell whose block
  light reaches `saveLevel` keeps its number over a liquid or under a ceiling.
  The placement gate is the jar's `ON_GROUND` test for every summonable
  monster type, or the zombie alone under `light.simpleCheck`: the block below
  must be a valid spawn surface for the type (`BlockStates::is_valid_spawn`),
  the feet cell and the headroom must be valid empty-spawn blocks (not a full
  cube and holding no fluid: `block_collision` + `fluid_shape`), and the type's
  spawn AABB, built from its registered dimensions
  (`ItemsHost::entity_type_dimensions`, scaled as `EntityType.getSpawnAABB`
  does), must be collision-free. The signal-source, prevent-tag and
  burning-block conjuncts of the pin's empty-spawn rule have no host read (a
  recorded approximation). The parsed `light pass veto` line names the new
  `empty=<n>` counter. `/moreoverlays dims <entity>` prints a type's
  registered width/height/eye height and `/moreoverlays placement <entity>
  [x y z]` prints the box, both halves and the answer. The spawn-list gate is the
  jar's `shouldCheck`: the client biome and its MONSTER spawner count are read
  (`LevelRef::client_biome` / `biome_spawners`) into a parsed
  `biome=<id> monsters=<n> shouldCheck=<bool>` readback. On a client it always
  answers true, exactly as the jar returns before it reads the setting, so
  `light.ignoreSpawnList` cannot change what a client draws. The number renderer keeps its own
  cell set, as the jar's `NumberOverlayRenderer` does: it iterates the full
  `hrange` square without the behind-the-player clamp, keeps a non-full cell
  whose block below has a sturdy top face, and draws its block-light value when
  the light is non-zero or the scanner cached the cell (a cached dark cell
  draws `0`), without the collision, below-block or placement vetoes. Both
  passes are centred on the player's feet cell (`Player.blockPosition`, the
  floored feet position), not on the camera's eye cell: the number renderer
  and the light scanner take one origin from the same rule.

Both toggles announce on the action bar as the jar does: F9 shows "Chunk Border
Overlay: <MODE>" in red and F7 "Light Overlay Enabled/Disabled" in yellow, through
the pin's `ClientHost::show_action_bar`.

The file also carries `light.saveLevel`, `rendersettings.spawn_numbers`, the
`render_*Color` values and `chunkbounds.radius`/`middle`; every number is clamped
to a declared range. `rendersettings.spawn_number_scale` (the jar declares 0.07
within 0.005..0.5) sizes the number glyphs at the jar's nine-pixel font line
times the setting, and `rendersettings.spawn_line_width` (declared 2.0, read as
the jar's fractional double within 0.0..1.7976931348623157E308, saturated at the
platform's f32 ceiling, drawn at the smallest renderable width for the jar's
zero and bounded at 4096 px where a line already covers the view) is the
world-line width of the cross renderer (a number keeps a fixed stroke: the jar draws it with its Font and never reads the setting); the
parsed `config loaded` line names every adopted value (the three spawn colours, the three chunk colours, the number scale, the line width and the three chunk settings). F7 toggles the light overlay on and off (the jar's one enabled flag) and `rendersettings.spawn_numbers` chooses which of the two shipped renderers draws. `/moreoverlays config` opens the jar's config screen: the pin's mod screen (`ClientHost::mod_screen_open`) with the jar's three ported categories (Light Overlay, Chunk Boundaries, Render Settings) as pages of real widgets (`mod_api::client::widgets`). A row edits a draft and Save is the only writer, exactly as the jar's `ConfigScreen.save` is, with Undo back to the file's baseline and Reset to the jar's defaults. The JEI item-search overlay remains unported.

Build and proof: the hosted GitHub Actions pipeline
(`ports/tools/gh-slice.sh prepare/dispatch/watch-bg/await/mirror` on
`test/github-actions-moreoverlays`) runs fmt, clippy, the unit tests, the package
build (twice, byte-identical), `cargo horizon-mod check`/`fits`, and
`tools/e2e.sh` (offscreen, fail-capable screenshot pixel diff with an unmodded
control and a `SELFTEST=1` inversion). The delivered package's size, sha256 and
the green run are recorded in `RECEIPT.md`.

Publication state: the registry `horizon-rust/horizon-mods` (GitHub) carries
this id on `main` with 0.1.28 as its newest record and no open `submit/`
request for it; 0.1.29 is this slice and is not yet published. This port's agent
makes no registry or PR call.
Current version: 0.1.29.
