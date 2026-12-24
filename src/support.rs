//! Client glue: the F9 toggle and the world-line submission.
//!
//! The game calls [`on_key`] on a key press and [`draw`] once per world render
//! stage. Both stay thin: every rule and every number lives in [`crate::runtime`].

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use mod_api::client::widgets::{Button, Outcome, TextField, WidgetId, Widgets};
use mod_api::{
    BlockState, ClientHost, Command, CommandEvent, ConfigPath, DrawContext, Flow, HostBlockStates,
    InputKeyEvent, KeyAction, LevelRef, LightLayer, MobCategory, RegisterClientCommandsEvent,
    RenderLevelStage, RenderLevelStageEvent, ScreenCharTypedPreEvent, ScreenClosingEvent,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenRenderPostEvent, Text, WorldDepth, WorldLine,
};

use crate::runtime::{
    ChunkConfig, ChunkSpans, CollisionFacts, CollisionVerdict, ConfigScreen, EntityCategory,
    FieldKind, FileStamp, LightConfig, LightSample, OverlayConfig, Reload, RenderMode,
    SCAN_CELLS_PER_FRAME, SCREEN_TITLE, ScanVolume, SpawnDims, below_box_cells, biome_has_monsters,
    candidate_ids, check_collision, chunk_action_bar, chunk_spans, config_text, dims_readback,
    early_mode, facing_from_yaw, headroom_box, is_air_name, is_full_block, is_pause_screen,
    light_action_bar, light_overlay, liquid_in_box, monster_entries, monster_type_ids, next_batch,
    opaque, parse_config, pause_readback, placement_ok, placement_readback, plan_light, plan_lines,
    plane_y, reload_decision, scan_due, scan_volume, should_check, should_stat, sorted_by_box,
    spawn_box, spawn_dimensions_scale, spawn_list_readback, test_box, tick_counter_advances,
    yaw_turned,
};
use crate::runtime::{
    SpawnMode, is_sturdy_top, number_cell, number_volume, plan_numbers, scan_origin, spawn_mode,
};
use crate::runtime::{empty_spawn, on_ground};

/// The package's own config file, in the mod's folder of the game's `config/`
/// folder (`config/moreoverlays/config.cfg`). A checked relative path owned by
/// this mod; a missing or unreadable file leaves the jar's defaults in force.
const CONFIG_FILE: &str = "moreoverlays/config.cfg";

/// The mode is client-only state, so one atomic byte is enough (there is one
/// local player per client process). The jar also keeps it in one static.
static MODE: AtomicU8 = AtomicU8::new(0);

/// The light overlay's one on/off flag, the jar's `LightOverlayHandler.enabled`:
/// a plain boolean toggled by F7. The cross/number choice is not key state; it
/// is `rendersettings.spawn_numbers`, read live from the config every frame
/// (the jar's `reloadHandlerInternal` picks the renderer from it).
static LIGHT_ENABLED: AtomicBool = AtomicBool::new(false);

/// The light overlay's tick counter since F7 enabled it (the jar's
/// `clientTickCounter`, set to 0 by `setEnabled(true)`), and whether a scan
/// update is owed. The jar calls `scanner.update` on that tick; here the
/// budgeted pass is started by the render hook when it sees the flag.
static LIGHT_TICKS: AtomicU64 = AtomicU64::new(0);
static LIGHT_PENDING: AtomicBool = AtomicBool::new(false);

/// The last pause-gate readback printed: the topmost screen id and whether it
/// pauses the scan. One line per change, so the harness reads the current
/// state from the log's last line.
static LAST_PAUSE_GATE: Mutex<Option<(Option<String>, bool)>> = Mutex::new(None);

/// The last chunk-plane readback printed: the mode and the plane's y. One line
/// per change (a new plane or a mode switch), so the harness reads the current
/// plane from the log's last line while ordinary play stays quiet.
static LAST_PLANE: Mutex<Option<(u8, f64)>> = Mutex::new(None);

/// The last chunk-span readback printed: the mode and both spans. One line per
/// change, like the plane.
static LAST_SPANS: Mutex<Option<(u8, ChunkSpans)>> = Mutex::new(None);

/// One entity type the jar's placement gate tries: its id, registered
/// dimensions and the spawn-dimension scale `getSpawnAABB` applies.
struct PlacementType {
    id: String,
    dims: SpawnDims,
    scale: f32,
}

/// The registered dimensions of `id` as a placement candidate, or None when
/// the type is unregistered or has no dimension row.
fn placement_type(host: &dyn ClientHost, id: &str) -> Option<PlacementType> {
    let dims = host.entity_type_dimensions(id)?;
    Some(PlacementType {
        id: id.to_owned(),
        dims: SpawnDims {
            width: dims.width,
            height: dims.height,
        },
        scale: spawn_dimensions_scale(id),
    })
}

/// The jar's `typesToCheck`: every summonable MONSTER entity type, or the
/// zombie alone under `light.simpleCheck`, smallest spawn box first so an
/// open cell answers with one collision query.
///
/// ee172b7's `KeysHost` exposes `entity_type_keys`, `entity_type_key_id` and
/// `entity_type_category` (Side: both, Metadata), the jar's
/// `EntityType.getCategory()` by registered type; `runtime::monster_type_ids`
/// applies the MONSTER half. The remaining `EntityType.canSummon()` conjunct
/// has no registered-type read at this pin
/// (`GeneralEntityTypeDeclaration.summonable` covers mod general types only),
/// so it stays a recorded gap.
fn placement_types(host: &dyn ClientHost, simple_check: bool) -> Vec<PlacementType> {
    let monsters: Vec<String> = if simple_check {
        Vec::new()
    } else {
        let entries: Vec<(String, EntityCategory)> = host
            .entity_type_keys()
            .into_iter()
            .filter_map(|key| {
                let id = host.entity_type_key_id(key);
                if id.is_empty() {
                    return None;
                }
                let category = match host.entity_type_category(key) {
                    Some(MobCategory::Monster) => EntityCategory::Monster,
                    Some(_) => EntityCategory::Other,
                    None => EntityCategory::Unknown,
                };
                Some((id, category))
            })
            .collect();
        let refs: Vec<(&str, EntityCategory)> = entries
            .iter()
            .map(|(id, category)| (id.as_str(), *category))
            .collect();
        monster_type_ids(&refs)
    };
    let rows: Vec<(PlacementType, SpawnDims)> = candidate_ids(simple_check, &monsters)
        .iter()
        .filter_map(|id| {
            let t = placement_type(host, id)?;
            let dims = t.dims;
            Some((t, dims))
        })
        .collect();
    sorted_by_box(rows).into_iter().map(|(t, _)| t).collect()
}

