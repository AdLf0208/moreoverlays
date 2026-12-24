//! Pure chunk-boundary overlay rules, translated from the cached jar's own
//! `ChunkBoundsHandler`, its `RenderMode` enum and `ChunkConfig.class` constants.
//!
//! Nothing here names a `mod_api` type or touches the game: the glue in
//! `support.rs` turns the plain [`Line`]s into SDK world lines. That is what
//! lets this file be unit-tested with `cargo test` alone.

use std::borrow::Cow;

/// A plain world-space line. The glue converts it to a `mod_api::WorldLine`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Start in world-space blocks.
    pub from: [f64; 3],
    /// End in world-space blocks.
    pub to: [f64; 3],
    /// Packed `0xAARRGGBB`, including alpha.
    pub color: u32,
    /// Width in screen pixels.
    pub width: f32,
}

/// The four `ChunkBoundsHandler$RenderMode` values, in the jar's ordinal order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderMode {
    /// The jar's initial mode (`ChunkBoundsHandler.<clinit>` puts `NONE`).
    #[default]
    None,
    Corners,
    Grid,
    Regions,
}

impl RenderMode {
    /// `ChunkBoundsHandler.toggleMode()` advances the ordinal modulo 4.
    pub fn next(self) -> Self {
        match self {
            Self::None => Self::Corners,
            Self::Corners => Self::Grid,
            Self::Grid => Self::Regions,
            Self::Regions => Self::None,
        }
    }

    /// The enum name the jar prints on the action bar.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Corners => "CORNERS",
            Self::Grid => "GRID",
            Self::Regions => "REGIONS",
        }
    }
}

/// The action-bar line an F9 press shows: `ChunkBoundsHandler.toggleMode`
/// concatenates `ChatFormatting.RED` and the mode's name onto
/// `"Chunk Border Overlay: "` and displays it with
/// `LocalPlayer.displayClientMessage(component, true)`.
pub fn chunk_action_bar(mode: RenderMode) -> String {
    format!("Chunk Border Overlay: {}", mode.as_str())
}

/// Blocks per chunk, from Minecraft's chunk grid the jar draws on.
pub const CHUNK_SIZE: i32 = 16;
/// Blocks per region (`ChunkBoundsHandler.REGION_SIZEX/Z`).
pub const REGION_SIZE: i32 = 512;

// Defaults read from the cached jar's `ChunkConfig.class` constant pool (javap of
// `defineInRange`/`define` push values), not from the mod's name or docs.
pub const EDGE_RADIUS_DEFAULT: i32 = 1;
pub const SHOW_MIDDLE_DEFAULT: bool = true;
pub const THICK_DEFAULT: bool = false;
pub const EDGE_COLOR: u32 = 0xFFFF_0000; // render_chunkEdgeColor = 16711680
pub const GRID_COLOR: u32 = 0xFF00_FF00; // render_chunkGridColor = 65280
pub const MIDDLE_COLOR: u32 = 0xFFFF_FF00; // render_chunkMiddleColor = 16776960

/// The chunk-boundary settings the renderer carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkConfig {
    /// `chunkbounds.radius`: chunks of grid around the current one.
    pub edge_radius: i32,
    /// `chunkbounds.middle`: draw the current chunk's middle cross.
    pub show_middle: bool,
    /// `rendersettings.chunk_line_thick`: thicker lines.
    pub thick: bool,
    /// `render_chunkEdgeColor`: the radius lattice, corner legs and region
    /// borders.
    pub edge_color: u32,
    /// `render_chunkGridColor`: the current chunk's four boundaries.
    pub grid_color: u32,
    /// `render_chunkMiddleColor`: the middle cross.
    pub middle_color: u32,
}

impl Default for ChunkConfig {
    fn default() -> Self {
        Self {
            edge_radius: EDGE_RADIUS_DEFAULT,
            show_middle: SHOW_MIDDLE_DEFAULT,
            thick: THICK_DEFAULT,
            edge_color: EDGE_COLOR,
            grid_color: GRID_COLOR,
            middle_color: MIDDLE_COLOR,
        }
    }
}

/// The jar's y for the flattened leftovers: `(int) player.getY()`, the
/// truncated feet y.
///
/// `ChunkBoundsRenderer.renderOverlays` centres every span on it
/// ([`chunk_spans`]); the corner legs and region borders this port still draws
/// flat sit on it.
pub fn plane_y(feet_y: f64) -> f64 {
    feet_y.trunc()
}

/// The jar's vertical spans for one chunk-overlay frame.
///
/// `ChunkBoundsRenderer.renderOverlays` (javap of the cached jar) centres every
/// line on the player's truncated feet y (`(int) player.getY()`) and the level's
/// own height (`levelHeight`): the current chunk's grid boundary spans
/// `minY..maxY` and the radius lattice and middle marker `bottomY..levelHeight`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSpans {
    /// The jar's `(int) player.getY()`: everything is centred on it.
    pub y: i32,
    /// The grid span's bottom: `min(levelHeight, y - 16)`.
    pub min_y: i32,
    /// The grid span's top: `min(levelHeight, y + 16)`.
    pub max_y: i32,
    /// The lattice span's bottom: `min(minY, 0)`.
    pub bottom_y: i32,
    /// The level's height, the jar's `levelHeight`.
    pub level_height: i32,
}

impl ChunkSpans {
    /// The parsed readback line's fields.
    pub fn readback(&self) -> String {
        format!(
            "y={} grid={}..{} lattice={}..{}",
            self.y, self.min_y, self.max_y, self.bottom_y, self.level_height
        )
    }
}

/// The jar's spans for a player feet y and the level's height.
pub fn chunk_spans(feet_y: f64, level_height: i32) -> ChunkSpans {
    let y = plane_y(feet_y) as i32;
    let min_y = level_height.min(y - 16);
    let max_y = level_height.min(y + 16);
    ChunkSpans {
        y,
        min_y,
        max_y,
        bottom_y: min_y.min(0),
        level_height,
    }
}

/// Append one vertical segment: the jar's `renderEdge`/`renderGrid` shape,
/// from `span.0` to `span.1` at `(x, z)`.
fn push_post(out: &mut Vec<Line>, x: f64, z: f64, span: (f64, f64), color: u32, width: f32) {
    out.push(Line {
        from: [x, span.0, z],
        to: [x, span.1, z],
        color,
        width,
    });
}

/// Plan the world lines for one frame.
///
/// `eye` is the camera position in blocks and `eye_height` its height above the
/// feet; `level_height` is the level's own height (the jar's `levelHeight`) and
/// `extent` bounds how far from the camera any endpoint may be. Every line is
/// the jar's vertical segment (see [`ChunkSpans`]), so the glue can draw them
/// with the world's depth test disabled and see the whole grid.
pub fn plan_lines(
    mode: RenderMode,
    eye: [f64; 3],
    eye_height: f64,
    level_height: i32,
    cfg: ChunkConfig,
    extent: f64,
) -> Vec<Line> {
    if mode == RenderMode::None {
        return Vec::new();
    }

    let spans = chunk_spans(eye[1] - eye_height, level_height);
    // The flattened leftovers (corner legs, region borders) keep the jar's y.
    let y = f64::from(spans.y);
    let width = if cfg.thick { 4.0 } else { 2.0 };
    let [ex, _, ez] = eye;
    let (xmin, xmax) = (ex - extent, ex + extent);
    let (zmin, zmax) = (ez - extent, ez + extent);
    let cx = (ex / CHUNK_SIZE as f64).floor() as i32;
    let cz = (ez / CHUNK_SIZE as f64).floor() as i32;
    let lattice = (f64::from(spans.bottom_y), f64::from(spans.level_height));
    let mut out = Vec::new();
    // The radius loop precedes the mode switch (javap), so every mode draws a
    // vertical post at every lattice intersection, bottomY..levelHeight.
    let r = cfg.edge_radius.max(0);
    for kx in (cx - r)..=(cx + r + 1) {
        let x = (kx * CHUNK_SIZE) as f64;
        if x < xmin || x > xmax {
            continue;
        }
        for kz in (cz - r)..=(cz + r + 1) {
            let z = (kz * CHUNK_SIZE) as f64;
            if z < zmin || z > zmax {
                continue;
            }
            push_post(&mut out, x, z, lattice, cfg.edge_color, width);
        }
    }
    // chunk_ShowMiddle is one renderEdge at the chunk centre, also before the
    // mode switch.
    if cfg.show_middle {
        let mx = (cx * CHUNK_SIZE + CHUNK_SIZE / 2) as f64;
        let mz = (cz * CHUNK_SIZE + CHUNK_SIZE / 2) as f64;
        push_post(&mut out, mx, mz, lattice, cfg.middle_color, width);
    }
    match mode {
        RenderMode::None => {}
        RenderMode::Corners => {
            // The jar's CORNERS mode marks each chunk corner with two short
            // axis-aligned legs pointing back into the current chunk.
            let leg = 3.0;
            for dx in [0, 1] {
                for dz in [0, 1] {
                    let x = ((cx + dx) * CHUNK_SIZE) as f64;
                    let z = ((cz + dz) * CHUNK_SIZE) as f64;
                    let sx = if dx == 0 { 1.0 } else { -1.0 };
                    let sz = if dz == 0 { 1.0 } else { -1.0 };
                    out.push(Line {
                        from: [x, y, z],
                        to: [x + sx * leg, y, z],
                        color: cfg.edge_color,
                        width,
                    });
                    out.push(Line {
                        from: [x, y, z],
                        to: [x, y, z + sz * leg],
                        color: cfg.edge_color,
                        width,
                    });
                }
            }
        }
        RenderMode::Grid => {
            // The four renderGrid calls: a post every block along each of the
            // current chunk's boundaries, spanning minY..maxY.
            let grid = (f64::from(spans.min_y), f64::from(spans.max_y));
            let (x1, z1) = ((cx * CHUNK_SIZE) as f64, (cz * CHUNK_SIZE) as f64);
            let (x2, z2) = (x1 + CHUNK_SIZE as f64, z1 + CHUNK_SIZE as f64);
            for i in 0..=CHUNK_SIZE {
                let d = f64::from(i);
                push_post(&mut out, x1, z1 + d, grid, cfg.grid_color, width);
                push_post(&mut out, x2, z1 + d, grid, cfg.grid_color, width);
                push_post(&mut out, x1 + d, z1, grid, cfg.grid_color, width);
                push_post(&mut out, x1 + d, z2, grid, cfg.grid_color, width);
            }
        }
        RenderMode::Regions => {
            // `ChunkBoundsHandler.REGION_SIZEX/Z`: 512-block region borders,
            // drawn in the edge colour after the shared lattice and cross.
            let rx = (ex / REGION_SIZE as f64).floor() as i32;
            let rz = (ez / REGION_SIZE as f64).floor() as i32;
            for k in (rx - 1)..=(rx + 1) {
                let x = (k * REGION_SIZE) as f64;
                if x >= xmin && x <= xmax {
                    out.push(Line {
                        from: [x, y, zmin],
                        to: [x, y, zmax],
                        color: cfg.edge_color,
                        width,
                    });
                }
            }
            for k in (rz - 1)..=(rz + 1) {
                let z = (k * REGION_SIZE) as f64;
                if z >= zmin && z <= zmax {
                    out.push(Line {
                        from: [xmin, y, z],
                        to: [xmax, y, z],
                        color: cfg.edge_color,
                        width,
                    });
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Slice 2: the light / mob-spawn overlay.
//
// Everything below is the jar's own `LightScannerVanilla.getSpawnModeAt` rule
// and the `Config.class` spawn-colour defaults, expressed without a `mod_api`
// type so the glue can be proved without a game. The bytecode is unambiguous:
//   block light >= saveLevel            -> mode 0 (SAFE, no cross / green number)
//   else sky light  >= saveLevel        -> mode 1 (NIGHT, yellow cross/number)
//   else                                -> mode 2 (ALWAYS, red cross/number)

/// The three spawn modes `getSpawnModeAt` can return (`0`, `1`, `2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnMode {
    /// No mob can spawn: the cell is lit. No cross in cross mode; green number.
    Safe,
    /// Mobs can spawn at night: block light 0 but sky light is present. Yellow.
    Night,
    /// Mobs can spawn always: block light and sky light are both below save level. Red.
    Always,
}

/// One scanned cell's two stored light layers, 0 to 15, plus its block position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightSample {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub block: i32,
    pub sky: i32,
}

/// The light overlay's state: the jar's one `enabled` flag toggled by the F7
/// key, with the renderer chosen by the config's `rendersettings.spawn_numbers`
/// (`LightOverlayHandler.reloadHandlerInternal` picks `NumberOverlayRenderer`
/// iff that setting is true, else `CrossOverlayRenderer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightOverlay {
    /// `enabled` is false: nothing is drawn.
    Off,
    /// `enabled` and `spawn_numbers` false: the jar's `CrossOverlayRenderer`.
    Cross,
    /// `enabled` and `spawn_numbers` true: the jar's `NumberOverlayRenderer`.
    Number,
}

impl LightOverlay {
    /// The name the parsed readback line carries.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Cross => "CROSS",
            Self::Number => "NUMBER",
        }
    }
}

/// The overlay's state from the jar's one enabled flag and the config's
/// renderer choice. The key never selects a renderer: the jar's
/// `ClientRegistrationHandler` only flips `enabled` (`setEnabled(!isEnabled())`)
/// and `reloadHandlerInternal` reads `render_spawnNumbers` when it builds the
/// renderer.
pub fn light_overlay(enabled: bool, spawn_numbers: bool) -> LightOverlay {
    if !enabled {
        LightOverlay::Off
    } else if spawn_numbers {
        LightOverlay::Number
    } else {
        LightOverlay::Cross
    }
}

/// The action-bar line an F7 press shows: `LightOverlayHandler.setEnabled`
/// announces `"Light Overlay Enabled"` or `"Light Overlay Disabled"` (in
/// `ChatFormatting.YELLOW`) with `displayClientMessage(component, true)`.
pub fn light_action_bar(enabled: bool) -> &'static str {
    if enabled {
        "Light Overlay Enabled"
    } else {
        "Light Overlay Disabled"
    }
}

/// The jar's light-overlay defaults, read from `Config.class` bytecode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightConfig {
    /// `light.saveLevel` = 1: the first light level where no mob can spawn.
    pub save_level: i32,
    /// `rendersettings.spawn_numbers` = false: draw crosses, not numbers.
    pub numbers: bool,
    /// `rendersettings.spawn_line_width` = 2.0.
    pub line_width: f32,
    /// `rendersettings.spawn_number_scale` = 0.07.
    pub number_scale: f32,
    /// `render_spawnAlwaysColor` = 0xFF0000.
    pub always_color: u32,
    /// `render_spawnNightColor` = 0xFFFF00.
    pub night_color: u32,
    /// `render_spawnSafeColor` = 0x00FF00.
    pub safe_color: u32,
}

impl Default for LightConfig {
    fn default() -> Self {
        Self {
            save_level: 1,
            numbers: false,
            line_width: LINE_WIDTH_DEFAULT,
            number_scale: NUMBER_SCALE_DEFAULT,
            always_color: SPAWN_ALWAYS_COLOR,
            night_color: SPAWN_NIGHT_COLOR,
            safe_color: SPAWN_SAFE_COLOR,
        }
    }
}

// ---------------------------------------------------------------------------
// Slice 3: the file-backed config reader.
//
// The jar's `config/Config.class` declares every setting with `define`/`defineInRange`;
// their defaults are already constants in this file. This slice adds the reader:
// a `key=value` stream from the package's own config file is parsed into a
// `OverlayConfig`, with each value clamped to the range the jar declares. The glue in
// `support.rs` reads the file once from `host.config_files()` and feeds these
// values to both overlays. Nothing here names a `mod_api` type.

/// Every setting from `Config.class` this port consumes or records.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayConfig {
    // light.*
    pub save_level: i32,
    pub uprange: i32,
    pub downrange: i32,
    pub hrange: i32,
    pub ignore_layer: bool,
    pub ignore_spawn_list: bool,
    pub simple_check: bool,
    pub update_interval_frames: i32,
    // rendersettings.*
    pub spawn_numbers: bool,
    pub spawn_line_width: f32,
    pub spawn_number_scale: f32,
    pub spawn_always_color: u32,
    pub spawn_night_color: u32,
    pub spawn_safe_color: u32,
    pub chunk_line_thick: bool,
    pub chunk_edge_color: u32,
    pub chunk_grid_color: u32,
    pub chunk_middle_color: u32,
    // chunkbounds.*
    pub edge_radius: i32,
    pub show_middle: bool,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            save_level: 1,
            uprange: 4,
            downrange: 16,
            hrange: 16,
            ignore_layer: false,
            ignore_spawn_list: false,
            simple_check: false,
            update_interval_frames: 10,
            spawn_numbers: false,
            spawn_line_width: LINE_WIDTH_DEFAULT,
            spawn_number_scale: NUMBER_SCALE_DEFAULT,
            spawn_always_color: SPAWN_ALWAYS_RGB,
            spawn_night_color: SPAWN_NIGHT_RGB,
            spawn_safe_color: SPAWN_SAFE_RGB,
            chunk_line_thick: false,
            chunk_edge_color: EDGE_RGB,
            chunk_grid_color: GRID_RGB,
            chunk_middle_color: MIDDLE_RGB,
            edge_radius: EDGE_RADIUS_DEFAULT,
            show_middle: SHOW_MIDDLE_DEFAULT,
        }
    }
}

/// The declared bounds of `light.saveLevel` (`defineInRange` in `Config.class`).
pub const SAVE_LEVEL_MIN: i32 = 0;
pub const SAVE_LEVEL_MAX: i32 = 15;
/// The declared bounds of the three `light.*range` settings.
pub const SCAN_RANGE_MIN: i32 = 0;
pub const SCAN_RANGE_MAX: i32 = 64;
/// The declared bounds of `chunkbounds.radius`.
pub const RADIUS_MIN: i32 = 0;
pub const RADIUS_MAX: i32 = 16;
/// The declared bounds of `light.update_interval_frames`.
pub const UPDATE_INTERVAL_MIN: i32 = 1;
pub const UPDATE_INTERVAL_MAX: i32 = 1200;
/// `rendersettings.spawn_number_scale` is declared
/// `defineInRange(name, 0.07, 0.005, 0.5)` in `Config.class`.
pub const NUMBER_SCALE_DEFAULT: f32 = 0.07;
pub const NUMBER_SCALE_MIN: f32 = 0.005;
pub const NUMBER_SCALE_MAX: f32 = 0.5;
/// `rendersettings.spawn_line_width` is declared
/// `defineInRange(name, 2.0, 0.0, f64::MAX)` in `Config.class`, so the jar's
/// own range is the whole non-negative double line. The SDK's width is an f32,
/// so the f64 ceiling saturates at [`f32::MAX`]; the draw itself refuses a
/// non-positive width, so [`LINE_WIDTH_RENDER_FLOOR`] is what a zero (the jar's
/// declared minimum, where the jar still draws its thin 1 px line) is drawn at.
pub const LINE_WIDTH_DEFAULT: f32 = 2.0;
pub const LINE_WIDTH_MIN: f32 = 0.0;
pub const LINE_WIDTH_MAX: f32 = f32::MAX;
/// The smallest width the line draw shows; the SDK refuses `<= 0`.
pub const LINE_WIDTH_RENDER_FLOOR: f32 = 0.1;
/// The widest line the world draw is asked for. The jar declares no upper
/// bound, but the line is expanded in screen space (`offset = width / screen`
/// in the pin's `vs_debug_line`): a line wider than twice the view already
/// covers it, and at the literal `f32::MAX` the GPU path collapsed the quad
/// (measured in game at `c666da0`: red 2543, below the 6175 of a 16 px line).
/// 4096 px is above every view this campaign runs (1280x720 frames) and far
/// below the measured breakdown.
pub const MAX_DRAW_WIDTH: f32 = 4096.0;

/// The jar's own TOML key path for a setting, mapped onto this file's flat
/// spelling. The jar writes its settings under three tables (`Config.class`):
/// `[lightoverlay]` for every light setting (`saveLevel`, `uprange`,
/// `downrange`, `hrange`, `ignoreLayer`, `ignoreSpawnList`, `simpleCheck`,
/// `update_interval_frames`, `spawn_numbers`), `[chunkbounds]` for the chunk
/// radius and middle cross (already this file's spelling) and
/// `[rendersettings]` for the colours (`chunk_edge_color`, `chunk_grid_color`,
/// `chunk_mid_color`, `spawn_always_color`, `spawn_night_color`,
/// `spawn_safe_color`) and the line width/thickness. So a pack carrying the
/// Java mod's values keeps working. Every other key passes through unchanged.
fn canonical_key(key: &str) -> &str {
    match key {
        // [lightoverlay]
        "lightoverlay.saveLevel" => "light.saveLevel",
        "lightoverlay.uprange" => "light.uprange",
        "lightoverlay.downrange" => "light.downrange",
        "lightoverlay.hrange" => "light.hrange",
        "lightoverlay.ignoreLayer" => "light.ignoreLayer",
        "lightoverlay.ignoreSpawnList" => "light.ignoreSpawnList",
        "lightoverlay.simpleCheck" => "light.simpleCheck",
        "lightoverlay.update_interval_frames" => "light.update_interval_frames",
        "lightoverlay.spawn_numbers" => "rendersettings.spawn_numbers",
        // [rendersettings]
        "rendersettings.spawn_always_color" => "render_spawnAlwaysColor",
        "rendersettings.spawn_night_color" => "render_spawnNightColor",
        "rendersettings.spawn_safe_color" => "render_spawnSafeColor",
        "rendersettings.chunk_edge_color" => "render_chunkEdgeColor",
        "rendersettings.chunk_grid_color" => "render_chunkGridColor",
        "rendersettings.chunk_mid_color" => "render_chunkMiddleColor",
        other => other,
    }
}

