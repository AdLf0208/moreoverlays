//! Client glue: the F9 toggle and the world-line submission.
//!
//! The game calls [`on_key`] on a key press and [`draw`] once per world render
//! stage. Both stay thin: every rule and every number lives in [`crate::runtime`].

use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use mod_api::{
    ClientHost, ConfigPath, HostBlockStates, InputKeyEvent, KeyAction, LevelRef, LightLayer,
    RenderLevelStage, RenderLevelStageEvent, WorldDepth, WorldLine,
};

use crate::runtime::{
    ChunkConfig, CollisionFacts, CollisionVerdict, FileStamp, LightConfig, LightSample,
    OverlayConfig, Reload, RenderMode, SCAN_CELLS_PER_FRAME, ScanVolume, below_box_cells,
    check_collision, config_text, facing_from_yaw, headroom_box, is_air_name, is_full_block,
    liquid_in_box, next_batch, opaque, parse_config, plan_light, plan_lines, reload_decision,
    scan_volume, should_stat, spawn_candidate, test_box,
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

/// One budgeted scan pass. `current` is what the renderer draws and `next` is
/// the pass being built; they swap when a pass completes, so a whole-volume
/// scan fills in nearest-first without flickering between passes.
struct Scan {
    volume: ScanVolume,
    origin: [i32; 3],
    generation: u64,
    offsets: Vec<[i32; 3]>,
    current: Vec<LightSample>,
    next: Vec<LightSample>,
    cursor: usize,
    /// This pass's collision, liquid and below-box vetoes, and the last triple
    /// printed, so the log carries one line per change instead of one per frame.
    pass_collide: u32,
    pass_liquid: u32,
    pass_below: u32,
    printed: (u32, u32, u32),
}

impl Scan {
    fn new(volume: ScanVolume, origin: [i32; 3], cfg: &OverlayConfig) -> Self {
        let mut scan = Self {
            volume,
            origin,
            generation: u64::MAX,
            offsets: Vec::new(),
            current: Vec::new(),
            next: Vec::new(),
            cursor: 0,
            pass_collide: 0,
            pass_liquid: 0,
            pass_below: 0,
            printed: (0, 0, 0),
        };
        scan.restart(volume, origin, cfg);
        scan
    }

    /// Adopt a new volume or origin: drop both buffers and log what is scanned,
    /// so the window is a parsed readback and not only pixels. The three veto
    /// settings ride the same line: a config reload restarts the pass, so the
    /// log names the values the restart adopted. `liquidRead` names the
    /// both-sides fluid read the exact collision test uses.
    fn restart(&mut self, volume: ScanVolume, origin: [i32; 3], cfg: &OverlayConfig) {
        self.volume = volume;
        self.origin = origin;
        self.generation = CONFIG_GEN.load(Ordering::Relaxed);
        self.offsets = volume.offsets();
        self.current.clear();
        self.next.clear();
        self.cursor = 0;
        self.pass_collide = 0;
        self.pass_liquid = 0;
        self.pass_below = 0;
        println!(
            "moreoverlays: light scan west={} east={} north={} south={} up={} down={} cells={} ignoreLayer={} simpleCheck={} ignoreSpawnList={} liquidRead=fluid_shape",
            volume.west,
            volume.east,
            volume.north,
            volume.south,
            volume.up,
            volume.down,
            volume.cells(),
            cfg.ignore_layer,
            cfg.simple_check,
            cfg.ignore_spawn_list
        );
    }
}

/// The scan pass state: one client, so one global.
static SCAN: Mutex<Option<Scan>> = Mutex::new(None);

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

/// Bumped on every config load, so a reload restarts the scan pass: the cells
/// read before the edit are discarded instead of drawn from stale values.
static CONFIG_GEN: AtomicU64 = AtomicU64::new(0);
static SEEN: Mutex<Option<FileStamp>> = Mutex::new(None);

/// The config the render hook draws with, or the jar's defaults before the
/// first tick has read the file.
fn live_config() -> OverlayConfig {
    LIVE.lock()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or_default()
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
            CONFIG_GEN.fetch_add(1, Ordering::Relaxed);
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
            CONFIG_GEN.fetch_add(1, Ordering::Relaxed);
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
    let current = host.config_files().stat(&path).ok().flatten().map(stamp_of);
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

/// What one scanned cell produced: a drawable sample, a collision or below-box
/// veto (with its reason, so the parsed readback says which test decided), or
/// nothing.
enum CellRead {
    Sample(LightSample),
    Veto(CollisionVerdict),
    BelowLiquid,
    Skip,
}

/// One scanned cell, or a veto. The jar's `getSpawnModeAt` runs its light test,
/// then the two below-block tests, then `checkCollision`, then the placement
/// gate; this port skips a non-replaceable cell first (the placement gate's
/// recorded approximation), runs the exact collision test so each veto keeps
/// its own counter, then the below tests, then reads the light (the last read
/// can only turn a cell into a sample, so the order changes nothing but the
/// reason a cell is dropped):
///
/// - the cell's and the headroom's own collision shapes decide the full-block
///   vetoes (`Host::block_collision`, the shape of the state alone);
/// - `TEST_BB` (0.3 .. 0.7 across, the whole cell tall) and its one-block-up
///   copy are walked by `LevelRef::has_collisions` (the pin's
///   `CollisionGetter.noCollision` negated, no entities, no border);
/// - liquid is read with `LevelRef::fluid_shape` (Side: both; a non-empty shape
///   is a fluid). The exact `LevelRef::fluid_state` is Side: server, so it is
///   not callable from a render hook; `fluid_shape` is `FluidState.getShape`
///   of the same fluid state and empty exactly when there is no fluid;
/// - the block below must not be air (`Level.isEmptyBlock`) and the unit box
///   of the block below must hold no liquid (`Level.containsAnyLiquid`), read
///   over the inclusive floored cells of [`below_box_cells`].
///
/// Both light layers are then read from the client's copy of the level.
fn read_cell(
    host: &dyn ClientHost,
    level: LevelRef,
    pos: [i32; 3],
    cfg: &OverlayConfig,
) -> CellRead {
    let below = [pos[0], pos[1] - 1, pos[2]];
    let above = [pos[0], pos[1] + 1, pos[2]];
    let far_above = [pos[0], pos[1] + 2, pos[2]];
    let states = host.block_states();
    let replaceable = |p: [i32; 3]| {
        level
            .block_state(host, p)
            .and_then(|state| states.replaceable(state))
            .unwrap_or(false)
    };
    // The placement gate is the port's approximation
    // (`blocked(no-entity-type-dimensions)`): a cell that cannot be replaced can
    // hold no spawn, so it is skipped before the exact tests and never inflates
    // their veto counters.
    if !replaceable(pos) {
        return CellRead::Skip;
    }
    let empty = |p: [i32; 3]| {
        level
            .block_state(host, p)
            .and_then(|state| host.block_state_string(state))
            .is_some_and(|text| is_air_name(&text))
    };
    // A position whose fluid cannot be read is treated as liquid: the jar
    // would never draw a cross there by this test, and a guess the other way
    // could draw one in water.
    let liquid = |p: [i32; 3]| {
        level
            .fluid_shape(host, p)
            .map(|boxes| !boxes.is_empty())
            .unwrap_or(true)
    };
    let facts = CollisionFacts {
        cell_full: is_full_block(&host.block_collision(pos)),
        above_full: is_full_block(&host.block_collision(above)),
        cell_empty: empty(pos),
        above_empty: empty(above),
        box_collides: level.has_collisions(host, test_box(pos)).unwrap_or(true),
        box_liquid: liquid_in_box(liquid(pos), liquid(above)),
        headroom_collides: level
            .has_collisions(host, headroom_box(pos))
            .unwrap_or(true),
        headroom_liquid: liquid_in_box(liquid(above), liquid(far_above)),
    };
    let verdict = check_collision(facts, cfg.ignore_layer);
    if !verdict.passed() {
        return CellRead::Veto(verdict);
    }
    // The jar's below tests, in its order: an empty block below ends the cell
    // before the liquid read, so a cell over air costs one state read only.
    let below_empty = empty(below);
    let below_liquid = if below_empty {
        false
    } else {
        below_box_cells(pos).into_iter().any(liquid)
    };
    if !spawn_candidate(replaceable(pos), below_empty, below_liquid) {
        return if below_liquid {
            CellRead::BelowLiquid
        } else {
            CellRead::Skip
        };
    }
    let Some(block) = level.brightness(host, LightLayer::Block, pos) else {
        return CellRead::Skip;
    };
    let Some(sky) = level.brightness(host, LightLayer::Sky, pos) else {
        return CellRead::Skip;
    };
    CellRead::Sample(LightSample {
        x: pos[0],
        y: pos[1],
        z: pos[2],
        block,
        sky,
    })
}

/// Spend one frame's budget on the configured scan volume and plan its lines.
/// The volume is the jar's `LightScannerBase.update` box around the player,
/// from `light.*range` (and its behind-the-player clamp); one frame reads at
/// most `SCAN_CELLS_PER_FRAME` cells, so the default 33 x 21 x 33 volume
/// completes a nearest-first pass in `pass_frames` frames instead of stalling
/// one. The parsed `light scan` line names the volume.
fn scan_light(
    host: &dyn ClientHost,
    camera: [f64; 3],
    cfg: &OverlayConfig,
    light: LightConfig,
) -> Vec<crate::runtime::Line> {
    // No camera (never inside a world render) scans symmetrically: yaw 0 with a
    // steep pitch, which is the no-clamp case.
    let (yaw, pitch) = host.camera().map_or((0.0, 90.0), |c| (c.yaw, c.pitch));
    let volume = scan_volume(cfg, facing_from_yaw(yaw), pitch);
    // The spawnable air cells sit relative to the feet, one layer below the eye.
    let origin = [
        camera[0].floor() as i32,
        camera[1].floor() as i32 - 1,
        camera[2].floor() as i32,
    ];
    let mut guard = SCAN.lock().unwrap_or_else(|e| e.into_inner());
    let scan = guard.get_or_insert_with(|| Scan::new(volume, origin, cfg));
    if scan.volume != volume
        || scan.origin != origin
        || scan.generation != CONFIG_GEN.load(Ordering::Relaxed)
    {
        scan.restart(volume, origin, cfg);
    }
    if let Some(level) = host.level(host.dimension()) {
        let batch = next_batch(scan.cursor, scan.offsets.len(), SCAN_CELLS_PER_FRAME);
        for off in &scan.offsets[batch.start..batch.end] {
            let pos = [origin[0] + off[0], origin[1] + off[1], origin[2] + off[2]];
            match read_cell(host, level, pos, cfg) {
                CellRead::Sample(sample) => scan.next.push(sample),
                CellRead::Veto(CollisionVerdict::VetoCollision) => scan.pass_collide += 1,
                CellRead::Veto(CollisionVerdict::VetoLiquid) => scan.pass_liquid += 1,
                CellRead::BelowLiquid => scan.pass_below += 1,
                CellRead::Veto(CollisionVerdict::Pass) | CellRead::Skip => {}
            }
        }
        scan.cursor = batch.next;
        if batch.completes_pass {
            std::mem::swap(&mut scan.current, &mut scan.next);
            scan.next.clear();
            let vetoes = (scan.pass_collide, scan.pass_liquid, scan.pass_below);
            if vetoes != scan.printed {
                scan.printed = vetoes;
                println!(
                    "moreoverlays: light pass veto collide={} liquid={} below={}",
                    vetoes.0, vetoes.1, vetoes.2
                );
            }
            scan.pass_collide = 0;
            scan.pass_liquid = 0;
            scan.pass_below = 0;
        }
    }
    plan_light(&scan.current, light)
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
        submit(
            event,
            plan_lines(mode, event.view.camera, chunk_config(&cfg), 48.0),
        );
    }

    let light_mode = LIGHT_MODE.load(Ordering::Relaxed);
    if light_mode == 0 {
        return;
    }
    // F7's second stop reaches the number renderer even when the file asks for
    // crosses, so both shipped renderers stay provable without the config GUI.
    let light = light_config(&cfg, light_mode == 2);
    submit(event, scan_light(host, event.view.camera, &cfg, light));
}
