//! Client glue: the F9 toggle and the world-line submission.
//!
//! The game calls [`on_key`] on a key press and [`draw`] once per world render
//! stage. Both stay thin: every rule and every number lives in [`crate::runtime`].

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

use mod_api::{
    ClientHost, ConfigPath, HostBlockStates, InputKeyEvent, KeyAction, LightLayer,
    RenderLevelStage, RenderLevelStageEvent, WorldDepth, WorldLine,
};

use crate::runtime::{
    ChunkConfig, FileStamp, LightConfig, LightSample, OverlayConfig, Reload, RenderMode,
    config_text, opaque, parse_config, plan_light, plan_lines, reload_decision, should_stat,
};

/// The package's own config file, in the mod's folder of the game's `config/`
/// folder (`config/moreoverlays/config.cfg`). A checked relative path owned by
/// this mod; a missing or unreadable file leaves the jar's defaults in force.
const CONFIG_FILE: &str = "moreoverlays/config.cfg";

/// The mode is client-only state, so one atomic byte is enough (there is one
/// local player per client process). The jar also keeps it in one static.
static MODE: AtomicU8 = AtomicU8::new(0);

/// The light-overlay state, also one atomic byte: 0 = off, 1 = crosses,
/// 2 = numbers. The jar's `enabled` flag is a plain bool and the cross/number
/// choice is a config value; with no config GUI ported, repeated F7 presses
/// cycle the two shipped renderers so both remain reachable and provable.
static LIGHT_MODE: AtomicU8 = AtomicU8::new(0);

/// Radius of the per-frame light scan around the camera, in blocks. The jar
/// scans a larger volume (`hrange` 16); this is the visible window, and it
/// keeps the number of host light reads per frame modest.
const LIGHT_SCAN_RADIUS: i32 = 6;

/// The live config. The jar re-reads its file on a poll; this port does the
/// same from `client_tick_post`, so an edit made while the game runs takes
/// effect without a relaunch.
///
/// `OverlayConfig` is `Copy` and small, so it is stored whole behind a mutex
/// that is only ever held for a store or a load — never across a filesystem
/// call, and never by the render hook while the tick hook reads the file. The
/// render hook takes the lock for the length of one copy, which is what keeps a
/// frame from tearing two different configs together.
static LIVE: Mutex<Option<OverlayConfig>> = Mutex::new(None);

/// The client tick counter, and the stamp of the file the live values came from.
static TICKS: AtomicU64 = AtomicU64::new(0);
static SEEN: Mutex<Option<FileStamp>> = Mutex::new(None);

/// The config the render hook draws with, or the jar's defaults before the
/// first tick has read the file.
fn live_config() -> OverlayConfig {
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or_default()
}

/// The live values as the light renderer's config.
fn light_config(cfg: &OverlayConfig, numbers: bool) -> LightConfig {
    LightConfig {
        numbers: cfg.spawn_numbers || numbers,
        save_level: cfg.save_level,
        line_width: cfg.spawn_line_width,
        always_color: opaque(cfg.spawn_always_color),
        night_color: opaque(cfg.spawn_night_color),
        safe_color: opaque(cfg.spawn_safe_color),
    }
}

fn chunk_config(cfg: &OverlayConfig) -> ChunkConfig {
    ChunkConfig {
        edge_radius: cfg.edge_radius,
        show_middle: cfg.show_middle,
        thick: cfg.chunk_line_thick,
    }
}

fn config_path() -> ConfigPath {
    ConfigPath::new(CONFIG_FILE).expect("the checked constant config path")
}

/// Remember the stamp the live values came from, so the next poll can tell an
/// edit from no edit.
fn remember(stamp: Option<FileStamp>) {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = stamp;
}