/// Parse the jar's `key=value` config stream into an [`OverlayConfig`], starting from
/// the jar defaults. An unknown key is ignored; a malformed value keeps the
/// default; a value outside its declared range clamps to the nearest bound.
/// Colour values accept `0xRRGGBB`, `#RRGGBB` or plain decimal, and are stored
/// as jar-side RGB (the glue adds the alpha when it makes a world line).
pub fn parse_config(text: &str) -> OverlayConfig {
    let mut cfg = OverlayConfig::default();
    // The jar's file is TOML: a `[section]` header applies to every bare key
    // below it until the next header (`[lightoverlay]`, `[chunkbounds]`,
    // `[rendersettings]`; javap of `Config.class`). This file's own writer
    // emits dotted keys with no headers, so both spellings read the same.
    let mut section = "";
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = header.trim();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let path = if section.is_empty() {
            Cow::Borrowed(key)
        } else {
            Cow::Owned(format!("{section}.{key}"))
        };
        apply_setting(&mut cfg, path.as_ref(), value.trim());
    }
    cfg
}

/// Apply one setting to `cfg`: the one match the file reader and the config
/// screen share, so an edit made on the screen is parsed and clamped exactly
/// like the same line in the file. True when the key is known and its value
/// readable.
fn apply_setting(cfg: &mut OverlayConfig, path: &str, value: &str) -> bool {
    match canonical_key(path) {
        "light.saveLevel" => set_int(&mut cfg.save_level, value, SAVE_LEVEL_MIN, SAVE_LEVEL_MAX),
        "light.uprange" => set_int(&mut cfg.uprange, value, SCAN_RANGE_MIN, SCAN_RANGE_MAX),
        "light.downrange" => set_int(&mut cfg.downrange, value, SCAN_RANGE_MIN, SCAN_RANGE_MAX),
        "light.hrange" => set_int(&mut cfg.hrange, value, SCAN_RANGE_MIN, SCAN_RANGE_MAX),
        "light.ignoreLayer" => set_bool(&mut cfg.ignore_layer, value),
        "light.ignoreSpawnList" => set_bool(&mut cfg.ignore_spawn_list, value),
        "light.simpleCheck" => set_bool(&mut cfg.simple_check, value),
        "light.update_interval_frames" => set_int(
            &mut cfg.update_interval_frames,
            value,
            UPDATE_INTERVAL_MIN,
            UPDATE_INTERVAL_MAX,
        ),
        "rendersettings.spawn_numbers" => set_bool(&mut cfg.spawn_numbers, value),
        "rendersettings.spawn_line_width" => set_float(
            &mut cfg.spawn_line_width,
            value,
            LINE_WIDTH_MIN,
            LINE_WIDTH_MAX,
        ),
        "rendersettings.spawn_number_scale" => set_float(
            &mut cfg.spawn_number_scale,
            value,
            NUMBER_SCALE_MIN,
            NUMBER_SCALE_MAX,
        ),
        "render_spawnAlwaysColor" => set_color(&mut cfg.spawn_always_color, value),
        "render_spawnNightColor" => set_color(&mut cfg.spawn_night_color, value),
        "render_spawnSafeColor" => set_color(&mut cfg.spawn_safe_color, value),
        "rendersettings.chunk_line_thick" => set_bool(&mut cfg.chunk_line_thick, value),
        "render_chunkEdgeColor" => set_color(&mut cfg.chunk_edge_color, value),
        "render_chunkGridColor" => set_color(&mut cfg.chunk_grid_color, value),
        "render_chunkMiddleColor" => set_color(&mut cfg.chunk_middle_color, value),
        "chunkbounds.radius" => set_int(&mut cfg.edge_radius, value, RADIUS_MIN, RADIUS_MAX),
        "chunkbounds.middle" => set_bool(&mut cfg.show_middle, value),
        _ => false,
    }
}

/// Set `field` from a readable value, clamped to its declared range; false
/// keeps it when the text is unreadable.
fn set_int(field: &mut i32, value: &str, min: i32, max: i32) -> bool {
    match parse_int(value) {
        Some(v) => {
            *field = v.clamp(min, max);
            true
        }
        None => false,
    }
}

fn set_float(field: &mut f32, value: &str, min: f32, max: f32) -> bool {
    match parse_float(value) {
        Some(v) => {
            // Clamp in the jar's own f64 space, then narrow: the jar's
            // `f64::MAX` ceiling saturates at `f32::MAX` instead of being
            // rejected as non-finite by the f32 parse.
            *field = v.clamp(f64::from(min), f64::from(max)) as f32;
            true
        }
        None => false,
    }
}

fn set_bool(field: &mut bool, value: &str) -> bool {
    match parse_bool(value) {
        Some(v) => {
            *field = v;
            true
        }
        None => false,
    }
}

fn set_color(field: &mut u32, value: &str) -> bool {
    match parse_color(value) {
        Some(v) => {
            *field = v;
            true
        }
        None => false,
    }
}

/// A signed integer, with any trailing whitespace/comment dropped.
fn parse_int(s: &str) -> Option<i32> {
    s.split_whitespace().next()?.parse().ok()
}

/// A finite decimal number (`2`, `2.0`, `0.07`), with any trailing
/// whitespace/comment dropped. The jar declares both render settings as
/// `DoubleValue`s, so this reads the jar's own f64 (its `spawn_line_width`
/// ceiling is `f64::MAX`); [`set_float`] narrows after clamping.
fn parse_float(s: &str) -> Option<f64> {
    s.split_whitespace()
        .next()?
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
}

/// The jar's boolean spellings, case-insensitively.
fn parse_bool(s: &str) -> Option<bool> {
    match s.split_whitespace().next()?.to_ascii_lowercase().as_str() {
        "true" | "yes" | "1" | "on" => Some(true),
        "false" | "no" | "0" | "off" => Some(false),
        _ => None,
    }
}

/// A jar RGB colour: `0xRRGGBB`, `#RRGGBB` or decimal, at most 24 bits.
fn parse_color(s: &str) -> Option<u32> {
    let token = s.split_whitespace().next()?;
    let (digits, radix) = if let Some(rest) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        (rest, 16)
    } else if let Some(rest) = token.strip_prefix('#') {
        (rest, 16)
    } else {
        (token, 10)
    };
    u32::from_str_radix(digits, radix)
        .ok()
        .filter(|v| *v <= 0x00FF_FFFF)
}

/// Packed `0xAARRGGBB` spawn colours from `Config.class` (all fully opaque).
pub const SPAWN_ALWAYS_COLOR: u32 = 0xFFFF_0000; // render_spawnAColor = 16711680
pub const SPAWN_NIGHT_COLOR: u32 = 0xFFFF_FF00; // render_spawnNColor  = 16776960
pub const SPAWN_SAFE_COLOR: u32 = 0xFF00_FF00; // render_spawnSafeColor = 65280

/// Jar-side RGB values as `Config.class` holds them (no alpha byte). The glue
/// adds the opaque alpha once, at the point a value becomes a `WorldLine` colour.
pub const SPAWN_ALWAYS_RGB: u32 = 0x00FF0000;
pub const SPAWN_NIGHT_RGB: u32 = 0x00FFFF00;
pub const SPAWN_SAFE_RGB: u32 = 0x0000FF00;
pub const EDGE_RGB: u32 = 0x00FF0000;
pub const GRID_RGB: u32 = 0x0000FF00;
pub const MIDDLE_RGB: u32 = 0x00FFFF00;

/// Add the renderer's opaque alpha to a jar-side RGB colour.
pub const fn opaque(rgb: u32) -> u32 {
    0xFF00_0000 | (rgb & 0x00FF_FFFF)
}

/// The mode `getSpawnModeAt` decides from the block light alone, before its
/// below-block tests, `checkCollision` and the placement gate: `Some(Safe)`
/// at or above `saveLevel`, `None` when those vetoes still run. The sky layer
/// is read only after them, so an early Safe cell never needs it.
pub fn early_mode(block_light: i32, save_level: i32) -> Option<SpawnMode> {
    (block_light >= save_level).then_some(SpawnMode::Safe)
}

/// The jar's `getSpawnModeAt` light comparison, with the spawn-list/collision
/// checks already satisfied by the caller. Both light layers are stored values
/// read from the client's copy of the level.
pub fn spawn_mode(block_light: i32, sky_light: i32, save_level: i32) -> SpawnMode {
    if block_light >= save_level {
        SpawnMode::Safe
    } else if sky_light >= save_level {
        SpawnMode::Night
    } else {
        SpawnMode::Always
    }
}

/// The spawn colour for one mode, from the jar's `spawn_*_color` defaults.
pub fn mode_color(mode: SpawnMode) -> u32 {
    mode_color_in(mode, &LightConfig::default())
}

/// The spawn colour for one mode, using the colours in a parsed [`LightConfig`].
pub fn mode_color_in(mode: SpawnMode, cfg: &LightConfig) -> u32 {
    match mode {
        SpawnMode::Safe => cfg.safe_color,
        SpawnMode::Night => cfg.night_color,
        SpawnMode::Always => cfg.always_color,
    }
}

/// Which of a seven-segment digit's bars are lit: bit 0 = top `a`, then
/// `b`, `c`, `d`, `e`, `f`, bit 6 = middle `g` (clockwise from the top right).
fn digit_segments(digit: u8) -> u8 {
    match digit {
        0 => 0b011_1111,
        1 => 0b000_0110,
        2 => 0b101_1011,
        3 => 0b100_1111,
        4 => 0b110_0110,
        5 => 0b110_1101,
        6 => 0b111_1101,
        7 => 0b000_0111,
        8 => 0b111_1111,
        9 => 0b110_1111,
        _ => 0,
    }
}

/// The jar's font line height in pixels: `NumberOverlayRenderer` centers the
/// light-level string on `9 / 2` and scales the whole pose by
/// `spawn_number_scale`, so one digit is a nine-pixel line times the setting.
pub const NUMBER_FONT_LINE_HEIGHT: f32 = 9.0;

/// The world height of one number digit for a configured
/// `rendersettings.spawn_number_scale`, clamped to the jar's declared range.
/// A non-finite value falls back to the default rather than poisoning the
/// geometry (the draw context refuses a non-finite line).
pub fn number_glyph_scale(number_scale: f32) -> f32 {
    let scale = if number_scale.is_finite() {
        number_scale
    } else {
        NUMBER_SCALE_DEFAULT
    };
    NUMBER_FONT_LINE_HEIGHT * scale.clamp(NUMBER_SCALE_MIN, NUMBER_SCALE_MAX)
}

/// The fixed stroke width of a number glyph, in screen pixels. The jar's
/// `NumberOverlayRenderer` draws the block-light string with the game's `Font`
/// and never reads `render_spawnLineWidth` (0 references in its bytecode), so
/// the width setting must not resize a digit. 2 px is the jar's default line
/// width and keeps the glyph's shipped appearance.
pub const NUMBER_STROKE_WIDTH: f32 = 2.0;

/// A line width the draw context accepts: finite and positive, at most the
/// measured draw bound. The jar declares `spawn_line_width` from 0.0, where it
/// still draws its thin 1 px line, but the SDK refuses a non-positive width, so
/// anything below [`LINE_WIDTH_RENDER_FLOOR`] draws at that floor; a non-finite
/// value falls back to the default.
fn renderable_width(width: f32) -> f32 {
    if width.is_finite() {
        width.clamp(LINE_WIDTH_RENDER_FLOOR, MAX_DRAW_WIDTH)
    } else {
        LINE_WIDTH_DEFAULT
    }
}

/// Where and how a seven-segment digit is drawn, grouped so the helper takes
/// few arguments.
struct DigitDraw {
    ox: f64,
    y: f64,
    oz: f64,
    scale: f64,
    color: u32,
    width: f32,
}

/// Append one seven-segment digit as horizontal/vertical world lines in the
/// horizontal plane at `y`. The jar renders the light level as text; a compact
/// seven-segment glyph is the world-line equivalent that needs no font texture.
fn push_digit(out: &mut Vec<Line>, digit: u8, d: DigitDraw) {
    let seg = digit_segments(digit);
    let w = 0.60 * d.scale;
    let h = 1.00 * d.scale;
    let bar = |out: &mut Vec<Line>, x0: f64, z0: f64, x1: f64, z1: f64| {
        out.push(Line {
            from: [d.ox + x0 * w, d.y, d.oz + z0 * h],
            to: [d.ox + x1 * w, d.y, d.oz + z1 * h],
            color: d.color,
            width: d.width,
        });
    };
    if seg & 1 != 0 {
        bar(out, 0.0, 0.0, 1.0, 0.0);
    }
    if seg & 0b010_0000 != 0 {
        bar(out, 0.0, 0.0, 0.0, 0.5);
    }
    if seg & 0b000_0010 != 0 {
        bar(out, 1.0, 0.0, 1.0, 0.5);
    }
    if seg & 0b100_0000 != 0 {
        bar(out, 0.0, 0.5, 1.0, 0.5);
    }
    if seg & 0b001_0000 != 0 {
        bar(out, 0.0, 0.5, 0.0, 1.0);
    }
    if seg & 0b000_0100 != 0 {
        bar(out, 1.0, 0.5, 1.0, 1.0);
    }
    if seg & 0b000_1000 != 0 {
        bar(out, 0.0, 1.0, 1.0, 1.0);
    }
}

/// Plan the cross renderer's geometry for the scanned cells. A diagonal cross
/// is drawn per spawnable cell (mode 0 is deliberately skipped, as the jar's
/// `LightScannerBase` does); the number renderer is [`plan_numbers`].
pub fn plan_light(samples: &[LightSample], cfg: LightConfig) -> Vec<Line> {
    let mut out = Vec::new();
    let width = renderable_width(cfg.line_width);
    for s in samples {
        // The view's line capacity is a runtime value; stop before the batch
        // could outgrow it. Samples arrive nearest-first, so the closest cells
        // are the ones kept.
        if out.len() >= MAX_LIGHT_LINES {
            break;
        }
        let mode = spawn_mode(s.block, s.sky, cfg.save_level);
        if mode == SpawnMode::Safe {
            continue;
        }
        let color = mode_color_in(mode, &cfg);
        let cx = s.x as f64 + 0.5;
        let cz = s.z as f64 + 0.5;
        let cy = s.y as f64 + 0.06;
        let r = 0.35;
        out.push(Line {
            from: [cx - r, cy, cz - r],
            to: [cx + r, cy, cz + r],
            color,
            width,
        });
        out.push(Line {
            from: [cx - r, cy, cz + r],
            to: [cx + r, cy, cz - r],
            color,
            width,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Slice 4: the config writer and the live reload.
//
// The jar writes its own defaults when the file is missing and polls the file
// for external edits (`Config` reload). Both are pure decisions here: the glue
// in `support.rs` does the I/O and hands the runtime a stamp. Nothing below
// names a `mod_api` type.

/// What the filesystem says about a file, reduced to the two facts a change
/// check needs. `modified_millis` is 0 on a filesystem that does not report it,
/// which is why a length change is also a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    /// Bytes in the file.
    pub len: u64,
    /// Milliseconds since the Unix epoch, or 0 when unavailable.
    pub modified_millis: u64,
}

/// What the reload poll should do with the file's current state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reload {
    /// Nothing changed (or the file is gone): keep the running values.
    Keep,
    /// The file appeared or changed: re-read and adopt it.
    Read,
}

/// Decide whether one poll tick re-reads the config file.
///
/// A same-length rewrite is the case that matters: the e2e swaps
/// `render_spawnSafeColor=0x00FF00` for `…=0x0000FF`, which does not change the
/// length, so a length-only comparison would miss it and the reload would be
/// unobservable. A deleted file keeps the last good values rather than
/// resetting mid-game, which is what the jar's reload does too.
pub fn reload_decision(previous: Option<FileStamp>, current: Option<FileStamp>) -> Reload {
    match (previous, current) {
        // No file either way: nothing to read.
        (_, None) => Reload::Keep,
        // First sighting, or a file that appeared after the first poll.
        (None, Some(_)) => Reload::Read,
        (Some(a), Some(b)) => {
            if a.len != b.len || a.modified_millis != b.modified_millis {
                Reload::Read
            } else {
                Reload::Keep
            }
        }
    }
}

/// Whether the poll runs on this client tick. The jar paces its reload on
/// `light.update_interval_frames` (default 10); statting every tick would touch
/// the filesystem 20 times a second for a setting nobody edits that often.
/// A tick counter and an interval of 0 or less are both treated as "poll now".
///
/// A tick is in range only once a whole interval has elapsed, so the first poll
/// happens on tick `interval` rather than on tick 0: the initial read is the
/// loader's own, and statting again on the very first tick would be a second
/// filesystem hit for the value just read.
pub fn should_stat(tick: u64, interval: i32) -> bool {
    if interval <= 0 {
        return true;
    }
    let interval = interval as u64;
    tick >= interval && tick.is_multiple_of(interval)
}

/// The jar's yaw update threshold: `Math.abs(yaw - lastYaw) > 15.0f` in
/// `LightOverlayHandler.onClientTick`.
pub const YAW_UPDATE_DEGREES: f32 = 15.0;

/// Whether the yaw moved far enough to force a scan update. The jar's
/// `lastPlayerYaw` starts as `NaN` and `Float.isNaN` forces an update; a NaN
/// here means "no last yaw yet" and does the same.
pub fn yaw_turned(last: f32, current: f32) -> bool {
    last.is_nan() || (current - last).abs() > YAW_UPDATE_DEGREES
}

/// Whether this client tick runs a scan update, the jar's `onClientTick`
/// rule: the player moved to a new block position, turned more than 15
/// degrees, or `max(1, light.update_interval_frames)` ticks elapsed since the
/// last multiple. `counter` is the tick number since the overlay was enabled
/// (the first tick is 1; 0 means no tick has run and is never due).
pub fn scan_due(counter: u64, interval: i32, moved: bool, yaw_changed: bool) -> bool {
    if moved || yaw_changed {
        return true;
    }
    if counter == 0 {
        return false;
    }
    counter.is_multiple_of(interval.max(1) as u64)
}

/// The screen ids whose 26.3 `Screen.isPauseScreen` override is false; every
/// other id inherits the true default. From the pin's own table
/// (`horizon-client/src/game/interface/screens.rs`): the container screens
/// (creative and inventory), chat, death, the game-mode switcher, social
/// interactions and the win screen (`!poem`, handled by the game), plus
/// Horizon's own over-the-world screens.
const NON_PAUSING_SCREENS: [&str; 11] = [
    "creative",
    "inventory",
    "chat",
    "dead",
    "game_mode_switcher",
    "social",
    "playing",
    "emote_wheel",
    "mod",
    "studio",
    "win",
];

/// Whether the topmost screen is a pause screen, the jar's
/// `LightOverlayHandler.onClientTick` test `screen == null || !screen.isPauseScreen()`
/// (`true` here means the scan is skipped). `screen` is the stable id of the
/// screen the client reports, `None` when none is open. An id this table has
/// never seen takes the jar's default of pausing.
pub fn is_pause_screen(screen: Option<&str>) -> bool {
    match screen {
        None => false,
        Some(id) => !NON_PAUSING_SCREENS.contains(&id),
    }
}

/// Whether the jar's `clientTickCounter` advances this client tick:
/// `LightOverlayHandler.onClientTick` increments it only after the `enabled`
/// check and the `screen == null || !screen.isPauseScreen()` return, so an open
/// pause screen freezes the counter while the creative inventory does not.
pub fn tick_counter_advances(enabled: bool, screen: Option<&str>) -> bool {
    enabled && !is_pause_screen(screen)
}

/// The parsed pause-gate readback: the topmost screen id, whether it pauses the
/// scan, and the jar's tick counter at that moment. Printed once per screen
/// change, so a paused entry/exit pair carries one value and an inventory pair
/// (the counter running between them) rises.
pub fn pause_readback(screen: Option<&str>, pauses: bool, ticks: u64) -> String {
    format!(
        "moreoverlays: light pause screen={} paused={pauses} ticks={ticks}",
        screen.unwrap_or("none")
    )
}

/// Render an [`OverlayConfig`] as the `key=value` stream [`parse_config`] reads.
///
/// The writer and the reader must agree on every key, or one save would drop a
/// setting the file used to carry: the unit test `written_config_lists_every_read_key`
/// is what keeps them in step. Colours are written as `0xRRGGBB`, the spelling
/// the jar's own defaults use.
pub fn config_text(cfg: &OverlayConfig) -> String {
    let mut out = String::new();
    out.push_str("# More Overlays Updated — written by the mod from the jar's defaults.\n");
    out.push_str("# Edit and save while the game runs: the file is re-read live.\n");
    out.push_str(&format!("light.saveLevel={}\n", cfg.save_level));
    out.push_str(&format!("light.uprange={}\n", cfg.uprange));
    out.push_str(&format!("light.downrange={}\n", cfg.downrange));
    out.push_str(&format!("light.hrange={}\n", cfg.hrange));
    out.push_str(&format!("light.ignoreLayer={}\n", cfg.ignore_layer));
    out.push_str(&format!(
        "light.ignoreSpawnList={}\n",
        cfg.ignore_spawn_list
    ));
    out.push_str(&format!("light.simpleCheck={}\n", cfg.simple_check));
    out.push_str(&format!(
        "light.update_interval_frames={}\n",
        cfg.update_interval_frames
    ));
    out.push_str(&format!(
        "rendersettings.spawn_numbers={}\n",
        cfg.spawn_numbers
    ));
    out.push_str(&format!(
        "rendersettings.spawn_line_width={}\n",
        cfg.spawn_line_width
    ));
    out.push_str(&format!(
        "rendersettings.spawn_number_scale={}\n",
        cfg.spawn_number_scale
    ));
    out.push_str(&format!(
        "render_spawnAlwaysColor=0x{:06X}\n",
        cfg.spawn_always_color
    ));
    out.push_str(&format!(
        "render_spawnNightColor=0x{:06X}\n",
        cfg.spawn_night_color
    ));
    out.push_str(&format!(
        "render_spawnSafeColor=0x{:06X}\n",
        cfg.spawn_safe_color
    ));
    out.push_str(&format!(
        "rendersettings.chunk_line_thick={}\n",
        cfg.chunk_line_thick
    ));
    out.push_str(&format!(
        "render_chunkEdgeColor=0x{:06X}\n",
        cfg.chunk_edge_color
    ));
    out.push_str(&format!(
        "render_chunkGridColor=0x{:06X}\n",
        cfg.chunk_grid_color
    ));
    out.push_str(&format!(
        "render_chunkMiddleColor=0x{:06X}\n",
        cfg.chunk_middle_color
    ));
    out.push_str(&format!("chunkbounds.radius={}\n", cfg.edge_radius));
    out.push_str(&format!("chunkbounds.middle={}\n", cfg.show_middle));
    out
}

// ---------------------------------------------------------------------------
// Slice 5: the scan volume.
//
// The jar's `LightScannerBase.update(player)` scans a box around the player:
//   y from py - downrange to py + uprange, and every horizontal direction
//   hrange blocks, except that when hrange > 5 and the view is roughly
//   horizontal (`getRotationVector().y` in (-0.5, 0.5)) the range BEHIND the
//   player's facing is clamped to 5 ("Show fewer light overlays behind
//   player"). `getSpawnModeAt` additionally rejects a cell whose block below
//   is empty. The port already reads the three settings from the config file;
//   this slice spends them, spreads the reads over frames, and caps the lines.

/// Which way the player faces horizontally, as Minecraft's `Direction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

/// The horizontal facing for a yaw in degrees. Minecraft's yaw is 0 facing
/// south (+Z), 90 west (-X), 180 north (-Z), 270 east (+X), in 90-degree
/// quadrants centred on those values (`Direction.fromYRot`).
pub fn facing_from_yaw(yaw: f32) -> Facing {
    let yaw = yaw.rem_euclid(360.0);
    match yaw {
        y if y < 45.0 => Facing::South,
        y if y < 135.0 => Facing::West,
        y if y < 225.0 => Facing::North,
        y if y < 315.0 => Facing::East,
        _ => Facing::South,
    }
}

/// The half-extents the jar scans around the player's feet cell, one field per
/// direction, in blocks. `down`/`up` are relative to the feet cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanVolume {
    pub west: i32,
    pub east: i32,
    pub north: i32,
    pub south: i32,
    pub down: i32,
    pub up: i32,
}

impl ScanVolume {
    /// Every position in the box.
    pub fn cells(&self) -> u64 {
        let x = (self.west.max(0) + self.east.max(0) + 1) as u64;
        let z = (self.north.max(0) + self.south.max(0) + 1) as u64;
        let y = (self.down.max(0) + self.up.max(0) + 1) as u64;
        x * z * y
    }

    /// Every offset in the box, nearest to the origin first. The order is
    /// what makes a budgeted pass useful: the cells closest to the player are
    /// drawn first, and the tie-break is total so two runs agree.
    pub fn offsets(&self) -> Vec<[i32; 3]> {
        let (w, e) = (self.west.max(0), self.east.max(0));
        let (n, s) = (self.north.max(0), self.south.max(0));
        let (d, u) = (self.down.max(0), self.up.max(0));
        let mut out = Vec::with_capacity(self.cells() as usize);
        for dx in -w..=e {
            for dy in -d..=u {
                for dz in -n..=s {
                    out.push([dx, dy, dz]);
                }
            }
        }
        let dist = |o: &[i32; 3]| (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]) as i64;
        out.sort_by_key(|o| (dist(o), o[1], o[2], o[0]));
        out
    }
}

