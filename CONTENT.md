# Content inventory — moreoverlays

This is a **code-only** mod: the upstream jar ships no blocks, items, models, textures, lang,
recipes, loot tables or worldgen data of its own, so this package carries no `assets/` or `data/`
tree. The package root is the mod root:

| Path | What |
|---|---|
| `horizon-mod.toml` | the manifest and identity: id, version, api, side, `[native]` pin |
| `Cargo.toml` | one crate; its only dependency is `horizon-mod-api` from the fetched SDK |
| `src/lib.rs` | the one `impl Hooks`: `input_key`, `client_tick_post`, `render_level_stage` |
| `src/runtime.rs` | the pure rules: chunk-boundary line planning, the light/spawn mode rule, the config parser/writer, the scan volume, its frame budget and its update cadence |
| `src/support.rs` | the client glue: key toggles, live config reload, the budgeted light scan, world-line submission |
| `LICENSE` | the MIT licence text |
| `tools/e2e.sh`, `tools/png_counts.py` | the in-game harness and its PNG pixel counter |

Everything the mod adds to the game is behaviour; there is no content inventory beyond the code.