fn remembered() -> Option<FileStamp> {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Read the file and adopt it. A missing file is the jar's "use the defaults"
/// case; with `write_when_missing` the mod writes its own file there first, so
/// a user has something to edit (the root directory is made by the service).
fn load_config(host: &dyn ClientHost, write_when_missing: bool) {
    let path = config_path();
    let files = host.config_files();
    match files.read(&path) {
        Ok(bytes) => {
            let parsed = parse_config(&String::from_utf8_lossy(&bytes));
            *LIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(parsed);
            remember(files.stat(&path).ok().flatten().map(stamp_of));
            println!(
                "moreoverlays: config loaded render_spawnSafeColor=0x{:06X}",
                parsed.spawn_safe_color
            );
        }
        Err(_) => {
            let defaults = OverlayConfig::default();
            *LIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(defaults);
            if write_when_missing
                && files
                    .write(&path, config_text(&defaults).as_bytes())
                    .is_ok()
            {
                // The written file becomes the baseline: the first poll must
                // not treat our own write as a user edit.
                remember(files.stat(&path).ok().flatten().map(stamp_of));
            }
            println!(
                "moreoverlays: config defaults render_spawnSafeColor=0x{:06X}",
                defaults.spawn_safe_color
            );
        }
    }
}

fn stamp_of(stat: mod_api::ConfigStat) -> FileStamp {
    FileStamp {
        len: stat.len,
        modified_millis: stat.modified_millis,
    }
}

/// The initial read, done once from whichever hook runs first.
fn ensure_loaded(host: &dyn ClientHost) {
    if LIVE.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        load_config(host, true);
    }
}

/// The live-reload poll, called from `client_tick_post`. The jar re-reads on
/// `light.update_interval_frames`; this does the same and only reads when the
/// file's stamp moved, so the steady state is one `stat` per interval and no
/// reads at all. Reading a half-written file cannot zero the overlay: the
/// parser keeps the defaults for any line it cannot read.
pub fn on_client_tick(host: &mut dyn ClientHost) {
    if !host.on("moreoverlays") {
        return;
    }
    let tick = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    ensure_loaded(host);
    let interval = live_config().update_interval_frames;
    if !should_stat(tick, interval) {
        return;
    }
    let path = config_path();
    let current = host
        .config_files()
        .stat(&path)
        .ok()
        .flatten()
        .map(stamp_of);
    if reload_decision(remembered(), current) == Reload::Read {
        load_config(host, false);
        println!("moreoverlays: config reloaded live");
    }
}

fn encode(mode: RenderMode) -> u8 {
    match mode {
        RenderMode::None => 0,
        RenderMode::Corners => 1,
        RenderMode::Grid => 2,
        RenderMode::Regions => 3,
    }
}

fn decode(value: u8) -> RenderMode {
    match value {
        1 => RenderMode::Corners,
        2 => RenderMode::Grid,
        3 => RenderMode::Regions,
        _ => RenderMode::None,
    }
}

/// The jar's `KeyBindings.chunkBoundsKeyMapping` is GLFW key 298 = F9, and
/// `ClientRegistrationHandler.checkAndToggleKeyMappings` advances the mode on
/// its press. Release and OS repeat do not toggle.
pub fn on_key(host: &mut dyn ClientHost, event: &InputKeyEvent<'_>) {
    if !host.on("moreoverlays") || event.action != KeyAction::Press {
        return;
    }
    // The SDK reports vanilla's physical name (`key.keyboard.f9`), while the
    // jar's own constant is GLFW 298. Accept both so the toggle is driven by
    // real key presses and by the control socket's synthetic ones.
    if event.raw_code != 298 && !event.key.eq_ignore_ascii_case("key.keyboard.f9") {
        return;
    }
    let next = decode(MODE.load(Ordering::Relaxed)).next();
    MODE.store(encode(next), Ordering::Relaxed);
    // Same shape as the jar's action bar line ("Chunk Border Overlay: <MODE>"):
    // a native mod cannot write the local player's action bar from a client
    // hook, so the game log is the parsed readback the e2e asserts on.
    println!("moreoverlays: Chunk Border Overlay: {}", next.as_str());
}