/// The volume one scan pass covers, from the config's three ranges and the
/// player's view (the jar's `update`).
pub fn scan_volume(cfg: &OverlayConfig, facing: Facing, pitch: f32) -> ScanVolume {
    let h = cfg.hrange.max(0);
    let mut v = ScanVolume {
        west: h,
        east: h,
        north: h,
        south: h,
        down: cfg.downrange.max(0),
        up: cfg.uprange.max(0),
    };
    // "Show fewer light overlays behind player": only a wide scan of a roughly
    // horizontal view (rotationVector.y = -sin(pitch) in (-0.5, 0.5), i.e.
    // |pitch| < 30 degrees) clamps the side behind the facing to 5.
    if cfg.hrange > 5 && pitch.to_radians().sin().abs() < 0.5 {
        match facing {
            Facing::North => v.south = v.south.min(5),
            Facing::East => v.west = v.west.min(5),
            Facing::South => v.north = v.north.min(5),
            Facing::West => v.east = v.east.min(5),
        }
    }
    v
}

/// The most cells one frame scans. The jar's default volume is
/// `33 x 21 x 33 = 22,869` cells, so one frame never reads them all: a pass
/// is spread over frames and the overlay fills in nearest-first.
pub const SCAN_CELLS_PER_FRAME: usize = 512;

/// One frame's share of a scan pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Batch {
    /// First offset index of this frame.
    pub start: usize,
    /// One past the last offset index of this frame.
    pub end: usize,
    /// Where the next frame starts (0 once a pass completes).
    pub next: usize,
    /// Whether this frame finished a whole pass, so its buffer is complete.
    pub completes_pass: bool,
}

/// Take one budgeted batch from a pass of `total` offsets at `cursor`.
pub fn next_batch(cursor: usize, total: usize, budget: usize) -> Batch {
    if total == 0 {
        return Batch {
            start: 0,
            end: 0,
            next: 0,
            completes_pass: true,
        };
    }
    // A budget of 0 still advances one cell: a scan that never moves would
    // re-read the same cells forever and never complete a pass.
    let cursor = cursor.min(total);
    let end = cursor.saturating_add(budget.max(1)).min(total);
    let completes_pass = end == total;
    Batch {
        start: cursor,
        end,
        next: if completes_pass { 0 } else { end },
        completes_pass,
    }
}

/// How many frames one whole pass of `total` offsets takes at `budget` cells
/// per frame.
pub fn pass_frames(total: usize, budget: usize) -> usize {
    if total == 0 {
        return 1;
    }
    total.div_ceil(budget.max(1))
}

/// Whether a scanned cell can hold a spawn: the cell itself is a valid empty
/// spawn block and the block below passes the jar's two `getSpawnModeAt` tests.
///
/// The jar rejects the cell when `Level.isEmptyBlock(pos.below())` is true and
/// again when `containsAnyLiquid(new AABB(pos.below()))` is true;
/// `below_empty` and `below_liquid` are those two facts, supplied by the glue
/// from the pin's block-state text and fluid reads (the liquid over
/// [`below_box_cells`]). The cell's own half is [`empty_spawn`] (the readable
/// part of the jar's `NaturalSpawner.isValidEmptySpawnBlock`); the collision
/// and headroom halves of the check are [`check_collision`]'s.
pub fn spawn_candidate(cell_empty_spawn: bool, below_empty: bool, below_liquid: bool) -> bool {
    cell_empty_spawn && !below_empty && !below_liquid
}

/// The readable halves of `NaturalSpawner.isValidEmptySpawnBlock`: the state is
/// not a full cube and holds no fluid.
///
/// The pin's rule (`horizon-client/src/mobs/spawn_rules.rs`,
/// `is_valid_empty_spawn_state`) is `!full_collision && signal_source == 0 &&
/// fluid == None && !prevent_mob_spawning_inside && !dangerous`. At `c666da0` a
/// mod can read the collision shape (`Host::block_collision`) and the fluid
/// (`LevelRef::fluid_shape`); the signal-source flag, the prevent tag and the
/// burning-block immunity have no host read (recorded approximation).
pub fn empty_spawn(full_collision: bool, liquid: bool) -> bool {
    !full_collision && !liquid
}

/// `SpawnPlacements.isSpawnPositionOk` for an `ON_GROUND` type: a valid spawn
/// surface below, and an empty-spawn block at the feet cell and in the headroom.
pub fn on_ground(below_valid: bool, cell_empty: bool, above_empty: bool) -> bool {
    below_valid && cell_empty && above_empty
}

/// The most world lines one frame's light overlay plans. The draw context's
/// line capacity is a runtime value, so this conservative cap keeps a
/// whole-volume overlay from planning a batch the view cannot take; the
/// samples arrive nearest-first, so the cap keeps the closest cells.
pub const MAX_LIGHT_LINES: usize = 4096;

// ---------------------------------------------------------------------------
// Slice 6: the remaining light-overlay vetoes.
//
// The jar consults three settings this port already parses and writes:
//   light.ignoreLayer     `LightScannerVanilla.checkCollision` skips the head
//                         room half of its box test ("Ignore if there in no 2
//                         Block space to spawn. (Less lag if true)");
//   light.ignoreSpawnList `LightScannerBase.shouldCheck` skips the biome spawn
//                         list, but a client short-circuits to true first;
//   light.simpleCheck     the placement gate tries the zombie alone instead of
//                         every monster entity type.
// The rules below are the pure decisions; the glue supplies the level facts.

/// Whether a spawn cell has the two-block space the jar requires.
///
/// The feet cell's own collision is checked by [`spawn_candidate`]; this is the
/// head room above it. `light.ignoreLayer` skips that half of the jar's
/// `checkCollision`, so a solid ceiling no longer vetoes the cell.
pub fn headroom_ok(above_replaceable: bool, ignore_layer: bool) -> bool {
    ignore_layer || above_replaceable
}

/// The jar's `LightScannerBase.shouldCheck`: whether a column is worth scanning.
///
/// A client always answers true: the jar returns on `Level.isClientSide`
/// before it reads the setting. `ignore_spawn_list` therefore only decides a
/// server-side scan, where `biome_has_monsters` stands for
/// `creatureProbability > 0 && !getMobs(MONSTER).isEmpty()`.
pub fn should_check(ignore_spawn_list: bool, on_client: bool, biome_has_monsters: bool) -> bool {
    on_client || ignore_spawn_list || biome_has_monsters
}

/// The jar's placement gate in `LightScannerVanilla.getSpawnModeAt`.
///
/// With `light.simpleCheck` only the zombie's `ON_GROUND` rule is tried;
/// otherwise every monster entity type's rule must be tried until one passes.
pub fn placement_ok(simple_check: bool, zombie_ok: bool, any_monster_ok: bool) -> bool {
    if simple_check {
        zombie_ok
    } else {
        any_monster_ok
    }
}

// ---------------------------------------------------------------------------
// Slice 22: the spawn-list gate and the monster type list.
//
// `LightScannerBase.shouldCheck` (javap of the cached jar): a client answers
// true before reading anything; else `light.ignoreSpawnList`; else the biome's
// `MobSpawnSettings`, `getCreatureProbability() > 0 && !getMobs(MONSTER)
// .isEmpty()`. `LightScannerVanilla` builds `typesToCheck` from every
// summonable MONSTER entity type and `light.simpleCheck` chooses between that
// list and the zombie alone for the `ON_GROUND` placement test.

/// The number of entries in a biome's `monster` spawn category, from each
/// category's entry count as `level_biome_spawners` reports it.
pub fn monster_entries(categories: &[(&str, usize)]) -> usize {
    categories
        .iter()
        .filter(|(category, _)| *category == "monster")
        .map(|(_, entries)| *entries)
        .sum()
}

/// Whether a biome's monster spawn list is non-empty: the jar's
/// `getMobs(MONSTER).isEmpty()` half of `shouldCheck`.
pub fn biome_has_monsters(categories: &[(&str, usize)]) -> bool {
    monster_entries(categories) > 0
}

/// The parsed readback of one spawn-list gate evaluation: the biome the
/// client's level reports at the scan origin, its monster entry count and the
/// jar's answer. The two settings already ride the `light scan` line.
pub fn spawn_list_readback(biome: &str, monsters: usize, should: bool) -> String {
    format!("biome={biome} monsters={monsters} shouldCheck={should}")
}

// ---------------------------------------------------------------------------
// Slice 7: the exact collision and liquid test of `LightScannerVanilla.checkCollision`.
//
// The jar's rule, read from its bytecode (javap -p -c of the cached jar):
//   state(pos).isCollisionShapeFullBlock                        -> false
//   !ignoreLayer && state(above).isCollisionShapeFullBlock     -> false
//   isEmptyBlock(pos) && (ignoreLayer || isEmptyBlock(above))  -> true
//   box = TEST_BB.move(pos)                       // AABB(0.3, 0, 0.3, 0.7, 1, 0.7)
//   getBlockCollisions(null, box) non-empty || containsAnyLiquid(box) -> false
//   ignoreLayer                                          -> true
//   getBlockCollisions(null, box.above()) non-empty
//       || containsAnyLiquid(box.above())                 -> false, else true
// The port used to approximate this with `replaceable` at three positions;
// these rules take the jar's branches and the glue supplies each fact from
// the pin's collision and fluid reads.

/// The jar's `TEST_BB` horizontal inset: the tested column is 0.3 ..= 0.7.
pub const TEST_BOX_MIN_XZ: f64 = 0.3;
/// The jar's `TEST_BB` upper horizontal bound.
pub const TEST_BOX_MAX_XZ: f64 = 0.7;

/// The jar's `TEST_BB` moved to `pos`: a 0.4 x 1.0 x 0.4 column in the cell's middle.
pub fn test_box(pos: [i32; 3]) -> [f64; 6] {
    let [x, y, z] = [pos[0] as f64, pos[1] as f64, pos[2] as f64];
    [
        x + TEST_BOX_MIN_XZ,
        y,
        z + TEST_BOX_MIN_XZ,
        x + TEST_BOX_MAX_XZ,
        y + 1.0,
        z + TEST_BOX_MAX_XZ,
    ]
}

/// The one-block-up copy `checkCollision` tests when `light.ignoreLayer` is off.
pub fn headroom_box(pos: [i32; 3]) -> [f64; 6] {
    let [x0, y0, z0, x1, y1, z1] = test_box(pos);
    [x0, y0 + 1.0, z0, x1, y1 + 1.0, z1]
}

/// `Block.isShapeFullBlock`: the union of the collision boxes is the whole cube.
pub fn is_full_block(boxes: &[[f64; 6]]) -> bool {
    let Some(first) = boxes.first() else {
        return false;
    };
    let mut lo = [first[0], first[1], first[2]];
    let mut hi = [first[3], first[4], first[5]];
    for b in boxes {
        lo[0] = lo[0].min(b[0]);
        lo[1] = lo[1].min(b[1]);
        lo[2] = lo[2].min(b[2]);
        hi[0] = hi[0].max(b[3]);
        hi[1] = hi[1].max(b[4]);
        hi[2] = hi[2].max(b[5]);
    }
    lo == [0.0; 3] && hi == [1.0; 3]
}

/// `Level.isEmptyBlock`: the jar's own air test (`BlockState.isAir`), from the
/// canonical state text (`minecraft:air`, `minecraft:cave_air`, `minecraft:void_air`).
pub fn is_air_name(text: &str) -> bool {
    let name = text.split(['[', '{']).next().unwrap_or(text);
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

/// `LevelReader.containsAnyLiquid` over a box exactly one block tall: vanilla
/// floors both endpoints inclusively, so a box `y .. y+1` reads the cell at `y`
/// AND the cell at `y+1`.
pub fn liquid_in_box(min_cell_liquid: bool, max_cell_liquid: bool) -> bool {
    min_cell_liquid || max_cell_liquid
}

/// The cells `LevelReader.containsAnyLiquid` reads for the unit box of the
/// block below `pos` (the jar's `new AABB(pos.below())`).
///
/// Both floored endpoints are inclusive, so `[x, y-1, z] .. [x+1, y, z+1]`
/// covers `x..=x+1`, `y-1..=y`, `z..=z+1`: the below layer and the cell's own
/// layer, 2x2 each. The pin's own `horizon-world/src/fluid_occupancy.rs`
/// documents the same inclusive floors for `LevelReader.findBlocksIn`.
pub fn below_box_cells(pos: [i32; 3]) -> [[i32; 3]; 8] {
    let [x, y, z] = pos;
    let mut cells = [[0; 3]; 8];
    let mut i = 0;
    for dy in -1..=0 {
        for dx in 0..=1 {
            for dz in 0..=1 {
                cells[i] = [x + dx, y + dy, z + dz];
                i += 1;
            }
        }
    }
    cells
}

/// The facts the jar's `checkCollision` reads for one cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CollisionFacts {
    /// The cell's own collision shape is a full cube.
    pub cell_full: bool,
    /// The cell above is a full cube.
    pub above_full: bool,
    /// `Level.isEmptyBlock(cell)`.
    pub cell_empty: bool,
    /// `Level.isEmptyBlock(above)`.
    pub above_empty: bool,
    /// `getBlockCollisions(null, TEST_BB)` found a shape.
    pub box_collides: bool,
    /// `containsAnyLiquid(TEST_BB)`.
    pub box_liquid: bool,
    /// `getBlockCollisions(null, TEST_BB.above())` found a shape.
    pub headroom_collides: bool,
    /// `containsAnyLiquid(TEST_BB.above())`.
    pub headroom_liquid: bool,
}

/// Why `checkCollision` refused a cell, or that it accepted it. The glue counts
/// the two veto reasons so the parsed readback says which half decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionVerdict {
    Pass,
    VetoCollision,
    VetoLiquid,
}

impl CollisionVerdict {
    /// Whether the jar accepts the cell.
    pub fn passed(self) -> bool {
        self == Self::Pass
    }
}

/// The jar's `LightScannerVanilla.checkCollision`, branch for branch.
pub fn check_collision(facts: CollisionFacts, ignore_layer: bool) -> CollisionVerdict {
    use CollisionVerdict::{Pass, VetoCollision, VetoLiquid};
    if facts.cell_full || (!ignore_layer && facts.above_full) {
        return VetoCollision;
    }
    if facts.cell_empty && (ignore_layer || facts.above_empty) {
        return Pass;
    }
    if facts.box_collides {
        return VetoCollision;
    }
    if facts.box_liquid {
        return VetoLiquid;
    }
    if ignore_layer {
        return Pass;
    }
    if facts.headroom_collides {
        return VetoCollision;
    }
    if facts.headroom_liquid {
        return VetoLiquid;
    }
    Pass
}

// ---------------------------------------------------------------------------
// Slice 16: the config screen.
//
// The jar's ConfigScreen (javap of the cached jar) is a list of categories
// over its ModConfigSpec: a boolean toggles in place, a number or a colour
// edits in a text field, and only Save writes the spec to disk
// (ConfigScreen.save -> ModConfigSpec.save; Undo and Reset act on the list).
// This port has no spec: the file is the state. The model below keeps a draft
// beside the file's baseline, so a toggle changes nothing on disk until Save,
// and Undo re-reads the baseline.

/// How one row of the screen edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// A button that flips a boolean.
    Bool,
    /// A text field for a whole number.
    Int,
    /// A text field for a decimal.
    Float,
    /// A text field for an RGB colour (`0xRRGGBB`, `#RRGGBB` or decimal).
    Color,
}

/// One setting on the screen: its config key (this file's spelling, the one
/// [`parse_config`] reads), the jar's English label (`config.moreoverlays.*` in
/// its `en_us.json`) and how it edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldRow {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: FieldKind,
}

/// One category page, named as the jar's `config.moreoverlays.category.*`.
#[derive(Debug, Clone, Copy)]
pub struct Category {
    pub id: &'static str,
    pub title: &'static str,
    pub rows: &'static [FieldRow],
}