/// One budgeted scan pass. `current` is what the renderer draws and `next` is
/// the pass being built; they swap when a pass completes, so a whole-volume
/// scan fills in nearest-first without flickering between passes.
struct Scan {
    volume: ScanVolume,
    origin: [i32; 3],
    generation: u64,
    offsets: Vec<[i32; 3]>,
    /// The placement gate's candidate types for this pass (the jar's
    /// `typesToCheck`), rebuilt when the config restarts the pass.
    types: Vec<PlacementType>,
    current: Vec<LightSample>,
    next: Vec<LightSample>,
    cursor: usize,
    /// A pass is in flight: the jar's `scanner.update` was called and its box
    /// is being read over frames.
    updating: bool,
    /// The camera yaw the last pass started from (the jar's `lastPlayerYaw`).
    yaw: f32,
    /// This pass's collision, liquid and below-box vetoes, its early Safe
    /// cells, and the last tuple printed, so the log carries one line per
    /// change instead of one per frame. `None` after a restart, so the first
    /// completed pass always prints and the harness has a fresh readback.
    pass_collide: u32,
    pass_liquid: u32,
    pass_below: u32,
    pass_safe: u32,
    pass_placement: u32,
    /// Cells the ON_GROUND empty-spawn half refused (a subset of
    /// `pass_placement`): a full cube or a fluid at the feet cell or headroom.
    pass_empty: u32,
    printed: Option<(u32, u32, u32, u32, u32, u32)>,
    /// The last completed pass's spawnable positions (mode != Safe), sorted:
    /// the jar's `overlayCache`, which the number renderer reads to keep a
    /// block-0 cell visible.
    cached: Vec<[i32; 3]>,
    /// `LightScannerBase.shouldCheck` at the scan origin for this pass: on a
    /// client always true (the jar's early return), so a false value is only
    /// reachable off a client.
    allowed: bool,
}

impl Scan {
    fn new(
        volume: ScanVolume,
        origin: [i32; 3],
        cfg: &OverlayConfig,
        yaw: f32,
        types: Vec<PlacementType>,
    ) -> Self {
        let mut scan = Self {
            volume,
            origin,
            generation: u64::MAX,
            offsets: Vec::new(),
            types: Vec::new(),
            current: Vec::new(),
            next: Vec::new(),
            cursor: 0,
            updating: false,
            yaw: f32::NAN,
            pass_collide: 0,
            pass_liquid: 0,
            pass_below: 0,
            pass_safe: 0,
            pass_placement: 0,
            pass_empty: 0,
            printed: None,
            cached: Vec::new(),
            allowed: true,
        };
        scan.restart(volume, origin, cfg, yaw, types);
        scan
    }

