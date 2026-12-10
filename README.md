# More Overlays Updated — Horizon port

A clean-room Rust rewrite of More Overlays Updated 1.24.2 (MIT; original authors
feldim2425 and RiDGo8) for Minecraft Java 26.3 at the campaign pin
`0a875da91dbb0fdcb7ba8c42c11341aa229af51a`.

Version 0.1.1 carries two client renderers, both drawn through the SDK's
`render_level_stage` hook. Their settings come from the package's own config file
`config/moreoverlays/config.cfg` (the jar's key names, `key=value` lines), read
once with `host.config_files()`; a missing file keeps the jar's measured defaults:

- **chunk-boundary overlay** — four modes (`NONE`, `CORNERS`, `GRID`, `REGIONS`)
  toggled with the jar's F9 key; edge red `0xFF0000`, grid green `0x00FF00`,
  middle yellow `0xFFFF00`.
- **light / mob-spawn overlay** — F7 cycles off → crosses → numbers. Each
  nearby cell's stored block and sky light is read with `LevelRef::brightness`
  (Side: both) and classified by the jar's `getSpawnModeAt` rule: a lit cell is
  safe (no cross / green number), a dark cell with sky light is a night spawn
  (yellow), and a dark cell without sky light spawns always (red). The jar's
  `spawn_always_color` `0xFF0000`, `spawn_night_color` `0xFFFF00` and
  `spawn_safe_color` `0x00FF00` are the defaults, overridable in the file.

The file also carries `light.saveLevel`, the `light.*range` settings,
`rendersettings.spawn_numbers`, the `render_*Color` values and
`chunkbounds.radius`/`middle`; every number is clamped to the range the jar's
`Config.class` declares. Because no config GUI is ported, F7's three-state cycle
is how both shipped renderers stay reachable; the jar itself chooses cross/number
via `spawn_numbers`. The JEI item-search overlay and the config screen remain
unported.

Build and check: `cargo horizon-mod check`, `cargo test`, `cargo clippy --all-targets -- -D
warnings`, `cargo fmt --check`, then `cargo horizon-mod build`. In-game proof:
`tools/e2e.sh` (offscreen, fail-capable screenshot pixel diff with an unmodded
control and a `SELFTEST=1` inversion).

The package is verified-but-held: upstream `horizon-rust/horizon-mods` answers
HTTP 404, so no registry or PR call is made by this port's agent.