/// The jar's screen title (`gui.config.moreoverlays.title` in its `en_us.json`).
pub const SCREEN_TITLE: &str = "More Overlays Updated Settings";

/// The rows drawn at once: a longer category pages through them with the
/// page buttons.
pub const PAGE_ROWS: usize = 6;

/// The ported categories, in the jar's declaration order. The jar's
/// `itemsearch` and `searchoverlay` categories are the JEI item-search family,
/// which Horizon has no JEI for: they are not listed (notes.md). A `static`,
/// not a `const`, so [`ConfigScreen::category`] can return a reference into it.
pub static CATEGORIES: [Category; 3] = [
    Category {
        id: "lightoverlay",
        title: "Light Overlay",
        rows: &[
            FieldRow {
                key: "light.saveLevel",
                label: "Safe Light Level",
                kind: FieldKind::Int,
            },
            FieldRow {
                key: "light.uprange",
                label: "Up Range",
                kind: FieldKind::Int,
            },
            FieldRow {
                key: "light.downrange",
                label: "Down Range",
                kind: FieldKind::Int,
            },
            FieldRow {
                key: "light.hrange",
                label: "Horizontal Range",
                kind: FieldKind::Int,
            },
            FieldRow {
                key: "light.ignoreLayer",
                label: "Ignore Layer",
                kind: FieldKind::Bool,
            },
            FieldRow {
                key: "light.ignoreSpawnList",
                label: "Ignore Spawnlist",
                kind: FieldKind::Bool,
            },
            FieldRow {
                key: "light.simpleCheck",
                label: "Simple Check",
                kind: FieldKind::Bool,
            },
            FieldRow {
                key: "light.update_interval_frames",
                label: "Update Interval (Frames)",
                kind: FieldKind::Int,
            },
            FieldRow {
                key: "rendersettings.spawn_numbers",
                label: "Use Number Overlay",
                kind: FieldKind::Bool,
            },
        ],
    },
    Category {
        id: "chunkbounds",
        title: "Chunk Boundaries",
        rows: &[
            FieldRow {
                key: "chunkbounds.radius",
                label: "Edge Radius",
                kind: FieldKind::Int,
            },
            FieldRow {
                key: "chunkbounds.middle",
                label: "Show Mid Point",
                kind: FieldKind::Bool,
            },
        ],
    },
    Category {
        id: "rendersettings",
        title: "Render Settings",
        rows: &[
            FieldRow {
                key: "render_spawnAlwaysColor",
                label: "Spawn: Color",
                kind: FieldKind::Color,
            },
            FieldRow {
                key: "render_spawnNightColor",
                label: "Spawn: Night Color",
                kind: FieldKind::Color,
            },
            FieldRow {
                key: "render_spawnSafeColor",
                label: "Spawn: Safe Color",
                kind: FieldKind::Color,
            },
            FieldRow {
                key: "rendersettings.spawn_line_width",
                label: "Spawn: Line Width",
                kind: FieldKind::Float,
            },
            FieldRow {
                key: "rendersettings.spawn_number_scale",
                label: "Spawn: Number Size",
                kind: FieldKind::Float,
            },
            FieldRow {
                key: "render_chunkEdgeColor",
                label: "Chunk: Edge Color",
                kind: FieldKind::Color,
            },
            FieldRow {
                key: "render_chunkGridColor",
                label: "Chunk: Grid Color",
                kind: FieldKind::Color,
            },
            FieldRow {
                key: "render_chunkMiddleColor",
                label: "Chunk: Middle Color",
                kind: FieldKind::Color,
            },
            FieldRow {
                key: "rendersettings.chunk_line_thick",
                label: "Chunk: Thick Lines",
                kind: FieldKind::Bool,
            },
        ],
    },
];

/// The screen's model: the draft being edited, the file's baseline and where
/// the list is.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigScreen {
    draft: OverlayConfig,
    baseline: OverlayConfig,
    category: usize,
    page: usize,
}

impl ConfigScreen {
    /// Opens the screen on the file's values: the draft starts equal to them.
    pub fn open(baseline: OverlayConfig) -> Self {
        Self {
            draft: baseline,
            baseline,
            category: 0,
            page: 0,
        }
    }

    /// The jar's screen title.
    pub fn title(&self) -> &'static str {
        SCREEN_TITLE
    }

    /// The category page shown.
    pub fn category(&self) -> &'static Category {
        &CATEGORIES[self.category]
    }

    /// Moves to the next category, wrapping, and to its first page.
    pub fn next_category(&mut self) {
        self.category = (self.category + 1) % CATEGORIES.len();
        self.page = 0;
    }

    /// Moves to the previous category, wrapping, and to its first page.
    pub fn prev_category(&mut self) {
        self.category = (self.category + CATEGORIES.len() - 1) % CATEGORIES.len();
        self.page = 0;
    }

    /// The page of the current category, from zero.
    pub fn page(&self) -> usize {
        self.page
    }

    /// How many pages the current category has (at least one).
    pub fn page_count(&self) -> usize {
        self.category().rows.len().div_ceil(PAGE_ROWS).max(1)
    }

    /// Moves to the next page when there is one.
    pub fn next_page(&mut self) {
        if self.page + 1 < self.page_count() {
            self.page += 1;
        }
    }

    /// Moves to the previous page when there is one.
    pub fn prev_page(&mut self) {
        self.page = self.page.saturating_sub(1);
    }

    /// The rows of the current page.
    pub fn visible(&self) -> &'static [FieldRow] {
        let rows = self.category().rows;
        let start = (self.page * PAGE_ROWS).min(rows.len());
        let end = (start + PAGE_ROWS).min(rows.len());
        &rows[start..end]
    }

    /// The draft's value of `key` as the screen shows it: the writer's
    /// spelling (`0xRRGGBB` for a colour), empty for a key it does not know.
    pub fn value_text(&self, key: &str) -> String {
        let cfg = &self.draft;
        match canonical_key(key) {
            "light.saveLevel" => cfg.save_level.to_string(),
            "light.uprange" => cfg.uprange.to_string(),
            "light.downrange" => cfg.downrange.to_string(),
            "light.hrange" => cfg.hrange.to_string(),
            "light.ignoreLayer" => cfg.ignore_layer.to_string(),
            "light.ignoreSpawnList" => cfg.ignore_spawn_list.to_string(),
            "light.simpleCheck" => cfg.simple_check.to_string(),
            "light.update_interval_frames" => cfg.update_interval_frames.to_string(),
            "rendersettings.spawn_numbers" => cfg.spawn_numbers.to_string(),
            "rendersettings.spawn_line_width" => cfg.spawn_line_width.to_string(),
            "rendersettings.spawn_number_scale" => cfg.spawn_number_scale.to_string(),
            "render_spawnAlwaysColor" => format!("0x{:06X}", cfg.spawn_always_color),
            "render_spawnNightColor" => format!("0x{:06X}", cfg.spawn_night_color),
            "render_spawnSafeColor" => format!("0x{:06X}", cfg.spawn_safe_color),
            "rendersettings.chunk_line_thick" => cfg.chunk_line_thick.to_string(),
            "render_chunkEdgeColor" => format!("0x{:06X}", cfg.chunk_edge_color),
            "render_chunkGridColor" => format!("0x{:06X}", cfg.chunk_grid_color),
            "render_chunkMiddleColor" => format!("0x{:06X}", cfg.chunk_middle_color),
            "chunkbounds.radius" => cfg.edge_radius.to_string(),
            "chunkbounds.middle" => cfg.show_middle.to_string(),
            _ => String::new(),
        }
    }

    /// Applies one edit from a text field: the value is parsed and clamped, a
    /// boolean takes its own spellings. False when the text was unreadable.
    pub fn set_text(&mut self, key: &str, text: &str) -> bool {
        apply_setting(&mut self.draft, key, text)
    }

    /// Flips a boolean row.
    pub fn toggle(&mut self, key: &str) -> bool {
        let on = self.value_text(key) == "true";
        self.set_text(key, if on { "false" } else { "true" })
    }

    /// The values the file held when the screen opened (or at the last Save).
    pub fn baseline(&self) -> &OverlayConfig {
        &self.baseline
    }

    /// The values being edited.
    pub fn draft(&self) -> &OverlayConfig {
        &self.draft
    }

    /// Whether the draft differs from the baseline: what Save would write.
    pub fn saveable(&self) -> bool {
        self.draft != self.baseline
    }

    /// Whether Undo has something to restore.
    pub fn undoable(&self) -> bool {
        self.saveable()
    }

    /// Whether Reset would change anything.
    pub fn resettable(&self) -> bool {
        self.draft != OverlayConfig::default()
    }

    /// The config file text of the draft, as Save writes it.
    pub fn save_text(&self) -> String {
        config_text(&self.draft)
    }

    /// Save succeeded: the draft is the new baseline (the jar's save() calls
    /// undo() at the end, so its Undo button goes inactive too).
    pub fn mark_saved(&mut self) {
        self.baseline = self.draft;
    }

    /// Discards the draft back to the baseline.
    pub fn undo(&mut self) {
        self.draft = self.baseline;
    }

    /// Loads the jar defaults into the draft.
    pub fn reset(&mut self) {
        self.draft = OverlayConfig::default();
    }
}

// ---------------------------------------------------------------------------
// Slice 19: the number renderer's own cell set.
//
// `NumberOverlayRenderer.renderOverlays` (javap of the cached jar) iterates its
// own box - hrange on every side, no behind-the-player clamp; downrange below
// the feet, uprange above - and for each cell:
//   below = pos.below(); if !below.isFaceSturdy(UP)              -> skip
//   if pos.isCollisionShapeFullBlock                             -> skip
//   block = getBrightness(BLOCK); sky = getBrightness(SKY)
//   if block == 0 && !scannerCache.contains(pos)                 -> skip
//   colour = 0xFF000000 | (block >= saveLevel ? safe
//                          : sky >= saveLevel ? night : always)
//   draw String.valueOf(block)
// It never runs `checkCollision`, the below-block tests or the placement gate:
// the scanner's cache only keeps a block-0 cell visible.

/// The number renderer's own box: the full `light.hrange` on every side (the
/// scanner clamps the side behind a flat view; this renderer never reads the
/// facing), with the configured down/up ranges around the player's feet cell.
pub fn number_volume(cfg: &OverlayConfig) -> ScanVolume {
    let h = cfg.hrange.max(0);
    ScanVolume {
        west: h,
        east: h,
        north: h,
        south: h,
        down: cfg.downrange.max(0),
        up: cfg.uprange.max(0),
    }
}

/// Whether a unit-square rectangle holds the point `(px, pz)`.
fn rect_contains(r: [f64; 4], px: f64, pz: f64) -> bool {
    r[0] <= px && px <= r[2] && r[1] <= pz && pz <= r[3]
}

/// `BlockState.isFaceSturdy(UP, FULL)`: the block's shape covers its whole
/// upper face. Vanilla samples the face just inside the block boundary and
/// asks whether it is full; `boxes` here is the collision shape.
pub fn is_sturdy_top(boxes: &[[f64; 6]]) -> bool {
    // The face slice at y = 1: only a box that spans that boundary counts.
    const EPS: f64 = 1.0e-6;
    let mut rects: Vec<[f64; 4]> = Vec::new();
    for b in boxes {
        if b[1] >= 1.0 || b[4] <= 1.0 - EPS {
            continue;
        }
        let rect = [
            b[0].clamp(0.0, 1.0),
            b[2].clamp(0.0, 1.0),
            b[3].clamp(0.0, 1.0),
            b[5].clamp(0.0, 1.0),
        ];
        if rect[0] < rect[2] && rect[1] < rect[3] {
            rects.push(rect);
        }
    }
    if rects.is_empty() {
        return false;
    }
    // Exact union coverage: split the square on every rectangle edge and test
    // each piece's midpoint. The union bounds alone would accept an L-shape
    // whose missing corner no box covers.
    let mut xs = vec![0.0, 1.0];
    let mut zs = vec![0.0, 1.0];
    for r in &rects {
        xs.push(r[0]);
        xs.push(r[2]);
        zs.push(r[1]);
        zs.push(r[3]);
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    zs.sort_by(f64::total_cmp);
    zs.dedup();
    for pair in xs.windows(2) {
        let mx = (pair[0] + pair[1]) / 2.0;
        for zpair in zs.windows(2) {
            let mz = (zpair[0] + zpair[1]) / 2.0;
            if !rects.iter().any(|r| rect_contains(*r, mx, mz)) {
                return false;
            }
        }
    }
    true
}

/// The `NumberOverlayRenderer` cell test: a non-full cell with a sturdy block
/// below, drawn when its block light is non-zero or the scanner cached it.
pub fn number_cell(sturdy_below: bool, cell_full: bool, block_light: i32, cached: bool) -> bool {
    sturdy_below && !cell_full && (block_light != 0 || cached)
}

/// Plan the number renderer's digits. The jar draws each sample's block-light
/// value in its spawn mode's colour, the digit `0` included.
pub fn plan_numbers(samples: &[LightSample], cfg: LightConfig) -> Vec<Line> {
    let mut out = Vec::new();
    // The jar draws the string with its Font and never reads the width
    // setting: a number keeps its fixed stroke at any spawn_line_width.
    let width = NUMBER_STROKE_WIDTH;
    for s in samples {
        // Same runtime line cap as the cross renderer.
        if out.len() >= MAX_LIGHT_LINES {
            break;
        }
        let mode = spawn_mode(s.block, s.sky, cfg.save_level);
        let color = mode_color_in(mode, &cfg);
        let cx = s.x as f64 + 0.5;
        let cz = s.z as f64 + 0.5;
        let cy = s.y as f64 + 0.06;
        let value = s.block.clamp(0, 15) as u8;
        // The jar keeps the pose scale as a float (`d2f` of the config
        // double), so the f32 rule is exact in f64.
        let scale = f64::from(number_glyph_scale(cfg.number_scale));
        let gap = 0.45 * scale;
        let tens = value / 10;
        let ones = value % 10;
        let make_draw = |ox: f64| DigitDraw {
            ox,
            y: cy,
            oz: cz - 0.5 * scale,
            scale,
            color,
            width,
        };
        if tens > 0 {
            push_digit(&mut out, tens, make_draw(cx - (0.60 * scale + gap) / 2.0));
        }
        let ones_x = cx - 0.30 * scale
            + if tens > 0 {
                (0.60 * scale + gap) / 2.0
            } else {
                0.0
            };
        push_digit(&mut out, ones, make_draw(ones_x));
    }
    out
}

// ---------------------------------------------------------------------------
// Slice 25: the number renderer's box origin.
//
// `NumberOverlayRenderer.renderOverlays` (javap of the cached jar) reads
// `Minecraft.player` (offsets 87-91) and centres its box on
// `Player.blockPosition()` (121-126): the floor of the player's feet
// position. The camera sits at the eye, so the feet are the eye minus
// `Camera.eye_height`; the scanner's origin is a separate, recorded
// approximation (the eye's floor minus one).

/// The block a camera stands in: the floor of the feet position, the eye
/// minus the eye height (`Camera.position` is the eye, `Camera.eye_height`
/// the distance down to the feet). For a camera on the local player this is
/// the jar's `player.blockPosition()`.
pub fn feet_block_position(eye: [f64; 3], eye_height: f64) -> [i32; 3] {
    let feet_y = eye[1] - eye_height;
    [
        eye[0].floor() as i32,
        feet_y.floor() as i32,
        eye[2].floor() as i32,
    ]
}

/// The origin a client scan pass is centred on: the block the camera stands
/// in. `LightScannerBase.update` floors the player's feet position
/// (`Player.getX/getY/getZ` -> `Math.floor`) and centres its box there; the
/// number renderer centres on `Player.blockPosition()`, the same cell. Both
/// passes take this one origin.
pub fn scan_origin(eye: [f64; 3], eye_height: f64) -> [i32; 3] {
    feet_block_position(eye, eye_height)
}

// ---------------------------------------------------------------------------
// Slice 28: the placement gate's entity dimensions.
//
// `LightScannerVanilla.getSpawnModeAt` (javap of the cached jar) tests
// `SpawnPlacementTypes.ON_GROUND.isSpawnPositionOk(level, pos, type)` for every
// summonable MONSTER entity type, or for `EntityType.ZOMBIE` alone when
// `light.simpleCheck`. At c666da0 the SDK reads a type's registered dimensions
// (`ItemsHost::entity_type_dimensions`, `EntityType.getDimensions()`) and
// whether a state may spawn it (`BlockStates::is_valid_spawn`), so both halves
// of the test are expressible: the block below must be a valid spawn surface
// and the type's spawn box must have no collision.

/// An entity type's registered default dimensions as the placement gate uses
/// them (`EntityType.getDimensions()`): the spawn box is `width` wide and
/// `height` tall. The eye height is a readback field only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnDims {
    /// Bounding-box width in blocks.
    pub width: f32,
    /// Bounding-box height in blocks.
    pub height: f32,
}

/// `EntityType.spawnDimensionsScale` for `entity_type`: the factor
/// `getSpawnAABB` applies to the registered dimensions (vanilla: 4.0 for the
/// slime and magma cube, 2.0 for the sulfur cube, 1.0 otherwise). A bare path
/// is in `minecraft`, as `Identifier.parse` reads it.
pub fn spawn_dimensions_scale(entity_type: &str) -> f32 {
    let (namespace, path) = entity_type
        .split_once(':')
        .unwrap_or(("minecraft", entity_type));
    match (namespace, path) {
        ("minecraft", "slime" | "magma_cube") => 4.0,
        ("minecraft", "sulfur_cube") => 2.0,
        _ => 1.0,
    }
}

/// `EntityType.getSpawnAABB(x + 0.5, y, z + 0.5)`: the box a type of `dims`
/// occupies standing at cell `pos`, centred on the cell and scaled by
/// `scale`.
pub fn spawn_box(pos: [i32; 3], dims: SpawnDims, scale: f32) -> [f64; 6] {
    let half = f64::from(dims.width) * f64::from(scale) / 2.0;
    let height = f64::from(dims.height) * f64::from(scale);
    let x = f64::from(pos[0]) + 0.5;
    let y = f64::from(pos[1]);
    let z = f64::from(pos[2]) + 0.5;
    [x - half, y, z - half, x + half, y + height, z + half]
}

/// Order placement candidates smallest box first, so an open cell answers
/// with one collision query; ties keep their input order.
pub fn sorted_by_box<T>(mut rows: Vec<(T, SpawnDims)>) -> Vec<(T, SpawnDims)> {
    rows.sort_by(|a, b| {
        let height = a.1.height.total_cmp(&b.1.height);
        height.then(a.1.width.total_cmp(&b.1.width))
    });
    rows
}

/// The `MONSTER` half of `EntityType.getCategory()` for one registered type
/// (`MobCategory` in the pin, reduced to the one distinction the jar's
/// `typesToCheck` predicate reads). `Unknown` means the id names no mob type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityCategory {
    /// `MobCategory::Monster`.
    Monster,
    /// Any other `MobCategory` (`Creature`, `Misc`, ...).
    Other,
    /// The id is not a registered mob type at all.
    Unknown,
}

/// The jar's `typesToCheck` predicate `canSummon() && getCategory() == MONSTER`
/// over the registry's ids and their read categories, in registry order. At
/// ee172b7 the pin exposes `KeysHost::entity_type_category` but no
/// `canSummon()` read for a registered type, so the summonable conjunct stays
/// a recorded gap and this applies the category half to every registered type.
pub fn monster_type_ids(entries: &[(&str, EntityCategory)]) -> Vec<String> {
    entries
        .iter()
        .filter(|(_, category)| *category == EntityCategory::Monster)
        .map(|(id, _)| (*id).to_owned())
        .collect()
}

/// The jar's candidate ids: the zombie alone under `simpleCheck`
/// (`EntityType.ZOMBIE`), else the monster list the caller read from the
/// registry.
pub fn candidate_ids(simple_check: bool, monsters: &[String]) -> Vec<String> {
    if simple_check {
        vec!["minecraft:zombie".to_owned()]
    } else {
        monsters.to_vec()
    }
}