    /// Adopt a new volume or origin: drop both buffers and log what is scanned,
    /// so the window is a parsed readback and not only pixels. The three veto
    /// settings ride the same line: a config reload restarts the pass, so the
    /// log names the values the restart adopted. `liquidRead` names the
    /// both-sides fluid read the exact collision test uses.
    fn restart(
        &mut self,
        volume: ScanVolume,
        origin: [i32; 3],
        cfg: &OverlayConfig,
        yaw: f32,
        types: Vec<PlacementType>,
    ) {
        self.volume = volume;
        self.origin = origin;
        self.generation = CONFIG_GEN.load(Ordering::Relaxed);
        self.offsets = volume.offsets();
        self.types = types;
        self.current.clear();
        self.next.clear();
        self.cursor = 0;
        self.updating = true;
        self.yaw = yaw;
        self.cached.clear();
        self.pass_collide = 0;
        self.pass_liquid = 0;
        self.pass_below = 0;
        self.pass_safe = 0;
        self.pass_placement = 0;
        self.pass_empty = 0;
        self.printed = None;
        println!(
            "moreoverlays: light scan west={} east={} north={} south={} up={} down={} cells={} ignoreLayer={} simpleCheck={} ignoreSpawnList={} liquidRead=fluid_shape origin={},{},{} yaw={} placementTypes={}",
            volume.west,
            volume.east,
            volume.north,
            volume.south,
            volume.up,
            volume.down,
            volume.cells(),
            cfg.ignore_layer,
            cfg.simple_check,
            cfg.ignore_spawn_list,
            origin[0],
            origin[1],
            origin[2],
            yaw,
            self.types.len()
        );
        let ids: Vec<&str> = self.types.iter().map(|t| t.id.as_str()).collect();
        println!(
            "moreoverlays: light scan types count={} {}",
            ids.len(),
            ids.join(" ")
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

/// The live values as the light renderer's config. The cross/number choice is
/// the file's `rendersettings.spawn_numbers`, never key state.
fn light_config(cfg: &OverlayConfig) -> LightConfig {
    LightConfig {
        numbers: cfg.spawn_numbers,
        save_level: cfg.save_level,
        line_width: cfg.spawn_line_width,
        number_scale: cfg.spawn_number_scale,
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
        // The config stores the jar's RGB; a world line needs the opaque alpha,
        // exactly as the light renderer's colours do.
        edge_color: opaque(cfg.chunk_edge_color),
        grid_color: opaque(cfg.chunk_grid_color),
        middle_color: opaque(cfg.chunk_middle_color),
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
                "moreoverlays: config loaded render_spawnAlwaysColor=0x{:06X} render_spawnNightColor=0x{:06X} render_spawnSafeColor=0x{:06X} render_chunkEdgeColor=0x{:06X} render_chunkGridColor=0x{:06X} render_chunkMiddleColor=0x{:06X} spawn_number_scale={} spawn_line_width={} chunkbounds.radius={} chunkbounds.middle={} rendersettings.chunk_line_thick={}",
                parsed.spawn_always_color,
                parsed.spawn_night_color,
                parsed.spawn_safe_color,
                parsed.chunk_edge_color,
                parsed.chunk_grid_color,
                parsed.chunk_middle_color,
                parsed.spawn_number_scale,
                parsed.spawn_line_width,
                parsed.edge_radius,
                parsed.show_middle,
                parsed.chunk_line_thick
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
                "moreoverlays: config defaults render_spawnAlwaysColor=0x{:06X} render_spawnNightColor=0x{:06X} render_spawnSafeColor=0x{:06X} render_chunkEdgeColor=0x{:06X} render_chunkGridColor=0x{:06X} render_chunkMiddleColor=0x{:06X} spawn_number_scale={} spawn_line_width={} chunkbounds.radius={} chunkbounds.middle={} rendersettings.chunk_line_thick={}",
                defaults.spawn_always_color,
                defaults.spawn_night_color,
                defaults.spawn_safe_color,
                defaults.chunk_edge_color,
                defaults.chunk_grid_color,
                defaults.chunk_middle_color,
                defaults.spawn_number_scale,
                defaults.spawn_line_width,
                defaults.edge_radius,
                defaults.show_middle,
                defaults.chunk_line_thick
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
    // A Back click in the config screen is closed here: the screen hooks hold
    // an immutable host, this tick has the mutable one.
    let close_requested = {
        let mut guard = screen_lock();
        guard.as_mut().is_some_and(|state| {
            let requested = state.close_requested;
            state.close_requested = false;
            requested
        })
    };
    if close_requested {
        host.mod_screen_close(MOD_ID);
    }
    let tick = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    ensure_loaded(host);
    let interval = live_config().update_interval_frames;
    // The light overlay's scan cadence is the jar's own (onClientTick): while
    // it is on, one update every max(1, interval) ticks. The jar skips its
    // counter while a pause screen is open (`screen == null ||
    // !screen.isPauseScreen()`): the open screen's identity, not the applied
    // pause state. The parsed readback carries that counter, so a paused
    // entry/exit pair is the fail-capable proof the counter stood still. The
    // file poll below keeps its separate, existing use of the same key.
    let screen = host.current_screen();
    let screen_id = screen.as_ref().map(|identity| identity.id.as_str());
    let pauses = is_pause_screen(screen_id);
    report_pause_gate(screen_id, pauses, LIGHT_TICKS.load(Ordering::Relaxed));
    if tick_counter_advances(LIGHT_ENABLED.load(Ordering::Relaxed), screen_id) {
        let light_tick = LIGHT_TICKS.fetch_add(1, Ordering::Relaxed) + 1;
        if scan_due(light_tick, interval, false, false) {
            LIGHT_PENDING.store(true, Ordering::Relaxed);
        }
    }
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

/// Print the jar's pause-screen readback when the topmost screen changes: the
/// id the client reports, whether it pauses the scan, and the tick counter at
/// that moment. The harness asserts this line, so the screen identity and the
/// frozen/running counter are parsed evidence, not just a branch.
fn report_pause_gate(screen: Option<&str>, pauses: bool, ticks: u64) {
    let current = (screen.map(str::to_owned), pauses);
    let mut last = LAST_PAUSE_GATE.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref() != Some(&current) {
        println!("{}", pause_readback(screen, pauses, ticks));
        *last = Some(current);
    }
}

/// Print the chunk plane's y when it or the mode changes: the parsed readback
/// of the flattened lattice's height. `ChunkBoundsRenderer.renderOverlays`
/// derives its span from the player's truncated feet y, so standing on a slab
/// (feet halfway up a block) keeps the plane; an eye-relative plane would move.
fn report_chunk_plane(mode: RenderMode, plane: f64) {
    let current = (encode(mode), plane);
    let mut last = LAST_PLANE.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref() != Some(&current) {
        println!("moreoverlays: chunk plane y={plane}");
        *last = Some(current);
    }
}

/// Print the jar's two vertical spans when they or the mode change: the
/// parsed readback of what the renderer draws. `ChunkBoundsRenderer` spans the
/// current chunk's grid boundary `minY..maxY` and its radius lattice and
/// middle marker `bottomY..levelHeight`, all centred on the truncated feet y.
fn report_chunk_spans(mode: RenderMode, spans: ChunkSpans) {
    let current = (encode(mode), spans);
    let mut last = LAST_SPANS.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref() != Some(&current) {
        println!("moreoverlays: chunk spans {}", spans.readback());
        *last = Some(current);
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

/// Show `line` in the local player's action bar, the jar's
/// `LocalPlayer.displayClientMessage(component, true)`, in the chat colour the
/// jar prefixes it with. A refused component is reported instead of silently
/// dropped; the e2e then misses its readback line and fails.
fn announce(host: &mut dyn ClientHost, line: &str, colour: &str) {
    let mut text = Text::literal(line);
    text.style.color = Some(colour.to_owned());
    if let Err(error) = host.show_action_bar(text) {
        println!("moreoverlays: action bar refused ({error}): {line}");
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
    // The jar's action bar line ("Chunk Border Overlay: <MODE>", red), now
    // written to the real action bar; the game log keeps the parsed readback.
    announce(host, &chunk_action_bar(next), "#FF5555");
    println!("moreoverlays: Chunk Border Overlay: {}", next.as_str());
}

/// F7 (GLFW 296) toggles the jar's light overlay: ONE `enabled` flag, exactly
/// as `ClientRegistrationHandler` calls `LightOverlayHandler.setEnabled(
/// !isEnabled())`. The cross/number choice is the config's `spawn_numbers`,
/// so the readout names the renderer the live file selects.
pub fn on_light_key(host: &mut dyn ClientHost, event: &InputKeyEvent<'_>) {
    if !host.on("moreoverlays") || event.action != KeyAction::Press {
        return;
    }
    if event.raw_code != 296 && !event.key.eq_ignore_ascii_case("key.keyboard.f7") {
        return;
    }
    let enabled = !LIGHT_ENABLED.load(Ordering::Relaxed);
    LIGHT_ENABLED.store(enabled, Ordering::Relaxed);
    if enabled {
        // The jar's setEnabled(true) runs one update at once and sets its
        // tick counter to 0, so the interval's phase is known from this press.
        LIGHT_TICKS.store(0, Ordering::Relaxed);
        LIGHT_PENDING.store(true, Ordering::Relaxed);
    }
    let state = light_overlay(enabled, live_config().spawn_numbers);
    // The jar's own action bar line (yellow), then the port's richer state
    // readback naming the renderer the file selected.
    announce(host, light_action_bar(enabled), "#FFFF55");
    println!("moreoverlays: Light Overlay: {}", state.as_str());
    println!("moreoverlays: {}", light_action_bar(enabled));
}

/// What one scanned cell produced: a drawable sample, an early Safe sample
/// (the block light decided before any veto), a collision or below-box veto
/// (with its reason, so the parsed readback says which test decided), or
/// nothing.
enum CellRead {
    Sample(LightSample),
    EarlySafe(LightSample),
    Veto(CollisionVerdict),
    BelowLiquid,
    /// The jar's placement gate refused every candidate type (no spawn box of
    /// the list fits, or the block below is no valid spawn surface for it).
    Placement,
    /// The jar's ON_GROUND empty-spawn half refused the feet cell or the
    /// headroom (a full cube or a fluid there).
    PlacementEmpty,
    Skip,
}

/// One scanned cell, or a veto. The jar's `getSpawnModeAt` tests the block
/// light first: at or above `saveLevel` the cell is Safe and returns before
/// the two below-block tests, `checkCollision` and the placement gate. This
/// port skips a full-cube cell first (it can never be an empty spawn block),
/// returns a lit cell as Safe, runs the exact collision test
/// so each veto keeps its own counter, then the below tests, and reads the
/// sky layer last:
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
/// Both light layers come from the client's copy of the level: the block
/// layer first (the early Safe test), the sky layer after every veto.
fn read_cell(
    host: &dyn ClientHost,
    level: LevelRef,
    pos: [i32; 3],
    cfg: &OverlayConfig,
    types: &[PlacementType],
) -> CellRead {
    let below = [pos[0], pos[1] - 1, pos[2]];
    let above = [pos[0], pos[1] + 1, pos[2]];
    let far_above = [pos[0], pos[1] + 2, pos[2]];
    // A cell whose collision shape is the full cube can never pass the jar's
    // `isValidEmptySpawnBlock`, so it is skipped before the exact tests and
    // never inflates their veto counters. (The jar reads the block light first
    // and would count such a cell as a Safe sample; that approximation is
    // recorded, as before.)
    let cell_collision = host.block_collision(pos);
    if is_full_block(&cell_collision) {
        return CellRead::Skip;
    }
    // The jar's first test is the block light. At or above saveLevel the cell
    // is Safe and returns before the below tests, checkCollision and the
    // placement gate. The sky layer is read only after them, so the early
    // sample carries 0: its mode is Safe from the block light alone.
    let Some(block) = level.brightness(host, LightLayer::Block, pos) else {
        return CellRead::Skip;
    };
    if early_mode(block, cfg.save_level).is_some() {
        return CellRead::EarlySafe(LightSample {
            x: pos[0],
            y: pos[1],
            z: pos[2],
            block,
            sky: 0,
        });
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
    let above_collision = host.block_collision(above);
    let facts = CollisionFacts {
        cell_full: is_full_block(&cell_collision),
        above_full: is_full_block(&above_collision),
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
    // The state is kept for the placement gate, which asks the same block
    // whether it is a valid spawn surface.
    let below_state = level.block_state(host, below);
    let below_empty = below_state
        .and_then(|state| host.block_state_string(state))
        .is_some_and(|text| is_air_name(&text));
    let below_liquid = if below_empty {
        false
    } else {
        below_box_cells(pos).into_iter().any(liquid)
    };
    if below_empty {
        return CellRead::Skip;
    }
    if below_liquid {
        return CellRead::BelowLiquid;
    }
    // The jar's placement gate, after `checkCollision` and before the sky
    // read: `ON_GROUND.isSpawnPositionOk` for every candidate type, or for the
    // zombie alone under `simpleCheck`. Its three conjuncts at c666da0: the
    // block below must be a valid spawn surface for the type
    // (`BlockStates::is_valid_spawn`), the feet cell and the headroom must be
    // empty-spawn blocks ([`empty_spawn`]'s readable half), and the type's
    // spawn AABB must be collision-free (`EntityType.getSpawnAABB` over the
    // registered dimensions). The signal-source, prevent-tag and burning-block
    // conjuncts have no host read (recorded).
    let empty_cell = empty_spawn(facts.cell_full, liquid(pos));
    let empty_above = empty_spawn(facts.above_full, liquid(above));
    if !empty_cell || !empty_above {
        return CellRead::PlacementEmpty;
    }
    /// Whether one candidate type passes `ON_GROUND` at `pos`: a valid spawn
    /// surface below it, both empty-spawn cells and a collision-free spawn box.
    fn fits(
        host: &dyn ClientHost,
        level: LevelRef,
        pos: [i32; 3],
        below_state: Option<BlockState>,
        t: &PlacementType,
        empty_cell: bool,
        empty_above: bool,
    ) -> bool {
        let valid = below_state.and_then(|s| host.block_states().is_valid_spawn(s, &t.id));
        let aabb = spawn_box(pos, t.dims, t.scale);
        on_ground(valid == Some(true), empty_cell, empty_above)
            && !level.has_collisions(host, aabb).unwrap_or(true)
    }
    let zombie_ok = types
        .iter()
        .find(|t| t.id == "minecraft:zombie")
        .is_some_and(|t| fits(host, level, pos, below_state, t, empty_cell, empty_above));
    let any_ok = zombie_ok
        || types
            .iter()
            .any(|t| fits(host, level, pos, below_state, t, empty_cell, empty_above));
    if !placement_ok(cfg.simple_check, zombie_ok, any_ok) {
        return CellRead::Placement;
    }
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

/// Read the jar's spawn-list gate at the scan origin and print its parsed
/// readback. The jar asks per column (`LightScannerBase.shouldCheck`), but on
/// a client it answers true before reading the setting or the biome, so one
/// evaluation per pass cannot differ from one per column. `monsters` is the
/// biome's MONSTER entry count. The jar's `simpleCheck` list
/// (`LightScannerVanilla.typesToCheck`) and its per-type `ON_GROUND` test are
/// the scan's placement gate ([`read_cell`]); this function is the spawn-list
/// half of `shouldCheck` only.
fn read_spawn_gate(
    host: &dyn ClientHost,
    level: LevelRef,
    origin: [i32; 3],
    cfg: &OverlayConfig,
) -> bool {
    let biome = level
        .client_biome(host, origin)
        .unwrap_or_else(|| "none".to_owned());
    let spawners = level.biome_spawners(host, &biome).unwrap_or_default();
    let categories: Vec<(&str, usize)> = spawners
        .iter()
        .map(|group| (group.category.as_str(), group.entries.len()))
        .collect();
    let monsters = monster_entries(&categories);
    // The jar's client early return: on a client the answer is true whatever
    // the setting or the biome says.
    let has_monsters = biome_has_monsters(&categories);
    let should = should_check(cfg.ignore_spawn_list, true, has_monsters);
    println!(
        "moreoverlays: {}",
        spawn_list_readback(&biome, monsters, should)
    );
    should
}

/// The origin both client passes scan from: the jar's `player.blockPosition()`,
/// the floor of the feet position. The camera sits at the eye (`Camera.position`
/// is `Entity.getEyePosition`) and `Camera.eye_height` is the distance down to
/// the feet (`Entity.getEyeHeight`); 1.62 (the standing player eye height) is
/// only the no-frame fallback. `LightScannerBase.update` floors the feet
/// directly and the number renderer centres on the same cell.
fn feet_origin(host: &dyn ClientHost, camera: [f64; 3]) -> [i32; 3] {
    let (eye, eye_height) = host
        .camera()
        .map_or((camera, 1.62), |c| (c.position, f64::from(c.eye_height)));
    scan_origin(eye, eye_height)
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
    // The jar centres the box on the player's floored feet position.
    let origin = feet_origin(host, camera);
    let mut guard = SCAN.lock().unwrap_or_else(|e| e.into_inner());
    let scan = guard.get_or_insert_with(|| {
        let types = placement_types(host, cfg.simple_check);
        Scan::new(volume, origin, cfg, yaw, types)
    });
    if scan.volume != volume
        || scan.origin != origin
        || scan.generation != CONFIG_GEN.load(Ordering::Relaxed)
        || yaw_turned(scan.yaw, yaw)
    {
        // A moved or turned camera is the jar's forced update: the pass
        // restarts at once, whatever the interval says.
        let types = placement_types(host, cfg.simple_check);
        scan.restart(volume, origin, cfg, yaw, types);
        LIGHT_PENDING.store(false, Ordering::Relaxed);
        // The jar's spawn-list gate, asked once for this pass (a client is
        // always true). A refused pass is the jar's update with no column
        // added: its cache is cleared and nothing new is drawn.
        scan.allowed = match host.level(host.dimension()) {
            Some(level) => read_spawn_gate(host, level, origin, cfg),
            None => true,
        };
        if !scan.allowed {
            scan.current.clear();
            scan.next.clear();
            scan.cached.clear();
            scan.updating = false;
        }
    }
    if !scan.allowed {
        return plan_light(&scan.current, light);
    }
    if !scan.updating && LIGHT_PENDING.swap(false, Ordering::Relaxed) {
        // The jar's cadence update (LightOverlayHandler.onClientTick): the
        // next budgeted pass starts now and runs to completion.
        scan.updating = true;
    }
    if scan.updating
        && let Some(level) = host.level(host.dimension())
    {
        let batch = next_batch(scan.cursor, scan.offsets.len(), SCAN_CELLS_PER_FRAME);
        for off in &scan.offsets[batch.start..batch.end] {
            let pos = [origin[0] + off[0], origin[1] + off[1], origin[2] + off[2]];
            match read_cell(host, level, pos, cfg, &scan.types) {
                CellRead::Sample(sample) => scan.next.push(sample),
                CellRead::EarlySafe(sample) => {
                    scan.pass_safe += 1;
                    scan.next.push(sample);
                }
                CellRead::Veto(CollisionVerdict::VetoCollision) => scan.pass_collide += 1,
                CellRead::Veto(CollisionVerdict::VetoLiquid) => scan.pass_liquid += 1,
                CellRead::BelowLiquid => scan.pass_below += 1,
                CellRead::Placement => scan.pass_placement += 1,
                CellRead::PlacementEmpty => {
                    scan.pass_placement += 1;
                    scan.pass_empty += 1;
                }
                CellRead::Veto(CollisionVerdict::Pass) | CellRead::Skip => {}
            }
        }
        scan.cursor = batch.next;
        if batch.completes_pass {
            scan.updating = false;
            std::mem::swap(&mut scan.current, &mut scan.next);
            scan.next.clear();
            // The jar's overlayCache: this pass's spawnable cells (mode 1/2),
            // rebuilt with the pass so a stale position never keeps a number.
            scan.cached.clear();
            for s in &scan.current {
                if spawn_mode(s.block, s.sky, cfg.save_level) != SpawnMode::Safe {
                    scan.cached.push([s.x, s.y, s.z]);
                }
            }
            scan.cached.sort_unstable();
            let vetoes = (
                scan.pass_collide,
                scan.pass_liquid,
                scan.pass_below,
                scan.pass_safe,
                scan.pass_placement,
                scan.pass_empty,
            );
            if scan.printed != Some(vetoes) {
                scan.printed = Some(vetoes);
                println!(
                    "moreoverlays: light pass veto collide={} liquid={} below={} safe={} placement={} empty={}",
                    vetoes.0, vetoes.1, vetoes.2, vetoes.3, vetoes.4, vetoes.5
                );
            }
            scan.pass_collide = 0;
            scan.pass_liquid = 0;
            scan.pass_below = 0;
            scan.pass_safe = 0;
            scan.pass_placement = 0;
            scan.pass_empty = 0;
        }
    }
    plan_light(&scan.current, light)
}

/// The number renderer's own pass: the jar iterates its full hrange square
/// (no behind clamp) and draws a cell when the block below has a sturdy top
/// face, the cell is not full and block light is non-zero or the scanner
/// cached it. Budgeted like the light scan.
struct NumberScan {
    volume: ScanVolume,
    origin: [i32; 3],
    generation: u64,
    offsets: Vec<[i32; 3]>,
    current: Vec<LightSample>,
    next: Vec<LightSample>,
    cursor: usize,
    /// The drawn/glyph/zero counts last printed.
    printed: (u32, u32, u32),
}

impl NumberScan {
    fn new(volume: ScanVolume, origin: [i32; 3]) -> Self {
        let mut scan = Self {
            volume,
            origin,
            generation: u64::MAX,
            offsets: Vec::new(),
            current: Vec::new(),
            next: Vec::new(),
            cursor: 0,
            printed: (u32::MAX, u32::MAX, u32::MAX),
        };
        scan.restart(volume, origin);
        scan
    }

    /// Adopt a new volume or origin and log the box, so the parsed readback
    /// names the unclamped square the number renderer iterates.
    fn restart(&mut self, volume: ScanVolume, origin: [i32; 3]) {
        self.volume = volume;
        self.origin = origin;
        self.generation = CONFIG_GEN.load(Ordering::Relaxed);
        self.offsets = volume.offsets();
        self.current.clear();
        self.next.clear();
        self.cursor = 0;
        self.printed = (u32::MAX, u32::MAX, u32::MAX);
        println!(
            "moreoverlays: number scan west={} east={} north={} south={} up={} down={} cells={} origin={},{},{}",
            volume.west,
            volume.east,
            volume.north,
            volume.south,
            volume.up,
            volume.down,
            volume.cells(),
            origin[0],
            origin[1],
            origin[2]
        );
    }
}

/// The number pass state: one client, so one global.
static NUMBER_SCAN: Mutex<Option<NumberScan>> = Mutex::new(None);

/// One number-renderer cell: the jar's three tests, with the two light reads
/// after them.
fn read_number_cell(
    host: &dyn ClientHost,
    level: LevelRef,
    pos: [i32; 3],
    cached: &[[i32; 3]],
) -> Option<LightSample> {
    let below = [pos[0], pos[1] - 1, pos[2]];
    let sturdy_below = is_sturdy_top(&host.block_collision(below));
    let cell_full = is_full_block(&host.block_collision(pos));
    let block = level.brightness(host, LightLayer::Block, pos)?;
    let sky = level.brightness(host, LightLayer::Sky, pos)?;
    let cached = cached.binary_search(&pos).is_ok();
    let draw = number_cell(sturdy_below, cell_full, block, cached);
    draw.then_some(LightSample {
        x: pos[0],
        y: pos[1],
        z: pos[2],
        block,
        sky,
    })
}

/// Advance the number renderer's pass one frame and plan its digits from the
/// completed pass.
fn number_scan(
    host: &dyn ClientHost,
    origin: [i32; 3],
    cfg: &OverlayConfig,
    light: LightConfig,
) -> Vec<crate::runtime::Line> {
    let volume = number_volume(cfg);
    let cached = SCAN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|scan| scan.cached.clone())
        .unwrap_or_default();
    let mut guard = NUMBER_SCAN.lock().unwrap_or_else(|e| e.into_inner());
    let scan = guard.get_or_insert_with(|| NumberScan::new(volume, origin));
    if scan.volume != volume
        || scan.origin != origin
        || scan.generation != CONFIG_GEN.load(Ordering::Relaxed)
    {
        scan.restart(volume, origin);
    }
    if let Some(level) = host.level(host.dimension()) {
        let batch = next_batch(scan.cursor, scan.offsets.len(), SCAN_CELLS_PER_FRAME);
        for off in &scan.offsets[batch.start..batch.end] {
            let pos = [origin[0] + off[0], origin[1] + off[1], origin[2] + off[2]];
            if let Some(sample) = read_number_cell(host, level, pos, &cached) {
                scan.next.push(sample);
            }
        }
        scan.cursor = batch.next;
        if batch.completes_pass {
            std::mem::swap(&mut scan.current, &mut scan.next);
            scan.next.clear();
            let drawn = scan.current.len() as u32;
            let bars = |s: &LightSample| 1 + u32::from(s.block >= 10);
            let glyphs: u32 = scan.current.iter().map(bars).sum();
            let zero = scan.current.iter().filter(|s| s.block == 0).count() as u32;
            let counts = (drawn, glyphs, zero);
            if counts != scan.printed {
                scan.printed = counts;
                println!(
                    "moreoverlays: number pass cells={} drawn={} glyphs={} zero={}",
                    scan.volume.cells(),
                    counts.0,
                    counts.1,
                    counts.2
                );
            }
        }
    }
    plan_numbers(&scan.current, light)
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
        // The camera sits at the eye; the jar centres everything on the
        // truncated feet y and spans to the level's own height.
        let eye_height = host.camera().map_or(1.62, |c| f64::from(c.eye_height));
        let feet_y = event.view.camera[1] - eye_height;
        // `LevelRef::height` is `LevelHeightAccessor.getHeight`, the jar's
        // `levelHeight`. With no level handle the lattice collapses onto the
        // grid span.
        let level_height = host
            .level(host.dimension())
            .and_then(|level| level.height(host))
            .map_or(plane_y(feet_y) as i32 + 16, |(_, height)| height);
        let spans = chunk_spans(feet_y, level_height);
        report_chunk_plane(mode, f64::from(spans.y));
        report_chunk_spans(mode, spans);
        submit(
            event,
            plan_lines(
                mode,
                event.view.camera,
                eye_height,
                level_height,
                chunk_config(&cfg),
                48.0,
            ),
        );
    }

    let light_enabled = LIGHT_ENABLED.load(Ordering::Relaxed);
    if !light_enabled {
        return;
    }
    // The renderer is the live file's spawn_numbers, as the jar's
    // reloadHandlerInternal chooses it.
    let light = light_config(&cfg);
    // The scanner always advances: its cache is what keeps a block-0 cell
    // visible to the number renderer.
    let cross = scan_light(host, event.view.camera, &cfg, light);
    if light.numbers {
        let origin = feet_origin(host, event.view.camera);
        submit(event, number_scan(host, origin, &cfg, light));
    } else {
        submit(event, cross);
    }
}

// ---------------------------------------------------------------------------
// The config screen: the jar's ConfigScreen over this port's config file.
//
// The pin publishes a mod's own screen (`ClientHost::mod_screen_open`), the
// screen input hooks and real widgets (`mod_api::client::widgets`). The file
// is the state, so a row edits a draft and Save is the only writer, exactly
// as the jar's `ConfigScreen.save` is the only `ModConfigSpec.save`.

/// This mod's id: the screen's owner and the key of its config folder.
const MOD_ID: &str = "moreoverlays";
/// The id the game reports for a mod's own screen (`ScreenView.id`).
const MOD_SCREEN_ID: &str = "mod";
/// The panel's inset from the window's edges, and its widest size in GUI pixels.
const PANEL_MARGIN: f32 = 8.0;
const PANEL_MAX_WIDTH: f32 = 400.0;
/// One row's height, and a widget's height (vanilla's 20).
const ROW_HEIGHT: f32 = 22.0;
const WIDGET_HEIGHT: f32 = 20.0;
/// The title line above the category row, and the control column's width.
const TITLE_HEIGHT: f32 = 14.0;
const CONTROL_WIDTH: f32 = 150.0;
/// A text field holds a number, a colour or a boolean word.
const FIELD_LENGTH: usize = 24;
/// The panel's opaque near-black, the dim behind it, and its texts.
const PANEL_COLOUR: u32 = 0xF0_10_10_10;
const DIM_COLOUR: u32 = 0xC0_00_00_00;
const LABEL_COLOUR: u32 = 0xFF_FF_FF_FF;
const MUTED_COLOUR: u32 = 0xFF_A0_A0_A0;
const WARN_COLOUR: u32 = 0xFF_FF_55_55;

/// One row's widget on the screen: the config key it edits and the widget.
struct RowWidget {
    key: &'static str,
    id: WidgetId,
}

/// The open config screen: the model, its widgets and where each one is.
struct ScreenState {
    model: ConfigScreen,
    widgets: Widgets,
    rows: Vec<RowWidget>,
    prev_category: WidgetId,
    next_category: WidgetId,
    prev_page: WidgetId,
    next_page: WidgetId,
    undo: WidgetId,
    reset: WidgetId,
    save: WidgetId,
    back: WidgetId,
    /// Back was pressed: the screen hooks hold an immutable host, so the
    /// close is done by the next client tick, which has a mutable one.
    close_requested: bool,
    /// The text field whose text did not read as a value, drawn red.
    invalid: Option<WidgetId>,
}

/// The config screen, if it is open: one client, so one global.
static SCREEN: Mutex<Option<ScreenState>> = Mutex::new(None);

/// The screen lock; a poisoned lock is a bug in one of these short scopes, and
/// the state is plain data, so recovering it is safe.
fn screen_lock() -> std::sync::MutexGuard<'static, Option<ScreenState>> {
    SCREEN.lock().unwrap_or_else(|e| e.into_inner())
}

impl ScreenState {
    /// Builds the screen's widgets for the model's current page, restoring the
    /// keyboard focus to `focus`'s row when it is still shown.
    fn build(model: ConfigScreen, host: &dyn ClientHost, focus: Option<&'static str>) -> Self {
        let mut widgets = Widgets::new();
        let prev_category = widgets.add_button(Button::new([0.0; 4], Text::literal("<")));
        let next_category = widgets.add_button(Button::new([0.0; 4], Text::literal(">")));
        let prev_page = widgets.add_button(Button::new([0.0; 4], Text::literal("^")));
        let next_page = widgets.add_button(Button::new([0.0; 4], Text::literal("v")));
        let mut rows = Vec::new();
        for row in model.visible() {
            let value = model.value_text(row.key);
            let id = match row.kind {
                FieldKind::Bool => {
                    let label = format!("{}: {value}", row.label);
                    let button = Button::new([0.0; 4], Text::literal(label));
                    widgets.add_button(button)
                }
                FieldKind::Int | FieldKind::Float | FieldKind::Color => {
                    let mut field = TextField::new([0.0; 4], FIELD_LENGTH);
                    field.set_value(&value);
                    widgets.add_text_field(field)
                }
            };
            rows.push(RowWidget { key: row.key, id });
        }
        let undo = widgets.add_button(Button::new([0.0; 4], Text::literal("Undo Changes")));
        let reset = widgets.add_button(Button::new([0.0; 4], Text::literal("Reset Settings")));
        let save = widgets.add_button(Button::new([0.0; 4], Text::literal("Save")));
        let back = widgets.add_button(Button::new([0.0; 4], Text::literal("Back")));
        let mut state = Self {
            model,
            widgets,
            rows,
            prev_category,
            next_category,
            prev_page,
            next_page,
            undo,
            reset,
            save,
            back,
            close_requested: false,
            invalid: None,
        };
        if let Some(id) = state.row_id(focus) {
            state.widgets.set_focus(host, Some(id));
        }
        state
    }

    /// The widget of the row `key`, when it is on this page.
    fn row_id(&self, key: Option<&'static str>) -> Option<WidgetId> {
        let key = key?;
        self.rows.iter().find(|r| r.key == key).map(|r| r.id)
    }

    /// The row key of the focused widget.
    fn focused_key(&self) -> Option<&'static str> {
        let id = self.widgets.focused()?;
        self.rows.iter().find(|r| r.id == id).map(|r| r.key)
    }

    /// Rebuilds the widgets from the model, keeping the focus's row.
    fn refresh(&mut self, host: &dyn ClientHost) {
        let focus = self.focused_key();
        *self = Self::build(self.model.clone(), host, focus);
    }
}

/// Puts `rect` on widget `id`, button or field.
fn set_rect(widgets: &mut Widgets, id: WidgetId, rect: [f32; 4]) {
    if let Some(button) = widgets.button_mut(id) {
        button.rect = rect;
    } else if let Some(field) = widgets.text_field_mut(id) {
        field.rect = rect;
    }
}

/// Lays the widgets out over the panel: the category and page buttons on the
/// title's line, one control per row, the list buttons at the bottom.
fn layout(state: &mut ScreenState, panel: [f32; 4]) {
    let [x, y, w, h] = panel;
    let nav_y = y + TITLE_HEIGHT + 4.0;
    set_rect(
        &mut state.widgets,
        state.prev_category,
        [x + 6.0, nav_y, 20.0, WIDGET_HEIGHT],
    );
    set_rect(
        &mut state.widgets,
        state.next_category,
        [x + w - 26.0, nav_y, 20.0, WIDGET_HEIGHT],
    );
    set_rect(
        &mut state.widgets,
        state.prev_page,
        [x + w - 76.0, nav_y, 20.0, WIDGET_HEIGHT],
    );
    set_rect(
        &mut state.widgets,
        state.next_page,
        [x + w - 52.0, nav_y, 20.0, WIDGET_HEIGHT],
    );
    let rows_y = nav_y + WIDGET_HEIGHT + 8.0;
    let control_x = x + w - CONTROL_WIDTH - 6.0;
    for (index, row) in state.rows.iter().enumerate() {
        let row_y = rows_y + index as f32 * ROW_HEIGHT;
        set_rect(
            &mut state.widgets,
            row.id,
            [control_x, row_y, CONTROL_WIDTH, WIDGET_HEIGHT],
        );
    }
    let bottom_y = y + h - WIDGET_HEIGHT - 6.0;
    let button_w = ((w - 12.0 - 3.0 * 4.0) / 4.0).floor();
    let ids = [state.undo, state.reset, state.save, state.back];
    for (index, id) in ids.into_iter().enumerate() {
        let bx = x + 6.0 + index as f32 * (button_w + 4.0);
        set_rect(
            &mut state.widgets,
            id,
            [bx, bottom_y, button_w, WIDGET_HEIGHT],
        );
    }
}

/// Draw the config screen over the world: the panel, the category and page
/// readouts, the row labels and the widgets.
pub fn draw_config_screen(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if host.mod_screen() != Some(MOD_ID) {
        return;
    }
    let mut guard = screen_lock();
    let Some(state) = guard.as_mut() else {
        return;
    };
    let draw: &mut dyn DrawContext = &mut *event.draw;
    let [width, height] = draw.size();
    let panel_width = (width - 2.0 * PANEL_MARGIN).clamp(160.0, PANEL_MAX_WIDTH);
    let panel_x = ((width - panel_width) / 2.0).floor();
    let panel = [
        panel_x,
        PANEL_MARGIN,
        panel_width,
        (height - 2.0 * PANEL_MARGIN).max(WIDGET_HEIGHT),
    ];
    layout(state, panel);
    draw.fill([0.0, 0.0, width, height], DIM_COLOUR);
    draw.fill(panel, PANEL_COLOUR);
    draw.text(
        SCREEN_TITLE,
        [panel_x + 6.0, panel[1] + 4.0],
        LABEL_COLOUR,
        false,
    );
    let category = state.model.category();
    draw.text(
        category.title,
        [panel_x + 30.0, panel[1] + TITLE_HEIGHT + 10.0],
        LABEL_COLOUR,
        false,
    );
    let page = format!("{}/{}", state.model.page() + 1, state.model.page_count());
    draw.text(
        &page,
        [
            panel_x + panel_width - 106.0,
            panel[1] + TITLE_HEIGHT + 10.0,
        ],
        MUTED_COLOUR,
        false,
    );
    let rows_y = panel[1] + TITLE_HEIGHT + 4.0 + WIDGET_HEIGHT + 8.0;
    for (index, row) in state.model.visible().iter().enumerate() {
        let y = rows_y + index as f32 * ROW_HEIGHT;
        draw.text(row.label, [panel_x + 6.0, y + 6.0], LABEL_COLOUR, false);
    }
    let status = if state.model.saveable() {
        "unsaved changes"
    } else {
        "saved"
    };
    draw.text(
        status,
        [panel_x + 6.0, panel[1] + panel[3] - WIDGET_HEIGHT - 24.0],
        MUTED_COLOUR,
        false,
    );
    if let Some(id) = state.invalid {
        let label = state
            .rows
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.key)
            .unwrap_or("value");
        draw.text(
            &format!("{label}: unreadable value"),
            [panel_x + 90.0, panel[1] + panel[3] - WIDGET_HEIGHT - 24.0],
            WARN_COLOUR,
            false,
        );
    }
    let mouse = event.screen.mouse;
    let _ = state.widgets.draw(draw, host, mouse);
}

/// The outcome of one widget input, applied to the model: a button press acts
/// on its row or control, a field edit updates its value.
fn apply_outcome(host: &dyn ClientHost, outcome: Outcome) {
    match outcome {
        Outcome::Pressed(id) => press(host, id),
        Outcome::Submitted(id) | Outcome::Changed(id) => apply_field(id),
        _ => {}
    }
}

/// One button press: a row toggles (booleans) or focuses (fields are edited by
/// their own clicks), the controls move, save or close.
fn press(host: &dyn ClientHost, id: WidgetId) {
    let mut guard = screen_lock();
    let Some(state) = guard.as_mut() else {
        return;
    };
    let mut refresh = true;
    let row_key = state.rows.iter().find(|r| r.id == id).map(|r| r.key);
    if let Some(key) = row_key {
        state.model.toggle(key);
        println!(
            "moreoverlays: config screen set {key}={} saveable={}",
            state.model.value_text(key),
            state.model.saveable()
        );
    } else if id == state.prev_category {
        state.model.prev_category();
        println!(
            "moreoverlays: config screen category {}",
            state.model.category().id
        );
    } else if id == state.next_category {
        state.model.next_category();
        println!(
            "moreoverlays: config screen category {}",
            state.model.category().id
        );
    } else if id == state.prev_page {
        state.model.prev_page();
        println!(
            "moreoverlays: config screen page {}/{}",
            state.model.page() + 1,
            state.model.page_count()
        );
    } else if id == state.next_page {
        state.model.next_page();
        println!(
            "moreoverlays: config screen page {}/{}",
            state.model.page() + 1,
            state.model.page_count()
        );
    } else if id == state.undo {
        state.model.undo();
        println!("moreoverlays: config screen undo");
    } else if id == state.reset {
        state.model.reset();
        println!("moreoverlays: config screen reset");
    } else if id == state.save {
        save(host, state);
    } else if id == state.back {
        state.close_requested = true;
        refresh = false;
    } else {
        refresh = false;
    }
    if refresh {
        state.refresh(host);
    }
}

/// Writes the draft through the pin's config file service: the live-reload
/// poll then reads it back and prints the `config loaded` line the e2e asserts.
/// Every field's text is folded into the draft first, so a value typed but not
/// submitted is saved too.
fn save(host: &dyn ClientHost, state: &mut ScreenState) {
    let rows: Vec<(&'static str, WidgetId)> = state.rows.iter().map(|r| (r.key, r.id)).collect();
    for (key, id) in rows {
        if let Some(text) = state
            .widgets
            .text_field(id)
            .map(|field| field.value().to_owned())
        {
            state.model.set_text(key, &text);
        }
    }
    let path = config_path();
    let text = state.model.save_text();
    match host.config_files().write(&path, text.as_bytes()) {
        Ok(()) => {
            state.model.mark_saved();
            println!(
                "moreoverlays: config screen saved chunkbounds.middle={} saveable={}",
                state.model.value_text("chunkbounds.middle"),
                state.model.saveable()
            );
        }
        Err(err) => println!("moreoverlays: config screen save failed: {err}"),
    }
}

/// A text field changed or was submitted: parse its text into its row.
fn apply_field(id: WidgetId) {
    let mut guard = screen_lock();
    let Some(state) = guard.as_mut() else {
        return;
    };
    let Some(text) = state
        .widgets
        .text_field(id)
        .map(|field| field.value().to_owned())
    else {
        return;
    };
    let Some(key) = state.rows.iter().find(|r| r.id == id).map(|r| r.key) else {
        return;
    };
    if state.model.set_text(key, &text) {
        state.invalid = None;
        println!(
            "moreoverlays: config screen set {key}={} saveable={}",
            state.model.value_text(key),
            state.model.saveable()
        );
    } else {
        state.invalid = Some(id);
    }
}

/// Opens the mod's own screen from the live config, or reports why not.
fn open_config_screen(host: &mut dyn ClientHost) {
    if !host.on(MOD_ID) {
        return;
    }
    if host.mod_screen() == Some(MOD_ID) {
        return;
    }
    if !host.mod_screen_open(MOD_ID) {
        println!("moreoverlays: config screen refused (another screen is open)");
        return;
    }
    ensure_loaded(host);
    let model = ConfigScreen::open(live_config());
    println!(
        "moreoverlays: config screen opened title={} category={} page={}/{} rows={}",
        model.title(),
        model.category().id,
        model.page() + 1,
        model.page_count(),
        model.visible().len()
    );
    let mut guard = screen_lock();
    *guard = Some(ScreenState::build(model, host, None));
}
/// Parse three position words, or None when any is not an integer.
fn parse_pos(x: &str, y: &str, z: &str) -> Option<[i32; 3]> {
    Some([x.parse().ok()?, y.parse().ok()?, z.parse().ok()?])
}

/// `/moreoverlays dims <entity>`: the registered dimensions of one entity
/// type (`ItemsHost::entity_type_dimensions`, the read that unblocked the
/// placement gate), as a parsed line.
fn print_dims(host: &dyn ClientHost, id: &str) {
    match host.entity_type_dimensions(id) {
        Some(dims) => println!(
            "moreoverlays: {}",
            dims_readback(id, dims.width, dims.height, dims.eye_height)
        ),
        None => println!("moreoverlays: dims {id} unknown"),
    }
}

/// `/moreoverlays placement <entity> [x y z]`: the halves of the jar's
/// `ON_GROUND` test at one cell (the player's feet cell by default) - whether
/// the block below is a valid spawn surface for the type, whether the feet
/// cell and the headroom are empty-spawn blocks (not a full cube, no fluid)
/// and whether its spawn AABB is collision-free.
fn print_placement(host: &dyn ClientHost, id: &str, pos: [i32; 3]) {
    let Some(dims) = host.entity_type_dimensions(id) else {
        println!("moreoverlays: placement {id} unknown");
        return;
    };
    let scale = spawn_dimensions_scale(id);
    let aabb = spawn_box(
        pos,
        SpawnDims {
            width: dims.width,
            height: dims.height,
        },
        scale,
    );
    let below = [pos[0], pos[1] - 1, pos[2]];
    let above = [pos[0], pos[1] + 1, pos[2]];
    let Some(level) = host.level(host.dimension()) else {
        println!("moreoverlays: placement {id} no level");
        return;
    };
    let valid_spawn = level
        .block_state(host, below)
        .and_then(|state| host.block_states().is_valid_spawn(state, id))
        .unwrap_or(false);
    // A position whose fluid cannot be read is treated as liquid, as the
    // scan's own read does: a guess the other way could claim a spawn in water.
    let liquid = |p: [i32; 3]| {
        level
            .fluid_shape(host, p)
            .map(|boxes| !boxes.is_empty())
            .unwrap_or(true)
    };
    let cell_liquid = liquid(pos);
    let above_liquid = liquid(above);
    let empty_cell = empty_spawn(is_full_block(&host.block_collision(pos)), cell_liquid);
    let empty_above = empty_spawn(is_full_block(&host.block_collision(above)), above_liquid);
    let fits = on_ground(valid_spawn, empty_cell, empty_above)
        && !level.has_collisions(host, aabb).unwrap_or(true);
    println!(
        "moreoverlays: {}",
        placement_readback(
            id,
            pos,
            aabb,
            valid_spawn,
            empty_cell,
            empty_above,
            cell_liquid,
            above_liquid,
            fits
        )
    );
}

/// Declare `/moreoverlays config`, `/moreoverlays dims` and
/// `/moreoverlays placement` in this client's own command tree, so the chat
/// box completes and lists them.
pub fn declare_client_commands(event: &mut RegisterClientCommandsEvent<'_>) {
    event.commands.push(Command::new("moreoverlays"));
    event.commands.push(Command::new("moreoverlays config"));
    event.commands.push(Command::new("moreoverlays dims"));
    event.commands.push(Command::new("moreoverlays placement"));
}

/// `/moreoverlays config` opens the screen, `dims`/`placement` print their
/// readbacks; `/moreoverlays` prints the usage. Anything else goes on to the
/// game and the server.
pub fn client_command(host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
    let words: Vec<&str> = event.command.split_whitespace().collect();
    match words.as_slice() {
        ["moreoverlays", "config"] => {
            open_config_screen(host);
            Flow::Cancel
        }
        ["moreoverlays", "dims", id] => {
            print_dims(host, id);
            Flow::Cancel
        }
        ["moreoverlays", "placement", id] => {
            let pos = feet_origin(host, [0.0; 3]);
            print_placement(host, id, pos);
            Flow::Cancel
        }
        ["moreoverlays", "placement", id, x, y, z] => {
            match parse_pos(x, y, z) {
                Some(pos) => print_placement(host, id, pos),
                None => {
                    let _ = host.chat_line(Text::literal(
                        "moreoverlays: usage /moreoverlays placement <entity> [x y z]",
                    ));
                }
            }
            Flow::Cancel
        }
        ["moreoverlays"] => {
            let _ = host.chat_line(Text::literal(
                "moreoverlays: use /moreoverlays config, dims <entity> or placement <entity> [x y z]",
            ));
            Flow::Cancel
        }
        _ => Flow::Continue,
    }
}

/// A key over our screen: the widgets take it (Tab moves the focus, Enter or
/// Space presses the focused button, typing edits a field). Escape is the
/// game's and closes the mod screen.
pub fn on_screen_key(host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
    if host.mod_screen() != Some(MOD_ID) || event.key == "key.keyboard.escape" {
        return Flow::Continue;
    }
    let outcome = {
        let mut guard = screen_lock();
        let Some(state) = guard.as_mut() else {
            return Flow::Continue;
        };
        state.widgets.key_pressed(host, event.key, event.modifiers)
    };
    apply_outcome(host, outcome);
    if outcome.handled() {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

/// A mouse press over our screen goes to the widgets.
pub fn on_screen_mouse(
    host: &dyn ClientHost,
    event: &mut ScreenMouseButtonPressedPreEvent<'_>,
) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    let outcome = {
        let mut guard = screen_lock();
        let Some(state) = guard.as_mut() else {
            return Flow::Continue;
        };
        state
            .widgets
            .mouse_pressed(host, event.screen.mouse, event.button, event.modifiers)
    };
    apply_outcome(host, outcome);
    if outcome.handled() {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

/// The release ends a drag the widgets began.
pub fn on_screen_mouse_released(
    host: &dyn ClientHost,
    event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    let outcome = {
        let mut guard = screen_lock();
        let Some(state) = guard.as_mut() else {
            return Flow::Continue;
        };
        state.widgets.mouse_released(event.button)
    };
    if outcome.handled() {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

/// A held-button movement selects text as the field does.
pub fn on_screen_mouse_dragged(
    host: &dyn ClientHost,
    event: &mut ScreenMouseDraggedPreEvent<'_>,
) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    let outcome = {
        let mut guard = screen_lock();
        let Some(state) = guard.as_mut() else {
            return Flow::Continue;
        };
        state
            .widgets
            .mouse_dragged(host, event.screen.mouse, event.button)
    };
    if outcome.handled() {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

/// A typed character over our screen goes to the focused field.
pub fn on_screen_char(host: &dyn ClientHost, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    let outcome = {
        let mut guard = screen_lock();
        let Some(state) = guard.as_mut() else {
            return Flow::Continue;
        };
        state.widgets.char_typed(host, event.c)
    };
    if outcome.handled() {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

/// The screen is being replaced or closed: forget it (Escape, another screen
/// opening and the game's own close all arrive here).
pub fn on_screen_closing(event: &ScreenClosingEvent<'_>) {
    if event.screen.id != MOD_SCREEN_ID {
        return;
    }
    if screen_lock().take().is_some() {
        println!("moreoverlays: config screen closed");
    }
}