/// F7 (GLFW 296) toggles the jar's light overlay. The three-state cycle makes
/// both of the jar's renderers reachable without the unported config screen.
pub fn on_light_key(host: &dyn ClientHost, event: &InputKeyEvent<'_>) {
    if !host.on("moreoverlays") || event.action != KeyAction::Press {
        return;
    }
    if event.raw_code != 296 && !event.key.eq_ignore_ascii_case("key.keyboard.f7") {
        return;
    }
    let next = (LIGHT_MODE.load(Ordering::Relaxed) + 1) % 3;
    LIGHT_MODE.store(next, Ordering::Relaxed);
    let name = match next {
        0 => "OFF",
        1 => "CROSS",
        _ => "NUMBER",
    };
    println!("moreoverlays: Light Overlay: {name}");
}

/// Read the two stored light layers of each nearby cell from the client's copy
/// of the level. `LevelRef::brightness` is Side: both and WorldOnly, so it is
/// callable from a render hook; a position the client has not loaded reads
/// `None` and is skipped.
fn scan_light(host: &dyn ClientHost, camera: [f64; 3]) -> Vec<LightSample> {
    let Some(level) = host.level(host.dimension()) else {
        return Vec::new();
    };
    let cx = camera[0].floor() as i32;
    // The spawnable air cells sit one layer below the eye.
    let cy = camera[1].floor() as i32 - 1;
    let cz = camera[2].floor() as i32;
    let mut out =
        Vec::with_capacity(((2 * LIGHT_SCAN_RADIUS + 1) * (2 * LIGHT_SCAN_RADIUS + 1)) as usize);
    for dx in -LIGHT_SCAN_RADIUS..=LIGHT_SCAN_RADIUS {
        for dz in -LIGHT_SCAN_RADIUS..=LIGHT_SCAN_RADIUS {
            let pos = [cx + dx, cy, cz + dz];
            // The jar's getSpawnModeAt only marks cells a mob could occupy;
            // a solid wall never gets a cross. `replaceable` is the SDK's
            // canBeReplaced() read (air, grass, water, snow layers).
            let Some(state) = level.block_state(host, pos) else {
                continue;
            };
            if !host.block_states().replaceable(state).unwrap_or(false) {
                continue;
            }
            let (Some(block), Some(sky)) = (
                level.brightness(host, LightLayer::Block, pos),
                level.brightness(host, LightLayer::Sky, pos),
            ) else {
                continue;
            };
            out.push(LightSample {
                x: pos[0],
                y: pos[1],
                z: pos[2],
                block,
                sky,
            });
        }
    }
    out
}

/// Turn the runtime's plain lines into SDK world lines and submit them with
/// depth disabled, so the overlay is visible through the floor and walls.
fn submit(event: &mut RenderLevelStageEvent<'_>, planned: Vec<crate::runtime::Line>) {
    if planned.is_empty() {
        return;
    }
    let lines: Vec<WorldLine> = planned
        .into_iter()
        .map(|line| {
            WorldLine::new(
                line.from,
                line.to,
                line.color,
                line.width,
                WorldDepth::ThroughWalls,
            )
        })
        .collect();
    // A refused batch (capacity/non-finite) leaves the view unchanged; the
    // runtime rule guarantees finite, bounded endpoints, so failure is inert.
    let _ = event.draw.lines(&lines);
}

/// Submit the current mode's world lines at the stage where the jar draws
/// (`RenderLevelStageEvent.Stage.AFTER_PARTICLES` maps to Horizon's
/// `AfterTranslucentBlocks`). Depth is disabled so the whole grid is visible.
pub fn draw(host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
    if event.stage != RenderLevelStage::AfterTranslucentBlocks {
        return;
    }

    // The tick hook owns the file I/O; here the live values are only copied,
    // so a frame never waits on the filesystem.
    ensure_loaded(host);
    let cfg = live_config();
    let mode = decode(MODE.load(Ordering::Relaxed));
    if mode != RenderMode::None {
        submit(event, plan_lines(mode, event.view.camera, chunk_config(&cfg), 48.0));
    }

    let light_mode = LIGHT_MODE.load(Ordering::Relaxed);
    if light_mode == 0 {
        return;
    }
    // F7's second stop reaches the number renderer even when the file asks for
    // crosses, so both shipped renderers stay provable without the config GUI.
    let light = light_config(&cfg, light_mode == 2);
    let samples = scan_light(host, event.view.camera);
    submit(event, plan_light(&samples, light));
}