/// One spawn-box coordinate as the readback prints it: three decimals at
/// most, trailing zeros trimmed (`51`, `3.7`, `52.95`).
pub fn coord_text(v: f64) -> String {
    let text = format!("{v:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The parsed readback of one `/moreoverlays dims` call.
pub fn dims_readback(id: &str, width: f32, height: f32, eye_height: f32) -> String {
    format!("dims {id} width={width} height={height} eye_height={eye_height}")
}

/// The parsed readback of one `/moreoverlays placement` call: the box the type
/// would occupy, the halves of the `ON_GROUND` rule and the answer.
#[expect(clippy::too_many_arguments, reason = "one parsed readback line")]
pub fn placement_readback(
    id: &str,
    pos: [i32; 3],
    spawn_aabb: [f64; 6],
    valid_spawn: bool,
    empty_cell: bool,
    empty_above: bool,
    cell_liquid: bool,
    above_liquid: bool,
    fits: bool,
) -> String {
    format!(
        "placement {id} pos={},{},{} box={},{},{},{},{},{} validSpawn={valid_spawn} emptyCell={empty_cell} emptyAbove={empty_above} cellLiquid={cell_liquid} aboveLiquid={above_liquid} fits={fits}",
        pos[0],
        pos[1],
        pos[2],
        coord_text(spawn_aabb[0]),
        coord_text(spawn_aabb[1]),
        coord_text(spawn_aabb[2]),
        coord_text(spawn_aabb[3]),
        coord_text(spawn_aabb[4]),
        coord_text(spawn_aabb[5]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The player's standing eye height above the feet (vanilla 1.62).
    const EYE_HEIGHT_FOR_TEST: f64 = 1.62;

    fn cam() -> [f64; 3] {
        // Player standing at the middle of chunk (0,0), eye 1.62 above the floor.
        [8.0, 71.62, 8.0]
    }

    fn lines(mode: RenderMode, cfg: ChunkConfig) -> Vec<Line> {
        plan_lines(mode, cam(), EYE_HEIGHT_FOR_TEST, 384, cfg, 40.0)
    }

    /// The Overworld's spans at `cam()`: feet y 70, level height 384.
    fn spans() -> ChunkSpans {
        chunk_spans(cam()[1] - EYE_HEIGHT_FOR_TEST, 384)
    }

    #[test]
    fn none_mode_draws_nothing() {
        assert!(lines(RenderMode::None, ChunkConfig::default()).is_empty());
    }

    #[test]
    fn toggle_cycles_all_four_modes_in_jar_order() {
        let mut mode = RenderMode::default();
        assert_eq!(mode, RenderMode::None);
        for want in [
            RenderMode::Corners,
            RenderMode::Grid,
            RenderMode::Regions,
            RenderMode::None,
        ] {
            mode = mode.next();
            assert_eq!(
                mode, want,
                "the jar's toggleMode order is NONE,CORNERS,GRID,REGIONS"
            );
        }
    }

    #[test]
    fn grid_draws_the_radius_lattice_in_red() {
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        assert!(
            got.iter().any(|l| l.color == EDGE_COLOR),
            "the jar's renderEdge ring around the current chunk is drawn in the edge red"
        );
    }

    #[test]
    fn grid_draws_the_current_chunk_in_green() {
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        assert!(
            got.iter().any(|l| l.color == GRID_COLOR),
            "the current chunk's boundary is the jar's renderGrid green"
        );
    }

    fn count_color(mode: RenderMode, cfg: ChunkConfig, color: u32) -> usize {
        let drawn = lines(mode, cfg);
        drawn.iter().filter(|l| l.color == color).count()
    }

    #[test]
    fn radius_two_extends_the_red_lattice() {
        // The jar's radius loop draws `renderEdge` posts at EVERY chunk
        // boundary from `-16 - radius*16` to `radius*16` (javap of
        // ChunkBoundsRenderer), all in render_chunkEdgeColor. So a bigger
        // chunkbounds.radius is more red lattice, not the same lines moved.
        let one = count_color(RenderMode::Grid, ChunkConfig::default(), EDGE_COLOR);
        let wide = ChunkConfig {
            edge_radius: 2,
            ..ChunkConfig::default()
        };
        let two = count_color(RenderMode::Grid, wide, EDGE_COLOR);
        assert!(
            two > one,
            "radius=2 must extend the red lattice: {two} vs {one}"
        );
    }

    #[test]
    fn plane_y_is_the_jars_truncated_feet_y() {
        // ChunkBoundsRenderer.renderOverlays: `(int) player.getY()` is a Java
        // d2i, truncation toward zero - not a floor.
        assert_eq!(plane_y(51.5), 51.0);
        assert_eq!(plane_y(51.0), 51.0);
        assert_eq!(plane_y(-0.5), 0.0, "Java (int) truncates toward zero");
        assert_eq!(plane_y(-1.5), -1.0);
    }

    #[test]
    fn the_slab_keeps_the_jars_plane() {
        // A bottom slab puts the feet halfway up a block. The jar truncates the
        // feet y, so its span (and the plane through its centre) does not move
        // between the floor and the slab - unlike an eye-relative plane.
        assert_eq!(plane_y(70.5), plane_y(70.0));
    }

    #[test]
    fn corner_legs_lie_on_the_player_plane() {
        // The flattened leftovers (the CORNERS legs and the REGIONS borders)
        // still draw on the jar's y plane; the lattice, middle and grid lines
        // are vertical spans instead (chunk_spans).
        let eye = cam();
        let feet = eye[1] - EYE_HEIGHT_FOR_TEST;
        let drawn = plan_lines(
            RenderMode::Corners,
            eye,
            EYE_HEIGHT_FOR_TEST,
            384,
            ChunkConfig::default(),
            40.0,
        );
        let horizontals: Vec<&Line> = drawn.iter().filter(|l| l.from[1] == l.to[1]).collect();
        assert!(
            !horizontals.is_empty(),
            "CORNERS keeps its horizontal corner legs"
        );
        for line in horizontals {
            assert_eq!(
                line.from[1],
                plane_y(feet),
                "the legs sit on the player's feet block, not eye-1.5"
            );
        }
    }

    #[test]
    fn chunk_spans_follow_the_jars_span_math() {
        // ChunkBoundsRenderer.renderOverlays: y = (int) player.getY(),
        // minY = min(levelHeight, y - 16), maxY = min(levelHeight, y + 16),
        // bottomY = min(minY, 0).
        let s = chunk_spans(70.5, 384);
        assert_eq!(s.y, 70, "Java (int) truncates the feet y");
        assert_eq!(s.min_y, 54, "minY is y - 16");
        assert_eq!(s.max_y, 86, "maxY is y + 16");
        assert_eq!(s.bottom_y, 0, "bottomY = min(minY, 0)");
        assert_eq!(s.level_height, 384);
    }

    #[test]
    fn chunk_spans_clamp_to_the_level_height() {
        // Every span end takes Math.min(levelHeight, ...): near the world top
        // the grid stops at the height, and a short level caps both ends.
        let high = chunk_spans(300.0, 384);
        assert_eq!((high.min_y, high.max_y), (284, 316));
        let short = chunk_spans(70.0, 64);
        assert_eq!(
            (short.min_y, short.max_y),
            (54, 64),
            "maxY = min(levelHeight, y + 16) is the level height"
        );
        assert_eq!(short.bottom_y, 0);
    }

    #[test]
    fn chunk_spans_bottom_is_the_min_when_it_is_negative() {
        // Below y 16 the grid's minY is negative and bottomY follows it.
        let s = chunk_spans(5.0, 384);
        assert_eq!((s.min_y, s.max_y), (-11, 21));
        assert_eq!(s.bottom_y, -11, "bottomY = min(minY, 0)");
    }

    #[test]
    fn chunk_spans_readback_names_both_spans() {
        assert_eq!(
            chunk_spans(70.5, 384).readback(),
            "y=70 grid=54..86 lattice=0..384",
            "the parsed readback carries y, the grid span and the lattice span"
        );
    }

    #[test]
    fn every_planned_chunk_line_is_a_vertical_post() {
        // renderEdge and renderGrid both emit (x, y1, z)-(x, y2, z): in GRID
        // mode (no corner legs, no region borders) every line is vertical.
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        assert!(!got.is_empty());
        for l in &got {
            assert_eq!(l.from[0], l.to[0], "not vertical in x: {l:?}");
            assert_eq!(l.from[2], l.to[2], "not vertical in z: {l:?}");
        }
    }

    #[test]
    fn the_lattice_is_a_grid_of_posts_spanning_bottom_to_level_height() {
        use std::collections::BTreeSet;
        let s = spans();
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        let posts: Vec<&Line> = got
            .iter()
            .filter(|l| {
                l.color == EDGE_COLOR
                    && l.from[1] == f64::from(s.bottom_y)
                    && l.to[1] == f64::from(s.level_height)
            })
            .collect();
        assert_eq!(
            posts.len(),
            16,
            "radius 1 is the jar's 4 x 4 lattice intersections, got {posts:?}"
        );
        let xs: BTreeSet<i64> = posts.iter().map(|l| l.from[0] as i64).collect();
        let zs: BTreeSet<i64> = posts.iter().map(|l| l.from[2] as i64).collect();
        assert_eq!(xs, BTreeSet::from([-16, 0, 16, 32]));
        assert_eq!(zs, BTreeSet::from([-16, 0, 16, 32]));
    }

    #[test]
    fn the_grid_boundary_is_a_fence_of_min_to_max_posts() {
        let s = spans();
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        let fence: Vec<&Line> = got.iter().filter(|l| l.color == GRID_COLOR).collect();
        assert_eq!(
            fence.len(),
            4 * 17,
            "four boundaries, one post per block, both ends"
        );
        for l in fence {
            assert_eq!(
                (l.from[1], l.to[1]),
                (f64::from(s.min_y), f64::from(s.max_y)),
                "renderGrid spans minY..maxY: {l:?}"
            );
        }
    }

    #[test]
    fn the_middle_marker_is_the_jars_single_vertical_post() {
        let s = spans();
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        let middle: Vec<&Line> = got.iter().filter(|l| l.color == MIDDLE_COLOR).collect();
        assert_eq!(
            middle.len(),
            1,
            "renderOverlays calls renderEdge ONCE for the middle: {middle:?}"
        );
        assert_eq!(
            middle[0].from,
            [8.0, f64::from(s.bottom_y), 8.0],
            "the post is at the chunk centre"
        );
        assert_eq!(
            middle[0].to,
            [8.0, f64::from(s.level_height), 8.0],
            "and spans bottomY..levelHeight"
        );
    }

    #[test]
    fn a_wider_radius_adds_posts_along_both_axes() {
        use std::collections::BTreeSet;
        fn posts(cfg: ChunkConfig) -> Vec<Line> {
            let bottom = f64::from(spans().bottom_y);
            lines(RenderMode::Grid, cfg)
                .into_iter()
                .filter(|l| l.color == EDGE_COLOR && l.from[1] == bottom)
                .collect()
        }
        fn axis_set(v: &[Line], axis: usize) -> BTreeSet<i64> {
            v.iter().map(|l| l.from[axis] as i64).collect()
        }
        let wide = ChunkConfig {
            edge_radius: 2,
            ..ChunkConfig::default()
        };
        let one = posts(ChunkConfig::default());
        let two = posts(wide);
        assert!(two.len() > one.len(), "a wider radius is more posts");
        assert!(
            axis_set(&two, 0).len() > axis_set(&one, 0).len(),
            "the post columns grow with the radius"
        );
        assert!(
            axis_set(&two, 2).len() > axis_set(&one, 2).len(),
            "and so do the post rows"
        );
    }

    #[test]
    fn the_current_chunk_boundaries_are_the_grid_colour() {
        // The jar's four renderGrid calls paint a fence along the current
        // chunk's boundary in render_chunkGridColor; the red renderEdge lattice
        // is the ring around it.
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        let s = spans();
        let cx = (cam()[0] / CHUNK_SIZE as f64).floor() as i32;
        let cz = (cam()[2] / CHUNK_SIZE as f64).floor() as i32;
        let (x1, z1) = ((cx * CHUNK_SIZE) as f64, (cz * CHUNK_SIZE) as f64);
        let (x2, z2) = (x1 + 16.0, z1 + 16.0);
        let fence: Vec<&Line> = got
            .iter()
            .filter(|l| {
                let on_x = l.from[0] == x1 || l.from[0] == x2;
                let on_z = l.from[2] == z1 || l.from[2] == z2;
                (on_x || on_z) && l.from[1] == f64::from(s.min_y) && l.to[1] == f64::from(s.max_y)
            })
            .collect();
        assert!(!fence.is_empty(), "the boundary is drawn as min..max posts");
        assert!(
            fence.iter().all(|l| l.color == GRID_COLOR),
            "every line on the current chunk's boundary takes the jar's grid green, got {:?}",
            fence
                .iter()
                .filter(|l| l.color != GRID_COLOR)
                .map(|l| l.color)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn chunk_lines_take_the_configured_colours() {
        // The jar reads render_chunkEdgeColor / GridColor / MiddleColor from
        // Config.class; ChunkConfig carries them (already opaque), so a pack
        // that overrides one must see it on the lines instead of the constant
        // default.
        let cfg = ChunkConfig {
            edge_color: 0xFF00_00FF,
            grid_color: 0xFF00_00AA,
            middle_color: 0xFF00_0055,
            ..ChunkConfig::default()
        };
        let grid = lines(RenderMode::Grid, cfg);
        assert!(
            grid.iter().any(|l| l.color == cfg.edge_color),
            "the radius lattice takes render_chunkEdgeColor"
        );
        assert!(
            grid.iter().any(|l| l.color == cfg.grid_color),
            "the current chunk takes render_chunkGridColor"
        );
        assert!(
            grid.iter().any(|l| l.color == cfg.middle_color),
            "the middle cross takes render_chunkMiddleColor"
        );
        let corners = lines(RenderMode::Corners, cfg);
        assert!(
            corners.iter().any(|l| l.color == cfg.edge_color),
            "corner legs and the lattice take render_chunkEdgeColor"
        );
        assert!(
            corners.iter().any(|l| l.color == cfg.middle_color),
            "the middle cross takes render_chunkMiddleColor in CORNERS too"
        );
    }

    #[test]
    fn middle_cross_is_yellow_only_when_enabled() {
        let on = lines(RenderMode::Grid, ChunkConfig::default());
        assert!(
            on.iter().any(|l| l.color == MIDDLE_COLOR),
            "chunkbounds.middle=true must draw the middle cross in yellow"
        );
        let off = lines(
            RenderMode::Grid,
            ChunkConfig {
                show_middle: false,
                ..ChunkConfig::default()
            },
        );
        assert!(
            !off.iter().any(|l| l.color == MIDDLE_COLOR),
            "chunkbounds.middle=false must draw no middle cross"
        );
    }

    #[test]
    fn radius_zero_draws_the_current_chunks_corner_posts() {
        // radius=0: the jar's radius loop covers dx = -16, 0 only, so its four
        // renderEdge posts sit exactly on the current chunk's corners in the
        // edge red, and the renderGrid fence still draws the four boundaries.
        let zero = ChunkConfig {
            edge_radius: 0,
            ..ChunkConfig::default()
        };
        let got = lines(RenderMode::Grid, zero);
        let posts: Vec<&Line> = got.iter().filter(|l| l.color == EDGE_COLOR).collect();
        assert_eq!(posts.len(), 4, "2 x 2 lattice intersections");
        let at: Vec<(i64, i64)> = posts
            .iter()
            .map(|l| (l.from[0] as i64, l.from[2] as i64))
            .collect();
        assert_eq!(at, vec![(0, 0), (0, 16), (16, 0), (16, 16)]);
        assert!(
            got.iter().filter(|l| l.color == GRID_COLOR).count() == 4 * 17,
            "radius 0 still draws the whole current-chunk fence"
        );
    }

    #[test]
    fn corners_draw_eight_short_red_legs() {
        let got = lines(RenderMode::Corners, ChunkConfig::default());
        let legs: Vec<_> = got
            .iter()
            .filter(|l| {
                let dx = l.to[0] - l.from[0];
                let dz = l.to[2] - l.from[2];
                l.from[1] == l.to[1]
                    && ((dx.abs() <= 3.0 && dz.abs() < 1e-9)
                        || (dz.abs() <= 3.0 && dx.abs() < 1e-9))
            })
            .collect();
        assert_eq!(legs.len(), 8, "four corners times two legs each");
        assert!(
            legs.iter().all(|l| l.color == EDGE_COLOR),
            "corner legs use the jar's edge red"
        );
    }

    /// Whether a vertical post from `span.0` to `span.1` sits at `(x, z)`.
    fn has_post(got: &[Line], x: f64, z: f64, color: u32, span: (f64, f64)) -> bool {
        got.iter()
            .any(|l| l.color == color && l.from == [x, span.0, z] && l.to == [x, span.1, z])
    }

    #[test]
    fn corners_and_regions_draw_the_unconditional_radius_lattice() {
        // The jar's radius loop precedes the mode switch (javap of
        // ChunkBoundsRenderer.renderOverlays): every mode draws the lattice
        // posts from bottomY to levelHeight around the chunk.
        let s = spans();
        let span = (f64::from(s.bottom_y), f64::from(s.level_height));
        for mode in [RenderMode::Corners, RenderMode::Regions] {
            let one = lines(mode, ChunkConfig::default());
            for at in [-16.0, 0.0, 16.0, 32.0] {
                assert!(
                    has_post(&one, at, 0.0, EDGE_COLOR, span),
                    "{mode:?} must draw the x={at} lattice post"
                );
                assert!(
                    has_post(&one, 0.0, at, EDGE_COLOR, span),
                    "{mode:?} must draw the z={at} lattice post"
                );
            }
            let zero = lines(
                mode,
                ChunkConfig {
                    edge_radius: 0,
                    ..ChunkConfig::default()
                },
            );
            for at in [0.0, 16.0] {
                assert!(
                    has_post(&zero, at, 0.0, EDGE_COLOR, span),
                    "{mode:?} at radius 0 keeps the x={at} boundary"
                );
            }
            for at in [-16.0, 32.0] {
                assert!(
                    !has_post(&zero, at, 0.0, EDGE_COLOR, span),
                    "{mode:?} at radius 0 has no x={at} boundary"
                );
            }
        }
    }

    #[test]
    fn the_middle_post_is_drawn_in_every_mode() {
        // chunk_ShowMiddle also precedes the GRID branch: the one vertical post
        // at the chunk centre (8, 8 for chunk (0,0)) is drawn in CORNERS, GRID
        // and REGIONS alike.
        for mode in [RenderMode::Corners, RenderMode::Grid, RenderMode::Regions] {
            let got = lines(mode, ChunkConfig::default());
            assert_eq!(
                got.iter().filter(|l| l.color == MIDDLE_COLOR).count(),
                1,
                "{mode:?} must draw the jar's one middle post"
            );
        }
    }

    #[test]
    fn middle_off_draws_no_cross_in_any_mode() {
        for mode in [RenderMode::Corners, RenderMode::Grid, RenderMode::Regions] {
            let got = lines(
                mode,
                ChunkConfig {
                    show_middle: false,
                    ..ChunkConfig::default()
                },
            );
            assert_eq!(
                got.iter().filter(|l| l.color == MIDDLE_COLOR).count(),
                0,
                "{mode:?} with chunkbounds.middle=false draws no cross"
            );
        }
    }

    #[test]
    fn regions_draw_red_lines_at_512_block_boundaries() {
        let got = lines(RenderMode::Regions, ChunkConfig::default());
        // The region borders are the lines sitting on a multiple of 512 and
        // spanning the extent; the unconditional lattice at x=0/z=0 is one of
        // them too (0 is a region boundary).
        let on_region = |v: f64| v % REGION_SIZE as f64 == 0.0;
        let region: Vec<_> = got
            .iter()
            .filter(|l| {
                (on_region(l.from[0]) && (l.to[0] - l.from[0]).abs() < 1e-9)
                    || (on_region(l.from[2]) && (l.to[2] - l.from[2]).abs() < 1e-9)
            })
            .collect();
        assert!(
            !region.is_empty(),
            "REGIONS must draw the region boundary at x=0/z=0"
        );
        assert!(
            region.iter().all(|l| l.color == EDGE_COLOR),
            "region boundaries use the jar's edge red"
        );
        assert!(
            got.iter().all(|l| [l.from, l.to]
                .iter()
                .all(|p| (p[0] - cam()[0]).abs() <= 40.0 && (p[2] - cam()[2]).abs() <= 40.0)),
            "every line stays inside the requested extent (camera-relative)"
        );
    }

    // ---- slice 2: light / mob-spawn overlay (the light-to-colour rule) ----

    fn sample(block: i32, sky: i32) -> LightSample {
        LightSample {
            x: 0,
            y: 70,
            z: 0,
            block,
            sky,
        }
    }

    #[test]
    fn dark_cell_without_sky_is_always_spawn() {
        assert_eq!(
            spawn_mode(0, 0, 1),
            SpawnMode::Always,
            "block 0 and sky 0 are below save level 1: mobs spawn always (red)"
        );
    }

    #[test]
    fn dark_cell_with_sky_is_night_spawn() {
        assert_eq!(
            spawn_mode(0, 15, 1),
            SpawnMode::Night,
            "block 0 but sky 15: mobs spawn at night (yellow)"
        );
    }

    #[test]
    fn torch_lit_cell_is_safe() {
        assert_eq!(
            spawn_mode(14, 15, 1),
            SpawnMode::Safe,
            "block light >= save level: no spawn possible (green/none)"
        );
    }

    #[test]
    fn save_level_boundary_is_safe() {
        assert_eq!(
            spawn_mode(1, 0, 1),
            SpawnMode::Safe,
            "the jar uses a strict `<` against saveLevel: equality is safe"
        );
    }

    #[test]
    fn always_mode_is_red() {
        assert_eq!(
            mode_color(SpawnMode::Always),
            SPAWN_ALWAYS_COLOR,
            "spawn_always_color is 0xFF0000 in the jar"
        );
    }

    #[test]
    fn night_mode_is_yellow() {
        assert_eq!(
            mode_color(SpawnMode::Night),
            SPAWN_NIGHT_COLOR,
            "spawn_night_color is 0xFFFF00 in the jar"
        );
    }

    #[test]
    fn safe_mode_is_green() {
        assert_eq!(
            mode_color(SpawnMode::Safe),
            SPAWN_SAFE_COLOR,
            "spawn_safe_color is 0x00FF00 in the jar"
        );
    }

    #[test]
    fn cross_mode_skips_safe_cells_and_marks_always_in_red() {
        let got = plan_light(&[sample(14, 15), sample(0, 0)], LightConfig::default());
        assert!(
            !got.is_empty(),
            "the dark (always) cell must be marked with a red cross"
        );
        assert!(
            got.iter().all(|l| l.color == SPAWN_ALWAYS_COLOR),
            "only the always-spawn cell is drawn, in spawn_always_color red"
        );
    }

    #[test]
    fn number_mode_marks_a_lit_cell_in_green() {
        let got = plan_numbers(
            &[sample(14, 15)],
            LightConfig {
                numbers: true,
                ..LightConfig::default()
            },
        );
        assert!(
            !got.is_empty() && got.iter().all(|l| l.color == SPAWN_SAFE_COLOR),
            "a lit cell in number mode is drawn in spawn_safe_color green"
        );
    }

    #[test]
    fn every_line_is_finite_and_bounded() {
        for mode in [RenderMode::Corners, RenderMode::Grid, RenderMode::Regions] {
            for line in lines(mode, ChunkConfig::default()) {
                for p in [line.from, line.to] {
                    assert!(
                        p.iter().all(|v| v.is_finite()),
                        "non-finite endpoint: {line:?}"
                    );
                    assert!(
                        (p[0] - cam()[0]).abs() <= 40.0,
                        "x outside extent: {line:?}"
                    );
                    assert!(
                        (p[2] - cam()[2]).abs() <= 40.0,
                        "z outside extent: {line:?}"
                    );
                }
                assert!(line.width > 0.0 && line.width.is_finite());
            }
        }
    }

    // ---- slice 3: the file-backed config reader (written red first) ----

    #[test]
    fn config_reads_spawn_safe_color_from_file() {
        let cfg = parse_config("render_spawnSafeColor=0x0000FF\n");
        assert_eq!(
            cfg.spawn_safe_color, 0x0000_00FF,
            "render_spawnSafeColor from the package's config must replace the green default"
        );
    }

    #[test]
    fn config_accepts_the_jars_toml_paths_for_the_spawn_colours() {
        // The jar's own file is TOML under [rendersettings]: spawn_always_color,
        // spawn_night_color and spawn_safe_color (javap of Config.class). A pack
        // that carries the Java mod's values across must keep them.
        let cfg = parse_config(
            "rendersettings.spawn_always_color=0x0000FF\n\
             rendersettings.spawn_night_color=0x00FF00\n\
             rendersettings.spawn_safe_color=0xFF0000\n",
        );
        assert_eq!(
            cfg.spawn_always_color, 0x0000_00FF,
            "the jar's spawn_always_color is the always cross colour"
        );
        assert_eq!(
            cfg.spawn_night_color, 0x0000_FF00,
            "the jar's spawn_night_color is the night cross colour"
        );
        assert_eq!(
            cfg.spawn_safe_color, 0x00FF_0000,
            "the jar's spawn_safe_color is the safe number colour"
        );
    }

    #[test]
    fn config_accepts_the_jars_light_paths() {
        // The jar's file is TOML and every light setting lives under its
        // [lightoverlay] table (javap of Config.class: the builder pushes
        // "lightoverlay" before spawn_numbers .. update_interval_frames). A
        // pack carrying the Java mod's values must keep them.
        let cfg = parse_config(
            "lightoverlay.hrange=9\n\
             lightoverlay.uprange=8\n\
             lightoverlay.downrange=7\n\
             lightoverlay.saveLevel=4\n\
             lightoverlay.ignoreLayer=true\n\
             lightoverlay.ignoreSpawnList=true\n\
             lightoverlay.simpleCheck=true\n\
             lightoverlay.update_interval_frames=30\n\
             lightoverlay.spawn_numbers=true\n",
        );
        assert_eq!(cfg.hrange, 9, "lightoverlay.hrange is light.hrange");
        assert_eq!(cfg.uprange, 8, "lightoverlay.uprange is light.uprange");
        assert_eq!(
            cfg.downrange, 7,
            "lightoverlay.downrange is light.downrange"
        );
        assert_eq!(
            cfg.save_level, 4,
            "lightoverlay.saveLevel is light.saveLevel"
        );
        assert!(cfg.ignore_layer, "lightoverlay.ignoreLayer");
        assert!(cfg.ignore_spawn_list, "lightoverlay.ignoreSpawnList");
        assert!(cfg.simple_check, "lightoverlay.simpleCheck");
        assert_eq!(
            cfg.update_interval_frames, 30,
            "lightoverlay.update_interval_frames"
        );
        assert!(cfg.spawn_numbers, "lightoverlay.spawn_numbers");
    }

    #[test]
    fn config_accepts_the_jars_render_paths() {
        // [rendersettings] names the chunk colours chunk_edge_color,
        // chunk_grid_color and chunk_mid_color (javap of Config.class), while
        // this file spells them render_chunk*Color.
        let cfg = parse_config(
            "rendersettings.chunk_edge_color=0x0000FF\n\
             rendersettings.chunk_grid_color=0x0000AA\n\
             rendersettings.chunk_mid_color=0x000055\n",
        );
        assert_eq!(
            cfg.chunk_edge_color, 0x0000_00FF,
            "the jar's chunk_edge_color is the chunk edge colour"
        );
        assert_eq!(
            cfg.chunk_grid_color, 0x0000_00AA,
            "the jar's chunk_grid_color is the neighbour grid colour"
        );
        assert_eq!(
            cfg.chunk_middle_color, 0x0000_0055,
            "the jar's chunk_mid_color is the middle cross colour"
        );
    }

    #[test]
    fn config_reads_the_jars_toml_sections() {
        // A real jar config file nests keys under table headers instead of
        // dotted lines: a [section] header applies to every bare key below it
        // until the next header. Both spellings must read the same values.
        let cfg = parse_config(
            "[lightoverlay]\n\
             hrange=6\n\
             saveLevel=3\n\
             spawn_numbers=true\n\
             \n\
             [chunkbounds]\n\
             radius=2\n\
             middle=false\n\
             \n\
             [rendersettings]\n\
             spawn_always_color=0x0000FF\n\
             chunk_mid_color=0x000055\n",
        );
        assert_eq!(cfg.hrange, 6, "[lightoverlay] hrange");
        assert_eq!(cfg.save_level, 3, "[lightoverlay] saveLevel");
        assert!(cfg.spawn_numbers, "[lightoverlay] spawn_numbers");
        assert_eq!(cfg.edge_radius, 2, "[chunkbounds] radius");
        assert!(!cfg.show_middle, "[chunkbounds] middle=false");
        assert_eq!(
            cfg.spawn_always_color, 0x0000_00FF,
            "[rendersettings] spawn_always_color"
        );
        assert_eq!(
            cfg.chunk_middle_color, 0x0000_0055,
            "[rendersettings] chunk_mid_color"
        );
    }

    #[test]
    fn config_clamps_save_level_to_the_jar_range() {
        let high = parse_config("light.saveLevel=99\n");
        assert_eq!(
            high.save_level, SAVE_LEVEL_MAX,
            "saveLevel above its declared range clamps to the maximum"
        );
        let low = parse_config("light.saveLevel=-4\n");
        assert_eq!(
            low.save_level, SAVE_LEVEL_MIN,
            "saveLevel below its declared range clamps to the minimum"
        );
    }

    #[test]
    fn config_reads_numbers_and_scan_ranges() {
        let cfg = parse_config(
            "rendersettings.spawn_numbers=true\nlight.uprange=8\nlight.downrange=7\nlight.hrange=9\n",
        );
        assert!(cfg.spawn_numbers, "spawn_numbers=true must be read");
        assert_eq!(cfg.uprange, 8, "light.uprange");
        assert_eq!(cfg.downrange, 7, "light.downrange");
        assert_eq!(cfg.hrange, 9, "light.hrange");
    }

    #[test]
    fn config_reads_chunkbounds_and_render_colours() {
        let cfg = parse_config(
            "chunkbounds.radius=2\nchunkbounds.middle=false\nrendersettings.chunk_line_thick=true\nrender_chunkEdgeColor=0x0000FF\nrender_chunkGridColor=0x0000AA\nrender_chunkMiddleColor=0x000055\n",
        );
        assert_eq!(cfg.edge_radius, 2, "chunkbounds.radius");
        assert!(!cfg.show_middle, "chunkbounds.middle=false");
        assert!(cfg.chunk_line_thick, "chunk_line_thick=true");
        assert_eq!(cfg.chunk_edge_color, 0x0000_00FF, "render_chunkEdgeColor");
        assert_eq!(cfg.chunk_grid_color, 0x0000_00AA, "render_chunkGridColor");
        assert_eq!(
            cfg.chunk_middle_color, 0x0000_0055,
            "render_chunkMiddleColor"
        );
    }

    #[test]
    fn config_unknown_keys_and_bad_values_keep_jar_defaults() {
        let cfg = parse_config(
            "# a comment\nunknown.key=7\nlight.saveLevel=not-a-number\nrender_spawnSafeColor=0xZZZZZZ\n",
        );
        assert_eq!(
            cfg,
            OverlayConfig::default(),
            "bad/unknown lines must not shift defaults"
        );
    }

    // ---- slice 12: the number scale and the line width (written red first) ----

    #[test]
    fn config_reads_the_jars_number_scale() {
        let cfg = parse_config("rendersettings.spawn_number_scale=0.5\n");
        assert_eq!(
            cfg.spawn_number_scale, 0.5,
            "the jar's spawn_number_scale must replace the default 0.07"
        );
    }

    #[test]
    fn config_reads_the_jars_float_line_width() {
        let cfg = parse_config("rendersettings.spawn_line_width=1.5\n");
        assert_eq!(
            cfg.spawn_line_width, 1.5,
            "the jar declares a DoubleValue: a fractional width must survive"
        );
    }

    #[test]
    fn number_scale_and_line_width_clamp_to_their_declared_ranges() {
        let low = parse_config(
            "rendersettings.spawn_number_scale=0.001\nrendersettings.spawn_line_width=-5\n",
        );
        assert_eq!(
            low.spawn_number_scale, NUMBER_SCALE_MIN,
            "a scale below the declared floor clamps to it"
        );
        assert_eq!(
            low.spawn_line_width, 0.0,
            "the jar declares the width's minimum as 0.0, not a render floor"
        );
        let high = parse_config(
            "rendersettings.spawn_number_scale=9\nrendersettings.spawn_line_width=999\n",
        );
        assert_eq!(
            high.spawn_number_scale, NUMBER_SCALE_MAX,
            "a scale above the declared ceiling clamps to it"
        );
        assert_eq!(
            high.spawn_line_width, 999.0,
            "the jar declares no 16 px render cap"
        );
    }

    #[test]
    fn line_width_takes_the_jars_declared_range() {
        // Config.class: `defineInRange(name, 2.0, 0.0, 1.7976931348623157E308)`.
        assert_eq!(LINE_WIDTH_MIN, 0.0, "the jar's declared width floor");
        assert_eq!(
            LINE_WIDTH_MAX,
            f32::MAX,
            "the jar's f64 ceiling saturates at the platform's f32"
        );
        let max = parse_config("rendersettings.spawn_line_width=1.7976931348623157E308\n");
        assert_eq!(
            max.spawn_line_width,
            f32::MAX,
            "the jar's own max literal must saturate, not silently keep the default"
        );
        let zero = parse_config("rendersettings.spawn_line_width=0\n");
        assert_eq!(
            zero.spawn_line_width, 0.0,
            "the jar's zero is its declared min"
        );
    }

    #[test]
    fn a_zero_width_still_draws_at_the_smallest_renderable_width() {
        let lines = plan_light(
            &[sample(0, 0)],
            LightConfig {
                line_width: 0.0,
                ..LightConfig::default()
            },
        );
        assert!(!lines.is_empty(), "a dark cell draws its cross");
        assert!(
            lines.iter().all(|l| l.width > 0.0),
            "the SDK refuses a non-positive width, so the draw floors it"
        );
    }

    #[test]
    fn a_maximum_width_draws_at_the_measured_draw_bound() {
        // The jar's ceiling saturates to f32::MAX in the config, but the GPU
        // line expansion collapsed there (measured red 2543 < 6175 at 16 px),
        // while a line wider than the view already covers it.
        let lines = plan_light(
            &[sample(0, 0)],
            LightConfig {
                line_width: f32::MAX,
                ..LightConfig::default()
            },
        );
        assert!(!lines.is_empty(), "a dark cell draws its cross");
        assert!(
            lines.iter().all(|l| l.width == MAX_DRAW_WIDTH),
            "the planned line draws at the measured bound, not the jar's raw ceiling"
        );
    }

    #[test]
    fn number_glyph_scale_is_the_jars_font_line_times_the_setting() {
        assert!(
            (number_glyph_scale(0.07) - 0.63).abs() < 1e-6,
            "the jar's default 0.07 scales a nine-pixel font line to 0.63 blocks, got {}",
            number_glyph_scale(0.07)
        );
        assert!(
            (number_glyph_scale(0.5) - 4.5).abs() < 1e-6,
            "the declared max 0.5 is 4.5 blocks, got {}",
            number_glyph_scale(0.5)
        );
    }

    #[test]
    fn number_scale_grows_the_drawn_digit() {
        let extent = |cfg: LightConfig| -> f64 {
            plan_numbers(&[sample(14, 15)], cfg)
                .iter()
                .map(|l| (l.to[0] - l.from[0]).abs() + (l.to[2] - l.from[2]).abs())
                .sum()
        };
        let base = extent(LightConfig {
            numbers: true,
            ..LightConfig::default()
        });
        let big = extent(LightConfig {
            numbers: true,
            number_scale: NUMBER_SCALE_MAX,
            ..LightConfig::default()
        });
        assert!(
            big > base * 2.0,
            "a bigger spawn_number_scale must draw a bigger digit: {big} vs {base}"
        );
    }

    #[test]
    fn number_glyphs_do_not_follow_the_line_width() {
        // The jar's NumberOverlayRenderer draws the block-light string with
        // the Font and never reads render_spawnLineWidth (0 references in its
        // bytecode), so a number must look the same at any width setting; the
        // cross renderer is the one that follows it.
        let at = |width: f32| {
            plan_numbers(
                &[sample(14, 15)],
                LightConfig {
                    numbers: true,
                    line_width: width,
                    ..LightConfig::default()
                },
            )
        };
        let default = at(LINE_WIDTH_DEFAULT);
        let wide = at(64.0);
        assert!(!default.is_empty(), "a lit cell draws its digit");
        assert!(
            wide.iter().all(|l| l.width > 0.0),
            "the SDK refuses a non-positive width"
        );
        assert_eq!(
            wide, default,
            "spawn_line_width must not change the number renderer's glyphs"
        );
    }

    #[test]
    fn number_mode_uses_the_configured_safe_colour() {
        let cfg = parse_config("render_spawnSafeColor=0x0000FF\n");
        let light = LightConfig {
            numbers: true,
            safe_color: opaque(cfg.spawn_safe_color),
            ..LightConfig::default()
        };
        let got = plan_numbers(&[sample(14, 15)], light);
        assert!(
            !got.is_empty() && got.iter().all(|l| l.color == 0xFF00_00FF),
            "a lit cell in number mode must use the configured opaque blue, not the green default"
        );
    }

    // ---- slice 4: the config writer and the live reload (written red first) ----

    #[test]
    fn config_text_written_for_a_missing_file_holds_the_jar_defaults() {
        let text = config_text(&OverlayConfig::default());
        assert!(
            text.contains("render_spawnSafeColor=0x00FF00\n"),
            "a file the mod creates must carry the jar's own default green: {text}"
        );
        let round = parse_config(&text);
        assert_eq!(
            round,
            OverlayConfig::default(),
            "the written defaults must parse back to the defaults they document"
        );
    }

    #[test]
    fn config_text_round_trips_a_changed_value() {
        let cfg = parse_config("render_spawnSafeColor=0x0000FF\nchunkbounds.radius=2\n");
        let text = config_text(&cfg);
        assert!(
            text.contains("render_spawnSafeColor=0x0000FF\n"),
            "the writer must persist the configured colour: {text}"
        );
        assert_eq!(
            parse_config(&text).spawn_safe_color,
            0x0000_00FF,
            "a written file parses back to the same colour"
        );
        assert_eq!(
            parse_config(&text).edge_radius,
            2,
            "a written file parses back to the same radius"
        );
    }

    #[test]
    fn written_config_lists_every_read_key() {
        // A writer that omits a key would make the reader's value unreproducible
        // after one save. Every `key=value` the reader consumes must appear.
        let text = config_text(&OverlayConfig::default());
        for key in [
            "light.saveLevel",
            "light.uprange",
            "light.downrange",
            "light.hrange",
            "light.ignoreLayer",
            "light.ignoreSpawnList",
            "light.simpleCheck",
            "light.update_interval_frames",
            "rendersettings.spawn_numbers",
            "rendersettings.spawn_line_width",
            "rendersettings.spawn_number_scale",
            "render_spawnAlwaysColor",
            "render_spawnNightColor",
            "render_spawnSafeColor",
            "rendersettings.chunk_line_thick",
            "render_chunkEdgeColor",
            "render_chunkGridColor",
            "render_chunkMiddleColor",
            "chunkbounds.radius",
            "chunkbounds.middle",
        ] {
            assert!(
                text.contains(&format!("{key}=")),
                "the written file must name {key} so the reader can reproduce it"
            );
        }
    }

    #[test]
    fn reload_keeps_the_config_when_the_file_is_unchanged() {
        let seen = FileStamp {
            len: 64,
            modified_millis: 1_000,
        };
        assert_eq!(
            reload_decision(Some(seen), Some(seen)),
            Reload::Keep,
            "an identical stat is not a change: no re-read, no log line"
        );
    }

    #[test]
    fn reload_adopts_a_rewritten_file_without_a_relaunch() {
        let before = FileStamp {
            len: 64,
            modified_millis: 1_000,
        };
        let after = FileStamp {
            len: 68,
            modified_millis: 2_000,
        };
        assert_eq!(
            reload_decision(Some(before), Some(after)),
            Reload::Read,
            "a longer, newer file must be re-read on the next client tick"
        );
    }

    #[test]
    fn reload_adopts_a_same_length_rewrite_by_timestamp() {
        // The e2e rewrites `0x00FF00` as `0x0000FF`: both lines have the same
        // byte length, so length alone would miss the edit.
        let before = FileStamp {
            len: 32,
            modified_millis: 1_000,
        };
        let after = FileStamp {
            len: 32,
            modified_millis: 1_500,
        };
        assert_eq!(
            reload_decision(Some(before), Some(after)),
            Reload::Read,
            "a same-length rewrite is still a change: the timestamp must decide"
        );
    }

    #[test]
    fn reload_ignores_a_deleted_file() {
        let seen = FileStamp {
            len: 64,
            modified_millis: 1_000,
        };
        assert_eq!(
            reload_decision(Some(seen), None),
            Reload::Keep,
            "a deleted config keeps the last good values rather than resetting mid-game"
        );
    }

    #[test]
    fn reload_reads_a_file_that_appears_later() {
        let seen = FileStamp {
            len: 64,
            modified_millis: 1_000,
        };
        assert_eq!(
            reload_decision(None, Some(seen)),
            Reload::Read,
            "a file created after the first tick must be adopted"
        );
    }

    #[test]
    fn reload_is_paced_by_the_jars_update_interval() {
        // The jar polls on `light.update_interval_frames`; a per-tick stat would
        // hit the filesystem 20 times a second for a setting nobody changes.
        assert!(
            !should_stat(0, 10),
            "tick 0 of a 10-frame interval does not stat"
        );
        assert!(
            should_stat(10, 10),
            "the tenth tick stats once per interval"
        );
        assert!(
            should_stat(20, 10),
            "every whole interval after that stats again"
        );
        assert!(should_stat(5, 1), "an interval of 1 stats every tick");
    }

    // ---- slice 21: the scan's update cadence (written red first) ----

    #[test]
    fn scan_updates_every_interval_ticks() {
        // The jar (`LightOverlayHandler.onClientTick`):
        // `clientTickCounter % Math.max(1, light_UpdateIntervalFrames) == 0`.
        for tick in 1..10 {
            assert!(
                !scan_due(tick, 10, false, false),
                "tick {tick} is before the first whole interval"
            );
        }
        assert!(
            scan_due(10, 10, false, false),
            "the tenth tick is the first cadence update"
        );
        assert!(!scan_due(11, 10, false, false), "not every tick");
        assert!(
            scan_due(20, 10, false, false),
            "every whole interval after that"
        );
    }

    #[test]
    fn scan_interval_is_clamped_to_one() {
        // `Math.max(1, ...)`: 0 or a negative setting runs an update per tick.
        assert!(scan_due(1, 0, false, false), "an interval of 0 is one tick");
        assert!(scan_due(7, -4, false, false), "a negative interval too");
        assert!(
            !scan_due(0, 0, false, false),
            "no tick has run yet, so nothing is due"
        );
    }

    #[test]
    fn scan_updates_at_once_when_the_player_moved_or_turned() {
        // The jar updates on a block move or a yaw turn wider than 15 degrees,
        // whatever the interval says.
        assert!(scan_due(3, 20, true, false), "a block move forces it");
        assert!(scan_due(3, 20, false, true), "a wide turn forces it");
        assert!(
            !scan_due(3, 20, false, false),
            "neither, and the interval has not elapsed"
        );
    }

    #[test]
    fn yaw_turns_are_measured_against_the_jars_fifteen_degrees() {
        assert!(
            yaw_turned(f32::NAN, 90.0),
            "the first sighting has no last yaw (the jar's NaN check)"
        );
        assert!(
            !yaw_turned(90.0, 105.0),
            "exactly 15 degrees is not wider than 15"
        );
        assert!(yaw_turned(90.0, 105.5), "more than 15 degrees turns");
        assert!(yaw_turned(90.0, 70.0), "the turn is absolute, either way");
    }

    // ---- slice 5: the scan volume (written red first) ----

    fn cfg_with(hrange: i32, uprange: i32, downrange: i32) -> OverlayConfig {
        OverlayConfig {
            hrange,
            uprange,
            downrange,
            ..OverlayConfig::default()
        }
    }

    #[test]
    fn facing_follows_minecrafts_yaw_quadrants() {
        // Direction.fromYRot: 0 faces south (+Z), 90 west (-X), 180 north (-Z),
        // 270 east (+X); each quadrant is centred on those values.
        assert_eq!(facing_from_yaw(0.0), Facing::South);
        assert_eq!(facing_from_yaw(90.0), Facing::West);
        assert_eq!(facing_from_yaw(180.0), Facing::North);
        assert_eq!(facing_from_yaw(270.0), Facing::East);
        assert_eq!(facing_from_yaw(350.0), Facing::South, "wraps past 315");
        assert_eq!(facing_from_yaw(-90.0), Facing::East, "negative yaw wraps");
    }

    #[test]
    fn behind_the_player_is_clamped_to_five_when_looking_flat() {
        // LightScannerBase: hrange > 5 and |rotationVector.y| < 0.5 (pitch within
        // 30 degrees) -> the side BEHIND getDirection() is 5: facing south clamps
        // north, facing north clamps south, facing east clamps west, west clamps east.
        let flat = scan_volume(&cfg_with(16, 4, 16), Facing::South, 10.0);
        assert_eq!(flat.north, 5, "facing south clamps the north (behind) side");
        assert_eq!(flat.south, 16);
        assert_eq!((flat.east, flat.west), (16, 16));
        let north = scan_volume(&cfg_with(16, 4, 16), Facing::North, 0.0);
        assert_eq!(north.south, 5, "facing north clamps the south side");
        let east = scan_volume(&cfg_with(16, 4, 16), Facing::East, 0.0);
        assert_eq!(east.west, 5, "facing east clamps the west side");
        let west = scan_volume(&cfg_with(16, 4, 16), Facing::West, 0.0);
        assert_eq!(west.east, 5, "facing west clamps the east side");
    }

    #[test]
    fn no_clamp_when_looking_down_or_hrange_is_small() {
        // Looking steeply down (the light-room view) is not "roughly horizontal":
        // |rotationVector.y| >= 0.5, so every side keeps hrange.
        let down = scan_volume(&cfg_with(16, 4, 16), Facing::South, 60.0);
        assert_eq!(down.south, 16, "a steep view keeps the full range behind");
        let small = scan_volume(&cfg_with(5, 4, 16), Facing::South, 0.0);
        assert_eq!(
            small.south, 5,
            "hrange 5 is not clamped (the rule needs > 5)"
        );
    }

    #[test]
    fn scan_volume_reads_the_config_ranges() {
        let v = scan_volume(&cfg_with(9, 2, 3), Facing::South, 60.0);
        assert_eq!(
            v,
            ScanVolume {
                west: 9,
                east: 9,
                north: 9,
                south: 9,
                down: 3,
                up: 2,
            },
            "the three light.*range settings are the volume, per direction"
        );
        assert_eq!(v.cells(), 19 * 19 * 6);
    }

    #[test]
    fn volume_cells_multiplies_the_three_extents() {
        assert_eq!(
            ScanVolume {
                west: 4,
                east: 4,
                north: 4,
                south: 4,
                down: 0,
                up: 0,
            }
            .cells(),
            81,
            "one layer at hrange 4 is a 9x9 window"
        );
        assert_eq!(
            ScanVolume {
                west: 16,
                east: 16,
                north: 16,
                south: 16,
                down: 16,
                up: 4,
            }
            .cells(),
            22_869,
            "the jar's defaults are 33 x 21 x 33"
        );
    }

    #[test]
    fn offsets_cover_every_cell_once_nearest_first() {
        let v = ScanVolume {
            west: 1,
            east: 1,
            north: 1,
            south: 1,
            down: 1,
            up: 1,
        };
        let offs = v.offsets();
        assert_eq!(offs.len(), 27, "3 x 3 x 3");
        assert_eq!(offs[0], [0, 0, 0], "the origin is the nearest cell");
        let mut sorted = offs.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 27, "every cell exactly once");
        let dist = |o: &[i32; 3]| o[0] * o[0] + o[1] * o[1] + o[2] * o[2];
        assert!(
            offs.windows(2).all(|w| dist(&w[0]) <= dist(&w[1])),
            "nearest first, so a budgeted pass keeps the closest cells"
        );
    }

    #[test]
    fn a_frame_scans_at_most_its_budget() {
        let first = next_batch(0, 22_869, SCAN_CELLS_PER_FRAME);
        assert_eq!((first.start, first.end), (0, 512));
        assert_eq!(first.next, 512);
        assert!(!first.completes_pass);
        let last = next_batch(22_528, 22_869, 512);
        assert_eq!(
            (last.start, last.end),
            (22_528, 22_869),
            "the tail is short"
        );
        assert_eq!(last.next, 0, "a completed pass wraps to the start");
        assert!(last.completes_pass);
    }

    #[test]
    fn a_whole_default_volume_takes_forty_five_frames() {
        assert_eq!(pass_frames(22_869, SCAN_CELLS_PER_FRAME), 45);
        assert_eq!(pass_frames(81, SCAN_CELLS_PER_FRAME), 1);
        assert_eq!(
            pass_frames(0, SCAN_CELLS_PER_FRAME),
            1,
            "nothing is one frame"
        );
    }

    #[test]
    fn spawn_candidate_needs_an_empty_cell_over_non_empty_dry_ground() {
        assert!(
            spawn_candidate(true, false, false),
            "an empty cell over a solid, dry block can hold a spawn"
        );
        assert!(
            !spawn_candidate(true, true, false),
            "the jar rejects a cell whose block below is empty"
        );
        assert!(
            !spawn_candidate(true, false, true),
            "the jar rejects a cell whose block below holds a liquid, even when it is not empty"
        );
        assert!(
            !spawn_candidate(false, false, false),
            "a cell that is not an empty spawn holds no spawn"
        );
    }

    #[test]
    fn empty_spawn_needs_no_full_collision_and_no_liquid() {
        assert!(empty_spawn(false, false), "a clear, dry cell is empty");
        assert!(
            !empty_spawn(true, false),
            "a full cube is never an empty spawn, however liquid-free"
        );
        assert!(
            !empty_spawn(false, true),
            "a liquid cell is never an empty spawn, however clear its shape"
        );
        assert!(!empty_spawn(true, true));
    }

    #[test]
    fn on_ground_needs_the_surface_and_both_empty_cells() {
        assert!(on_ground(true, true, true));
        assert!(!on_ground(false, true, true), "no spawn surface below");
        assert!(!on_ground(true, false, true), "the feet cell is not empty");
        assert!(!on_ground(true, true, false), "the headroom is not empty");
    }

    #[test]
    fn light_lines_stop_at_the_cap() {
        // A whole-volume dark room would plan two lines per cell plus digit
        // lines; the cap keeps the nearest cells inside the draw capacity.
        let many: Vec<LightSample> = (0..MAX_LIGHT_LINES as i32)
            .map(|i| LightSample {
                x: i,
                y: 70,
                z: 0,
                block: 0,
                sky: 0,
            })
            .collect();
        let got = plan_light(&many, LightConfig::default());
        assert!(
            got.len() <= MAX_LIGHT_LINES,
            "planned {} lines, over the cap",
            got.len()
        );
    }

    // ---- slice 6: the remaining light-overlay vetoes (written red first) ----

    #[test]
    fn ignore_layer_skips_the_headroom_test() {
        assert!(headroom_ok(true, false), "a free headroom always passes");
        assert!(headroom_ok(true, true));
        assert!(
            headroom_ok(false, true),
            "light.ignoreLayer=true skips the solid-ceiling veto"
        );
        assert!(
            !headroom_ok(false, false),
            "by default a solid block above the cell vetoes it, as the jar's two-block test does"
        );
    }

    #[test]
    fn should_check_follows_the_jars_client_and_spawn_list_branches() {
        assert!(
            should_check(false, true, false),
            "the jar's client path answers true before it reads the setting"
        );
        assert!(
            should_check(true, false, false),
            "ignoreSpawnList=true skips the biome list on the server path"
        );
        assert!(
            should_check(false, false, true),
            "a biome with monster spawners is scanned"
        );
        assert!(
            !should_check(false, false, false),
            "a biome without monster spawners vetoes the column"
        );
    }

    #[test]
    fn monster_type_ids_keeps_every_monster_category_type_in_registry_order() {
        let entries = [
            ("minecraft:zombie", EntityCategory::Monster),
            ("minecraft:zombie_horse", EntityCategory::Monster),
            ("minecraft:camel_husk", EntityCategory::Monster),
            ("minecraft:zombie_nautilus", EntityCategory::Monster),
            ("minecraft:ender_dragon", EntityCategory::Monster),
            ("minecraft:cow", EntityCategory::Other),
            ("minecraft:item", EntityCategory::Unknown),
        ];
        assert_eq!(
            monster_type_ids(&entries),
            vec![
                "minecraft:zombie",
                "minecraft:zombie_horse",
                "minecraft:camel_husk",
                "minecraft:zombie_nautilus",
                "minecraft:ender_dragon",
            ],
            "the MONSTER category includes non-Enemy undead types and the dragon"
        );
    }

    #[test]
    fn monster_type_ids_empty_when_no_registered_type_is_a_monster() {
        let entries = [
            ("minecraft:cow", EntityCategory::Other),
            ("minecraft:item", EntityCategory::Unknown),
        ];
        assert!(monster_type_ids(&entries).is_empty(), "no MONSTER types");
    }

    #[test]
    fn simple_check_narrows_the_placement_gate_to_the_zombie() {
        assert!(
            placement_ok(true, true, false),
            "simpleCheck=true accepts on the zombie rule alone"
        );
        assert!(
            !placement_ok(true, false, true),
            "another monster passing does not rescue the simple zombie check"
        );
        assert!(
            placement_ok(false, false, true),
            "the full check accepts when any monster type passes"
        );
        assert!(!placement_ok(false, false, false), "no type passes");
    }

    // ---- slice 22: the spawn-list gate and the monster type list ----

    #[test]
    fn monster_entries_counts_only_the_monster_category() {
        assert_eq!(
            monster_entries(&[("monster", 2), ("creature", 5)]),
            2,
            "only the monster category is the jar's getMobs(MONSTER) list"
        );
        assert_eq!(
            monster_entries(&[("monster", 2), ("monster", 1)]),
            3,
            "every monster group's entries add up"
        );
        assert_eq!(monster_entries(&[("creature", 9)]), 0, "no monster group");
        assert_eq!(monster_entries(&[]), 0, "an empty table has no monsters");
    }

    #[test]
    fn biome_has_monsters_is_the_non_empty_monster_list() {
        assert!(biome_has_monsters(&[("monster", 1)]), "one monster entry");
        assert!(
            !biome_has_monsters(&[("monster", 0)]),
            "an empty monster group is the jar's isEmpty() case"
        );
        assert!(
            !biome_has_monsters(&[("creature", 9)]),
            "other categories are not the monster list"
        );
    }

    #[test]
    fn spawn_list_readback_names_every_gate_field() {
        assert_eq!(
            spawn_list_readback("minecraft:plains", 7, true),
            "biome=minecraft:plains monsters=7 shouldCheck=true",
            "the parsed line carries the biome, the monster count and the jar's answer"
        );
    }

    // ---- slice 7: the exact collision + liquid test (written red first) ----

    #[test]
    fn test_box_is_the_jars_inset_column() {
        assert_eq!(
            test_box([8, 51, 12]),
            [8.3, 51.0, 12.3, 8.7, 52.0, 12.7],
            "TEST_BB is AABB(0.3, 0, 0.3, 0.7, 1, 0.7) moved to the cell"
        );
    }

    #[test]
    fn headroom_box_is_the_same_box_one_block_up() {
        assert_eq!(
            headroom_box([8, 51, 12]),
            [8.3, 52.0, 12.3, 8.7, 53.0, 12.7],
            "the headroom copy is TEST_BB one block up, as the second collision test reads it"
        );
    }

    #[test]
    fn full_block_is_the_whole_cube_of_the_union_bounds() {
        assert!(is_full_block(&[[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]));
        assert!(
            is_full_block(&[
                [0.0, 0.0, 0.0, 1.0, 0.5, 1.0],
                [0.0, 0.5, 0.0, 1.0, 1.0, 1.0],
            ]),
            "a shape made of two halves still fills the cube"
        );
        assert!(
            !is_full_block(&[[0.0, 0.0, 0.0, 1.0, 0.125, 1.0]]),
            "a snow layer's low shape is not a full block"
        );
        assert!(
            !is_full_block(&[]),
            "no collision shape is not a full block"
        );
    }

    #[test]
    fn air_names_are_the_three_air_blocks() {
        assert!(is_air_name("minecraft:air"));
        assert!(is_air_name("minecraft:cave_air"));
        assert!(is_air_name("minecraft:void_air"));
        assert!(
            !is_air_name("minecraft:water[level=0]"),
            "water is not empty, however replaceable it is"
        );
        assert!(!is_air_name(
            "minecraft:oak_slab[type=bottom,waterlogged=true]"
        ));
    }

    #[test]
    fn liquid_box_reads_both_floored_endpoints() {
        // containsAnyLiquid floors both endpoints inclusively: a y .. y+1 box
        // reads the cell at y AND the cell at y+1.
        assert!(liquid_in_box(true, false), "a liquid at the lower cell");
        assert!(
            liquid_in_box(false, true),
            "a liquid at the upper floored endpoint counts too"
        );
        assert!(!liquid_in_box(false, false));
    }

    #[test]
    fn check_collision_rejects_a_full_cell() {
        let facts = CollisionFacts {
            cell_full: true,
            cell_empty: true,
            ..CollisionFacts::default()
        };
        assert_eq!(
            check_collision(facts, true),
            CollisionVerdict::VetoCollision,
            "a full-block cell is refused before any ignoreLayer branch"
        );
    }

    #[test]
    fn check_collision_rejects_a_full_headroom_unless_ignored() {
        let facts = CollisionFacts {
            above_full: true,
            cell_empty: true,
            above_empty: true,
            ..CollisionFacts::default()
        };
        assert_eq!(
            check_collision(facts, false),
            CollisionVerdict::VetoCollision,
            "a full block above the cell vetoes the spawn"
        );
        assert_eq!(
            check_collision(facts, true),
            CollisionVerdict::Pass,
            "light.ignoreLayer skips that headroom veto"
        );
    }

    #[test]
    fn check_collision_passes_an_empty_cell_with_free_headroom() {
        let facts = CollisionFacts {
            cell_empty: true,
            above_empty: true,
            ..CollisionFacts::default()
        };
        assert_eq!(check_collision(facts, false), CollisionVerdict::Pass);
    }

    #[test]
    fn check_collision_vetoes_liquid_in_the_feet_box() {
        let dry = CollisionFacts::default();
        assert_eq!(check_collision(dry, false), CollisionVerdict::Pass);
        let wet = CollisionFacts {
            box_liquid: true,
            ..dry
        };
        assert_eq!(
            check_collision(wet, false),
            CollisionVerdict::VetoLiquid,
            "a liquid in TEST_BB refuses the cell, as containsAnyLiquid(box) does"
        );
    }

    #[test]
    fn check_collision_vetoes_liquid_in_the_headroom_box() {
        let facts = CollisionFacts {
            headroom_liquid: true,
            ..CollisionFacts::default()
        };
        assert_eq!(
            check_collision(facts, false),
            CollisionVerdict::VetoLiquid,
            "the one-block-up copy is liquid-tested too"
        );
    }

    #[test]
    fn check_collision_vetoes_a_shape_in_each_box() {
        let feet = CollisionFacts {
            box_collides: true,
            ..CollisionFacts::default()
        };
        assert_eq!(
            check_collision(feet, false),
            CollisionVerdict::VetoCollision
        );
        let head = CollisionFacts {
            headroom_collides: true,
            ..CollisionFacts::default()
        };
        assert_eq!(
            check_collision(head, false),
            CollisionVerdict::VetoCollision
        );
    }

    // ---- slice 8: the below-block tests of getSpawnModeAt (written red first) ----

    #[test]
    fn below_box_cells_are_the_inclusive_floored_corners() {
        let cells = below_box_cells([8, 51, 12]);
        let mut set = cells.to_vec();
        set.sort_unstable();
        set.dedup();
        assert_eq!(set.len(), 8, "the unit box reads eight distinct cells");
        assert_eq!(
            set,
            vec![
                [8, 50, 12],
                [8, 50, 13],
                [8, 51, 12],
                [8, 51, 13],
                [9, 50, 12],
                [9, 50, 13],
                [9, 51, 12],
                [9, 51, 13],
            ],
            "x..=x+1, y-1..=y, z..=z+1: both floored endpoints are inclusive"
        );
    }

    #[test]
    fn below_box_liquid_reads_the_cells_beyond_the_below_block() {
        // The cell's own layer and the +x/+z neighbours are inside the box
        // vanilla iterates, so a fluid there vetoes exactly as one directly
        // under the cell does.
        let wet_far_corner = |p: [i32; 3]| p == [9, 51, 13];
        assert!(
            below_box_cells([8, 51, 12]).into_iter().any(wet_far_corner),
            "a fluid in the far upper corner of the below box counts"
        );
        let dry = |_: [i32; 3]| false;
        assert!(
            !below_box_cells([8, 51, 12]).into_iter().any(dry),
            "no fluid anywhere in the box is no liquid"
        );
    }

    // ---- slice 9: the early Safe return of getSpawnModeAt (written red first) ----

    #[test]
    fn early_mode_is_safe_at_or_above_save_level() {
        assert_eq!(
            early_mode(1, 1),
            Some(SpawnMode::Safe),
            "block light at saveLevel is Safe: the jar tests >= before its vetoes"
        );
        assert_eq!(
            early_mode(15, 1),
            Some(SpawnMode::Safe),
            "any brighter cell is Safe too"
        );
        assert_eq!(
            early_mode(0, 1),
            None,
            "below saveLevel the below tests, checkCollision and the placement gate still run"
        );
        assert_eq!(early_mode(7, 8), None);
        assert_eq!(
            early_mode(8, 8),
            Some(SpawnMode::Safe),
            "equality is Safe, the jar's comparison is >="
        );
    }

    // ---- slice 16: the config screen model (written red first) ----

    fn screen() -> ConfigScreen {
        ConfigScreen::open(parse_config("chunkbounds.middle=true\nlight.hrange=4\n"))
    }

    #[test]
    fn the_config_screen_lists_the_three_ported_jar_categories() {
        let ids: Vec<&str> = CATEGORIES.iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            ["lightoverlay", "chunkbounds", "rendersettings"],
            "the jar's categories minus the two JEI-only ones"
        );
        let titles: Vec<&str> = CATEGORIES.iter().map(|c| c.title).collect();
        assert_eq!(
            titles,
            ["Light Overlay", "Chunk Boundaries", "Render Settings"]
        );
    }

    #[test]
    fn the_config_screen_title_is_the_jars() {
        let s = ConfigScreen::open(OverlayConfig::default());
        assert_eq!(s.title(), SCREEN_TITLE);
        assert_eq!(SCREEN_TITLE, "More Overlays Updated Settings");
    }

    #[test]
    fn the_category_buttons_walk_all_three_and_wrap() {
        let mut s = screen();
        assert_eq!(s.category().id, "lightoverlay");
        s.next_category();
        assert_eq!(s.category().id, "chunkbounds");
        s.next_category();
        assert_eq!(s.category().id, "rendersettings");
        s.next_category();
        assert_eq!(s.category().id, "lightoverlay", "next wraps");
        s.prev_category();
        assert_eq!(s.category().id, "rendersettings", "prev wraps");
    }

    #[test]
    fn every_row_round_trips_through_its_text() {
        for category in &CATEGORIES {
            for row in category.rows {
                let mut s = ConfigScreen::open(OverlayConfig::default());
                let before = s.value_text(row.key);
                assert!(!before.is_empty(), "{} has a readable value", row.key);
                assert!(
                    s.set_text(row.key, &before),
                    "{} accepts its own value",
                    row.key
                );
                assert_eq!(s.value_text(row.key), before, "{} round-trips", row.key);
            }
        }
    }

    #[test]
    fn a_boolean_row_toggles_between_its_two_values() {
        let mut s = screen();
        assert_eq!(s.value_text("chunkbounds.middle"), "true");
        assert!(s.toggle("chunkbounds.middle"));
        assert_eq!(s.value_text("chunkbounds.middle"), "false");
        assert!(s.toggle("chunkbounds.middle"));
        assert_eq!(s.value_text("chunkbounds.middle"), "true");
    }

    #[test]
    fn toggling_changes_only_the_draft_not_the_baseline() {
        let mut s = screen();
        let before = config_text(s.baseline());
        assert!(s.toggle("chunkbounds.middle"));
        assert_eq!(
            config_text(s.baseline()),
            before,
            "the file's values are untouched by a toggle"
        );
        assert!(s.saveable(), "a changed draft is saveable");
        assert!(s.save_text().contains("chunkbounds.middle=false"));
        assert_ne!(s.save_text(), before);
    }

    #[test]
    fn save_makes_the_draft_the_new_baseline() {
        let mut s = screen();
        s.toggle("chunkbounds.middle");
        s.mark_saved();
        assert!(!s.saveable());
        assert!(!s.undoable());
        assert!(!s.baseline().show_middle);
    }

    #[test]
    fn undo_restores_the_baseline() {
        let mut s = screen();
        s.toggle("chunkbounds.middle");
        s.set_text("light.hrange", "9");
        s.undo();
        assert!(s.draft().show_middle);
        assert_eq!(s.draft().hrange, 4);
        assert!(!s.undoable());
    }

    #[test]
    fn reset_restores_the_jar_defaults() {
        let mut s = screen();
        s.set_text("light.hrange", "9");
        s.toggle("chunkbounds.middle");
        s.reset();
        assert_eq!(s.draft(), &OverlayConfig::default());
        assert!(s.undoable(), "reset is undoable back to the file");
    }

    #[test]
    fn an_unreadable_number_keeps_the_previous_value() {
        let mut s = screen();
        let before = s.value_text("light.hrange");
        assert!(!s.set_text("light.hrange", "not a number"));
        assert_eq!(s.value_text("light.hrange"), before);
    }

    #[test]
    fn a_number_clamps_to_the_jar_range() {
        let mut s = screen();
        s.set_text("light.saveLevel", "99");
        assert_eq!(s.draft().save_level, SAVE_LEVEL_MAX);
        s.set_text("light.saveLevel", "-5");
        assert_eq!(s.draft().save_level, SAVE_LEVEL_MIN);
        s.set_text("chunkbounds.radius", "99");
        assert_eq!(s.draft().edge_radius, RADIUS_MAX);
    }

    #[test]
    fn a_colour_row_reads_hex_and_decimal() {
        let mut s = screen();
        assert!(s.set_text("render_chunkEdgeColor", "0x0000FF"));
        assert_eq!(s.draft().chunk_edge_color, 0x0000FF);
        assert!(s.set_text("render_chunkEdgeColor", "#00FF00"));
        assert_eq!(s.draft().chunk_edge_color, 0x00FF00);
        assert!(s.set_text("render_chunkEdgeColor", "255"));
        assert_eq!(s.draft().chunk_edge_color, 255);
    }

    #[test]
    fn a_long_category_pages_and_the_page_clamps() {
        let mut s = screen();
        s.next_category();
        s.next_category();
        assert_eq!(s.category().id, "rendersettings");
        assert_eq!(s.visible().len(), PAGE_ROWS);
        assert_eq!(s.page_count(), 2);
        s.next_page();
        assert_eq!(s.visible().len(), 9 - PAGE_ROWS);
        s.next_page();
        assert_eq!(s.page(), 1, "next at the last page stays");
        s.prev_page();
        assert_eq!(s.page(), 0);
        s.next_page();
        s.next_category();
        assert_eq!(s.page(), 0, "a category change starts at its first page");
    }

    #[test]
    fn the_middle_row_is_the_boolean_of_the_chunk_bounds_page() {
        let row = CATEGORIES[1]
            .rows
            .iter()
            .find(|r| r.key == "chunkbounds.middle")
            .expect("the middle row");
        assert_eq!(row.label, "Show Mid Point");
        assert_eq!(row.kind, FieldKind::Bool);
    }

    // ---- slice 17: F7 toggles one flag, spawn_numbers picks the renderer ----

    #[test]
    fn light_overlay_is_off_until_the_key_enables_it() {
        assert_eq!(light_overlay(false, false), LightOverlay::Off);
        assert_eq!(
            light_overlay(false, true),
            LightOverlay::Off,
            "the renderer setting cannot turn the overlay on: only the key can"
        );
    }

    #[test]
    fn spawn_numbers_selects_the_renderer_not_the_key() {
        assert_eq!(
            light_overlay(true, false),
            LightOverlay::Cross,
            "spawn_numbers=false is the jar's CrossOverlayRenderer"
        );
        assert_eq!(
            light_overlay(true, true),
            LightOverlay::Number,
            "spawn_numbers=true is the jar's NumberOverlayRenderer, from the same key state"
        );
    }

    #[test]
    fn the_light_readout_names_each_state() {
        assert_eq!(LightOverlay::Off.as_str(), "OFF");
        assert_eq!(LightOverlay::Cross.as_str(), "CROSS");
        assert_eq!(LightOverlay::Number.as_str(), "NUMBER");
    }

    // ---- the action-bar messages the two key hooks announce ----

    #[test]
    fn the_chunk_action_bar_names_the_mode_the_jar_announces() {
        // javap of ChunkBoundsHandler.toggleMode: the concat recipe is
        // "\u0001Chunk Border Overlay: \u0001" with ChatFormatting.RED (its
        // toString is the legacy code) and RenderMode.name().
        assert_eq!(
            chunk_action_bar(RenderMode::Corners),
            "Chunk Border Overlay: CORNERS"
        );
        assert_eq!(
            chunk_action_bar(RenderMode::Grid),
            "Chunk Border Overlay: GRID"
        );
        assert_eq!(
            chunk_action_bar(RenderMode::Regions),
            "Chunk Border Overlay: REGIONS"
        );
        assert_eq!(
            chunk_action_bar(RenderMode::None),
            "Chunk Border Overlay: NONE",
            "the jar announces every toggle, including the return to NONE"
        );
    }

    #[test]
    fn the_light_action_bar_is_the_jars_enabled_or_disabled() {
        // javap of LightOverlayHandler.setEnabled: "Light Overlay Enabled" and
        // "Light Overlay Disabled", each with ChatFormatting.YELLOW.
        assert_eq!(light_action_bar(true), "Light Overlay Enabled");
        assert_eq!(light_action_bar(false), "Light Overlay Disabled");
    }

    // ---- slice 19: the number renderer's own cell set (written red first) ----

    #[test]
    fn top_face_is_sturdy_only_when_it_covers_the_whole_face() {
        let full = [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]];
        assert!(is_sturdy_top(&full), "a full cube is sturdy on top");
        let top_slab = [[0.0, 0.5, 0.0, 1.0, 1.0, 1.0]];
        assert!(is_sturdy_top(&top_slab), "a top slab reaches the face");
        let bottom_slab = [[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]];
        assert!(
            !is_sturdy_top(&bottom_slab),
            "a bottom slab stops at 0.5: its upper face is empty"
        );
        let halves = [
            [0.0, 0.0, 0.0, 0.5, 1.0, 1.0],
            [0.5, 0.0, 0.0, 1.0, 1.0, 1.0],
        ];
        assert!(is_sturdy_top(&halves), "two halves together cover it");
        let l_shape = [
            [0.0, 0.0, 0.0, 1.0, 1.0, 0.5],
            [0.0, 0.0, 0.5, 0.5, 1.0, 1.0],
        ];
        assert!(!is_sturdy_top(&l_shape), "full bounds but a missing corner");
        assert!(!is_sturdy_top(&[]), "no shape at all is not sturdy");
    }

    #[test]
    fn number_volume_is_the_unclamped_hrange_box() {
        let cfg = OverlayConfig {
            hrange: 6,
            uprange: 4,
            downrange: 16,
            ..OverlayConfig::default()
        };
        let own = number_volume(&cfg);
        let want = ScanVolume {
            west: 6,
            east: 6,
            north: 6,
            south: 6,
            down: 16,
            up: 4,
        };
        assert_eq!(own, want, "the number renderer reads hrange on every side");
        assert_eq!(own.cells(), 13 * 13 * 21);
        // The light scanner clamps the side behind a flat view to five; the
        // number renderer never reads the facing and is not clamped.
        let clamped = scan_volume(&cfg, Facing::South, 0.0);
        assert_eq!(clamped.north, 5);
        assert_eq!(clamped.cells(), 13 * 12 * 21);
        assert_ne!(own, clamped);
    }

    #[test]
    fn number_cell_follows_the_number_renderers_own_tests() {
        assert!(number_cell(true, false, 14, false), "a lit non-full cell");
        assert!(
            number_cell(true, false, 0, true),
            "a cached dark cell draws 0"
        );
        assert!(!number_cell(true, false, 0, false), "a dark uncached cell");
        assert!(!number_cell(false, false, 14, false), "no sturdy below");
        assert!(!number_cell(true, true, 14, false), "a full cell");
    }

    #[test]
    fn number_planner_draws_a_cached_dark_cells_zero() {
        let got = plan_numbers(&[sample(0, 0)], LightConfig::default());
        assert!(!got.is_empty(), "the jar draws a cached cell's 0");
        assert!(
            got.iter().all(|l| l.color == SPAWN_ALWAYS_COLOR),
            "0 with sky 0 is the always-spawn red"
        );
    }

    #[test]
    fn number_planner_draws_the_digit_in_the_spawn_colour() {
        let safe = plan_numbers(&[sample(14, 0)], LightConfig::default());
        assert!(!safe.is_empty(), "a lit cell draws its digit");
        assert!(
            safe.iter().all(|l| l.color == SPAWN_SAFE_COLOR),
            "block 14 >= saveLevel 1 is the safe green"
        );
        let night = plan_numbers(&[sample(0, 15)], LightConfig::default());
        assert!(
            night.iter().all(|l| l.color == SPAWN_NIGHT_COLOR),
            "block 0 under sky 15 is the night yellow"
        );
    }

    #[test]
    fn cross_planner_draws_no_number_for_a_lit_cell() {
        // The number renderer is its own planner: the cross planner has no
        // number branch, so a lit cell plans nothing there.
        let cfg = LightConfig {
            numbers: true,
            ..LightConfig::default()
        };
        assert!(
            plan_light(&[sample(14, 15)], cfg).is_empty(),
            "a Safe cell plans no cross, and plan_light draws no digit"
        );
    }

    // ---- slice 23: the pause gate (written red first) ----

    #[test]
    fn the_pause_screen_test_is_the_jars_not_the_applied_pause_state() {
        // `LightOverlayHandler.onClientTick` skips its update when
        // `client.screen != null && client.screen.isPauseScreen()`. At 26.3
        // `Screen.isPauseScreen` is true by default; the pin's own table
        // (`horizon-client/src/game/interface/screens.rs`) lists the false
        // overrides: AbstractContainerScreen (creative and inventory),
        // ChatScreen, DeathScreen, GameModeSwitcherScreen,
        // SocialInteractionsScreen, LecternScreen and WinScreen (`!poem`,
        // handled by the game), plus Horizon's own over-the-world screens.
        for id in [
            "creative",
            "inventory",
            "chat",
            "dead",
            "game_mode_switcher",
            "social",
            "playing",
            "emote_wheel",
            "mod",
            "studio",
            "win",
        ] {
            assert!(!is_pause_screen(Some(id)), "{id} is not a pause");
        }
        // Every other screen inherits Screen's true default.
        for id in [
            "paused",
            "options",
            "stats",
            "advancements",
            "world_options",
            "friends",
            "server_links",
            "confirm_link",
            "dialog_warning",
            "demo_intro",
            "command_block",
            "block_editor",
            "debug_options",
            "hud_editor",
        ] {
            assert!(is_pause_screen(Some(id)), "{id} inherits Screen's true");
        }
    }

    #[test]
    fn no_screen_is_not_a_pause_screen() {
        // The jar's `screen == null` branch keeps scanning.
        assert!(!is_pause_screen(None), "no screen open is not a pause");
    }

    #[test]
    fn an_unknown_screen_id_takes_the_jars_default_of_pausing() {
        // The class default is true: a screen this port has never heard of
        // must pause the scan, not let it run behind an unknown pause screen.
        assert!(is_pause_screen(Some("some_future_screen")));
    }

    // ---- slice 24: the pause gate's tick counter (written red first) ----

    #[test]
    fn the_tick_counter_freezes_while_a_pause_screen_is_open() {
        // `LightOverlayHandler.onClientTick` increments `clientTickCounter`
        // only after its `screen != null && screen.isPauseScreen()` return, so
        // the pause menu freezes the counter and the creative inventory (a
        // non-pausing container screen) does not.
        assert!(
            !tick_counter_advances(true, Some("paused")),
            "the pause menu freezes the counter"
        );
        assert!(
            !tick_counter_advances(true, Some("some_future_screen")),
            "an unknown screen takes the jar's pausing default"
        );
        assert!(
            tick_counter_advances(true, Some("creative")),
            "the creative inventory is not a pause screen"
        );
        assert!(
            tick_counter_advances(true, None),
            "no screen open does not stop the counter"
        );
    }

    #[test]
    fn a_disabled_overlay_does_not_advance_the_tick_counter() {
        // The jar's `enabled` check comes before its screen check.
        assert!(!tick_counter_advances(false, None));
        assert!(!tick_counter_advances(false, Some("creative")));
    }

    #[test]
    fn the_pause_readback_carries_the_tick_counter() {
        assert_eq!(
            pause_readback(Some("paused"), true, 42),
            "moreoverlays: light pause screen=paused paused=true ticks=42"
        );
        assert_eq!(
            pause_readback(None, false, 7),
            "moreoverlays: light pause screen=none paused=false ticks=7"
        );
    }

    // ---- slice 25: the number renderer's box origin (written red first) ----

    #[test]
    fn number_box_origin_is_the_floored_feet_cell() {
        // `NumberOverlayRenderer` centres its box on `player.blockPosition()`
        // (javap offsets 121-126), the floor of the FEET position. On a bottom
        // slab the feet are at y = 51.5 and the eye at 53.12 (eye height
        // 1.62), so the eye's own cell minus one reads 52 while the feet cell
        // is 51.
        assert_eq!(feet_block_position([8.5, 53.12, 8.5], 1.62), [8, 51, 8]);
        let eye_cell = [
            8.5f64.floor() as i32,
            53.12f64.floor() as i32 - 1,
            8.5f64.floor() as i32,
        ];
        assert_eq!(
            eye_cell,
            [8, 52, 8],
            "the camera-derived cell is one higher"
        );
    }

    #[test]
    fn number_box_origin_floors_negative_coordinates() {
        // `BlockPos.containing` is `Mth.floor`, not a cast: -0.5 is block -1.
        assert_eq!(feet_block_position([-0.5, -0.1, 0.0], 0.0), [-1, -1, 0]);
    }

    // ---- slice 26: the light scanner's box origin (written red first) ----

    #[test]
    fn scan_origin_is_the_floored_feet_cell() {
        // `LightScannerBase.update` floors the player's feet position
        // (javap: `Player.getX/getY/getZ` then `Math.floor`), the same cell
        // `Player.blockPosition()` gives the number renderer. A player on a
        // bottom slab has the feet at y = 51.5 and the eye at 53.12, so the
        // old eye-derived cell is 52 while the feet cell is 51.
        assert_eq!(scan_origin([8.5, 53.12, 8.5], 1.62), [8, 51, 8]);
    }

    // ---- slice 28: the placement gate's entity dimensions (written red first) ----

    /// Compare spawn boxes at the game's own f32 precision: the registered
    /// dimensions are floats widened to f64, so 0.6 is not exactly 3/5.
    fn close_box(got: [f64; 6], want: [f64; 6], what: &str) {
        for i in 0..6 {
            assert!(
                (got[i] - want[i]).abs() < 1e-5,
                "{what}: coordinate {i} is {} not {} (box {got:?})",
                got[i],
                want[i]
            );
        }
    }

    #[test]
    fn spawn_box_is_the_types_spawn_aabb() {
        // `EntityType.getSpawnAABB`: centred on the cell, half the width on
        // x/z and the full height up from the cell's floor.
        let zombie = SpawnDims {
            width: 0.6,
            height: 1.95,
        };
        close_box(
            spawn_box([4, 51, 4], zombie, 1.0),
            [4.2, 51.0, 4.2, 4.8, 52.95, 4.8],
            "the zombie's 0.6 x 1.95 box at the cell's centre",
        );
        let cow = SpawnDims {
            width: 0.9,
            height: 1.4,
        };
        close_box(
            spawn_box([4, 51, 4], cow, 1.0),
            [4.05, 51.0, 4.05, 4.95, 52.4, 4.95],
            "the cow's 0.9 x 1.4 box",
        );
        // The slime's scale widens x/z by half of 4x and lifts y by 4x.
        let slime = SpawnDims {
            width: 0.52,
            height: 0.52,
        };
        close_box(
            spawn_box([4, 51, 4], slime, 4.0),
            [3.46, 51.0, 3.46, 5.54, 53.08, 5.54],
            "a slime's scaled box",
        );
    }

    #[test]
    fn coord_text_keeps_three_decimals_at_most() {
        assert_eq!(coord_text(51.0), "51");
        assert_eq!(coord_text(3.7), "3.7");
        assert_eq!(coord_text(52.95), "52.95");
        // The f32 widening of 0.6 is not exactly 0.3; the readback rounds it.
        assert_eq!(coord_text(4.199999988079071), "4.2");
        assert_eq!(coord_text(52.950000047683716), "52.95");
    }

    #[test]
    fn spawn_dimensions_scale_names_the_vanilla_scales() {
        assert_eq!(spawn_dimensions_scale("minecraft:slime"), 4.0);
        assert_eq!(spawn_dimensions_scale("minecraft:magma_cube"), 4.0);
        assert_eq!(spawn_dimensions_scale("minecraft:sulfur_cube"), 2.0);
        assert_eq!(spawn_dimensions_scale("minecraft:cow"), 1.0);
        assert_eq!(
            spawn_dimensions_scale("slime"),
            4.0,
            "a bare path is in minecraft"
        );
        assert_eq!(
            spawn_dimensions_scale("modded:slime"),
            1.0,
            "another namespace's slime is not vanilla's"
        );
    }

    #[test]
    fn smallest_first_orders_by_height_then_width() {
        let zombie = SpawnDims {
            width: 0.6,
            height: 1.95,
        };
        let cow = SpawnDims {
            width: 0.9,
            height: 1.3,
        };
        let silverfish = SpawnDims {
            width: 0.4,
            height: 0.3,
        };
        let rows = vec![("zombie", zombie), ("cow", cow), ("silverfish", silverfish)];
        let ids: Vec<&str> = sorted_by_box(rows).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, ["silverfish", "cow", "zombie"]);
    }

    #[test]
    fn simple_check_tries_the_zombie_alone() {
        let monsters = vec!["minecraft:cow".to_owned(), "minecraft:zombie".to_owned()];
        assert_eq!(candidate_ids(true, &monsters), ["minecraft:zombie"]);
        assert_eq!(candidate_ids(false, &monsters), monsters);
    }

    #[test]
    fn dims_readback_names_every_field() {
        let line = dims_readback("minecraft:cow", 0.9, 1.4, 1.3);
        assert_eq!(
            line,
            "dims minecraft:cow width=0.9 height=1.4 eye_height=1.3"
        );
    }

    #[test]
    fn placement_readback_names_the_box_and_fit() {
        let line = placement_readback(
            "minecraft:zombie",
            [4, 51, 4],
            [3.7, 51.0, 3.7, 4.3, 52.95, 4.3],
            true,
            true,
            false,
            false,
            true,
            false,
        );
        assert_eq!(
            line,
            "placement minecraft:zombie pos=4,51,4 box=3.7,51,3.7,4.3,52.95,4.3 validSpawn=true emptyCell=true emptyAbove=false cellLiquid=false aboveLiquid=true fits=false"
        );
    }
}
