# More Overlays Updated — Horizon port

A clean-room Rust rewrite of More Overlays Updated 1.24.2 (MIT; original authors
feldim2425 and RiDGo8) for Minecraft Java 26.3 at the campaign pin
`7ec3f5b46c2cd06bff377e8080bffef3e7edff19`.

Version 0.1.6 carries two client renderers, both drawn through the SDK's
`render_level_stage` hook. Their settings come from the package's own config file
`config/moreoverlays/config.cfg` (the jar's key names, `key=value` lines), read
with `host.config_files()` and re-read live while the game runs; a missing file is
written from the jar's measured defaults:

- **chunk-boundary overlay** — four modes (`NONE`, `CORNERS`, `GRID`, `REGIONS`)
  toggled with the jar's F9 key; edge red `0xFF0000`, grid green `0x00FF00`,
  middle yellow `0xFFFF00`.
- **light / mob-spawn overlay** — F7 cycles off → crosses → numbers. Each cell's
  stored block and sky light is read with `LevelRef::brightness` (Side: both) and
  classified by the jar's `getSpawnModeAt` rule: a lit cell is safe (no cross /
  green number), a dark cell with sky light is a night spawn (yellow), and a dark
  cell without sky light spawns always (red). The scan covers the jar's
  configured volume — `light.uprange`/`downrange`/`hrange` with the jar's
  behind-the-player clamp — spread over frames by a measured read budget. A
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
  cell therefore stops its cross. The placement gate stays the port's
  approximation (`blocked(no-entity-type-dimensions)`).

The file also carries `light.saveLevel`, `rendersettings.spawn_numbers`, the
`render_*Color` values and `chunkbounds.radius`/`middle`; every number is clamped
to a declared range. Because no config GUI is ported, F7's three-state cycle is
how both shipped renderers stay reachable; the jar itself chooses cross/number
via `spawn_numbers`. The JEI item-search overlay and the config screen remain
unported.

Build and proof: the hosted GitHub Actions pipeline
(`ports/tools/gh-slice.sh prepare/dispatch/watch-bg/await/mirror` on
`test/github-actions-moreoverlays`) runs fmt, clippy, the unit tests, the package
build (twice, byte-identical), `cargo horizon-mod check`/`fits`, and
`tools/e2e.sh` (offscreen, fail-capable screenshot pixel diff with an unmodded
control and a `SELFTEST=1` inversion). The delivered package's size, sha256 and
the green run are recorded in `RECEIPT.md`.

Publication state: the registry `horizon-rust/horizon-mods` (GitHub) carries
this id on `main` at 0.1.3, and PR #2905 "Update moreoverlays 0.1.5" is open
with the next record; this port's agent makes no registry or PR call. Current
version: 0.1.6.
