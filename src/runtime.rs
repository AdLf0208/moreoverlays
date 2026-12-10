//! Pure chunk-boundary overlay rules, translated from the cached jar's own
//! `ChunkBoundsHandler`, its `RenderMode` enum and `ChunkConfig.class` constants.
//!
//! Nothing here names a `mod_api` type or touches the game: the glue in
//! `support.rs` turns the plain [`Line`]s into SDK world lines. That is what
//! lets this file be unit-tested with `cargo test` alone.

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

/// The three chunk-boundary settings this slice carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkConfig {
    /// `chunkbounds.radius`: chunks of grid around the current one.
    pub edge_radius: i32,
    /// `chunkbounds.middle`: draw the current chunk's middle cross.
    pub show_middle: bool,
    /// `rendersettings.chunk_line_thick`: thicker lines.
    pub thick: bool,
}

impl Default for ChunkConfig {
    fn default() -> Self {
        Self {
            edge_radius: EDGE_RADIUS_DEFAULT,
            show_middle: SHOW_MIDDLE_DEFAULT,
            thick: THICK_DEFAULT,
        }
    }
}

/// Plan the world lines for one frame.
///
/// `camera` is the eye position in blocks; `extent` bounds how far from the
/// camera any endpoint may be. The returned lines are all on one horizontal
/// plane just under the player's feet, so the glue can draw them with the
/// world's depth test disabled and see the whole grid.
pub fn plan_lines(mode: RenderMode, camera: [f64; 3], cfg: ChunkConfig, extent: f64) -> Vec<Line> {
    if mode == RenderMode::None {
        return Vec::new();
    }

    // One plane just below the player's eyes. The glue draws with depth
    // disabled, so the plane's exact height is a rendering detail, not gameplay.
    let y = camera[1] - 1.5;
    let width = if cfg.thick { 4.0 } else { 2.0 };
    let [ex, _, ez] = camera;
    let (xmin, xmax) = (ex - extent, ex + extent);
    let (zmin, zmax) = (ez - extent, ez + extent);
    let cx = (ex / CHUNK_SIZE as f64).floor() as i32;
    let cz = (ez / CHUNK_SIZE as f64).floor() as i32;

    let mut out = Vec::new();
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
                        color: EDGE_COLOR,
                        width,
                    });
                    out.push(Line {
                        from: [x, y, z],
                        to: [x, y, z + sz * leg],
                        color: EDGE_COLOR,
                        width,
                    });
                }
            }
        }
        RenderMode::Grid => {
            // `chunkbounds.radius`: grid lines for chunk boundaries from
            // `cx-radius ..= cx+radius+1`; the current chunk's two edges are
            // red, the neighbours' are green (`renderEdge` vs `renderGrid`).
            let r = cfg.edge_radius.max(0);
            for k in (cx - r)..=(cx + r + 1) {
                let x = (k * CHUNK_SIZE) as f64;
                if x < xmin || x > xmax {
                    continue;
                }
                let color = if k == cx || k == cx + 1 {
                    EDGE_COLOR
                } else {
                    GRID_COLOR
                };
                out.push(Line {
                    from: [x, y, zmin],
                    to: [x, y, zmax],
                    color,
                    width,
                });
            }
            for k in (cz - r)..=(cz + r + 1) {
                let z = (k * CHUNK_SIZE) as f64;
                if z < zmin || z > zmax {
                    continue;
                }
                let color = if k == cz || k == cz + 1 {
                    EDGE_COLOR
                } else {
                    GRID_COLOR
                };
                out.push(Line {
                    from: [xmin, y, z],
                    to: [xmax, y, z],
                    color,
                    width,
                });
            }
            if cfg.show_middle {
                let mx = (cx * CHUNK_SIZE + CHUNK_SIZE / 2) as f64;
                let mz = (cz * CHUNK_SIZE + CHUNK_SIZE / 2) as f64;
                out.push(Line {
                    from: [mx, y, zmin],
                    to: [mx, y, zmax],
                    color: MIDDLE_COLOR,
                    width,
                });
                out.push(Line {
                    from: [xmin, y, mz],
                    to: [xmax, y, mz],
                    color: MIDDLE_COLOR,
                    width,
                });
            }
        }
        RenderMode::Regions => {
            // `ChunkBoundsHandler.REGION_SIZEX/Z`: 512-block region borders,
            // drawn in the edge colour, with nothing else in this mode.
            let rx = (ex / REGION_SIZE as f64).floor() as i32;
            let rz = (ez / REGION_SIZE as f64).floor() as i32;
            for k in (rx - 1)..=(rx + 1) {
                let x = (k * REGION_SIZE) as f64;
                if x >= xmin && x <= xmax {
                    out.push(Line {
                        from: [x, y, zmin],
                        to: [x, y, zmax],
                        color: EDGE_COLOR,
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
                        color: EDGE_COLOR,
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

/// The jar's light-overlay defaults, read from `Config.class` bytecode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightConfig {
    /// `light.saveLevel` = 1: the first light level where no mob can spawn.
    pub save_level: i32,
    /// `rendersettings.spawn_numbers` = false: draw crosses, not numbers.
    pub numbers: bool,
    /// `rendersettings.spawn_line_width` = 2.0.
    pub line_width: i32,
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
            line_width: 2,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    pub spawn_line_width: i32,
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
            spawn_line_width: 2,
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

/// Parse the jar's `key=value` config stream into an [`OverlayConfig`], starting from
/// the jar defaults. An unknown key is ignored; a malformed value keeps the
/// default; a value outside its declared range clamps to the nearest bound.
/// Colour values accept `0xRRGGBB`, `#RRGGBB` or plain decimal, and are stored
/// as jar-side RGB (the glue adds the alpha when it makes a world line).
pub fn parse_config(text: &str) -> OverlayConfig {
    let mut cfg = OverlayConfig::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "light.saveLevel" => {
                if let Some(v) = parse_int(value) {
                    cfg.save_level = v.clamp(SAVE_LEVEL_MIN, SAVE_LEVEL_MAX);
                }
            }
            "light.uprange" => {
                if let Some(v) = parse_int(value) {
                    cfg.uprange = v.clamp(SCAN_RANGE_MIN, SCAN_RANGE_MAX);
                }
            }
            "light.downrange" => {
                if let Some(v) = parse_int(value) {
                    cfg.downrange = v.clamp(SCAN_RANGE_MIN, SCAN_RANGE_MAX);
                }
            }
            "light.hrange" => {
                if let Some(v) = parse_int(value) {
                    cfg.hrange = v.clamp(SCAN_RANGE_MIN, SCAN_RANGE_MAX);
                }
            }
            "light.ignoreLayer" => {
                if let Some(v) = parse_bool(value) {
                    cfg.ignore_layer = v;
                }
            }
            "light.ignoreSpawnList" => {
                if let Some(v) = parse_bool(value) {
                    cfg.ignore_spawn_list = v;
                }
            }
            "light.simpleCheck" => {
                if let Some(v) = parse_bool(value) {
                    cfg.simple_check = v;
                }
            }
            "light.update_interval_frames" => {
                if let Some(v) = parse_int(value) {
                    cfg.update_interval_frames = v.clamp(UPDATE_INTERVAL_MIN, UPDATE_INTERVAL_MAX);
                }
            }
            "rendersettings.spawn_numbers" => {
                if let Some(v) = parse_bool(value) {
                    cfg.spawn_numbers = v;
                }
            }
            "rendersettings.spawn_line_width" => {
                if let Some(v) = parse_int(value) {
                    cfg.spawn_line_width = v.clamp(1, 16);
                }
            }
            "render_spawnAlwaysColor" => {
                if let Some(v) = parse_color(value) {
                    cfg.spawn_always_color = v;
                }
            }
            "render_spawnNightColor" => {
                if let Some(v) = parse_color(value) {
                    cfg.spawn_night_color = v;
                }
            }
            "render_spawnSafeColor" => {
                if let Some(v) = parse_color(value) {
                    cfg.spawn_safe_color = v;
                }
            }
            "rendersettings.chunk_line_thick" => {
                if let Some(v) = parse_bool(value) {
                    cfg.chunk_line_thick = v;
                }
            }
            "render_chunkEdgeColor" => {
                if let Some(v) = parse_color(value) {
                    cfg.chunk_edge_color = v;
                }
            }
            "render_chunkGridColor" => {
                if let Some(v) = parse_color(value) {
                    cfg.chunk_grid_color = v;
                }
            }
            "render_chunkMiddleColor" => {
                if let Some(v) = parse_color(value) {
                    cfg.chunk_middle_color = v;
                }
            }
            "chunkbounds.radius" => {
                if let Some(v) = parse_int(value) {
                    cfg.edge_radius = v.clamp(RADIUS_MIN, RADIUS_MAX);
                }
            }
            "chunkbounds.middle" => {
                if let Some(v) = parse_bool(value) {
                    cfg.show_middle = v;
                }
            }
            _ => {}
        }
    }
    cfg
}

/// A signed integer, with any trailing whitespace/comment dropped.
fn parse_int(s: &str) -> Option<i32> {
    s.split_whitespace().next()?.parse().ok()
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

/// Plan the overlay geometry for the scanned cells. Cross mode draws a diagonal
/// cross per spawnable cell (mode 0 is deliberately skipped, as the jar's
/// `LightScannerBase` does); number mode draws the block-light number in the
/// mode's colour and skips fully dark cells.
pub fn plan_light(samples: &[LightSample], cfg: LightConfig) -> Vec<Line> {
    let mut out = Vec::new();
    let width = cfg.line_width.max(1) as f32;
    for s in samples {
        let mode = spawn_mode(s.block, s.sky, cfg.save_level);
        let color = mode_color_in(mode, &cfg);
        let cx = s.x as f64 + 0.5;
        let cz = s.z as f64 + 0.5;
        let cy = s.y as f64 + 0.06;
        if cfg.numbers {
            // The jar's NumberOverlayRenderer skips a cell whose block light
            // is 0; a lit cell gets its block-light value in the spawn colour.
            if s.block == 0 {
                continue;
            }
            let value = s.block.clamp(0, 15) as u8;
            let scale = 0.55;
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
        } else {
            if mode == SpawnMode::Safe {
                continue;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> [f64; 3] {
        // Player standing at the middle of chunk (0,0), eye 1.62 above the floor.
        [8.0, 71.62, 8.0]
    }

    fn lines(mode: RenderMode, cfg: ChunkConfig) -> Vec<Line> {
        plan_lines(mode, cam(), cfg, 40.0)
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
    fn grid_draws_current_chunk_edges_in_red() {
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        assert!(
            got.iter().any(|l| l.color == EDGE_COLOR),
            "the current chunk's four edges must be drawn in the jar's edge red"
        );
    }

    #[test]
    fn grid_draws_neighbour_boundaries_in_green() {
        let got = lines(RenderMode::Grid, ChunkConfig::default());
        assert!(
            got.iter().any(|l| l.color == GRID_COLOR),
            "radius=1 must include neighbouring chunk boundaries in the jar's grid green"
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
    fn radius_zero_suppresses_neighbour_green_lines() {
        let got = lines(
            RenderMode::Grid,
            ChunkConfig {
                edge_radius: 0,
                ..ChunkConfig::default()
            },
        );
        assert!(
            !got.iter().any(|l| l.color == GRID_COLOR),
            "radius=0 means the current chunk only, so no green neighbour grid"
        );
        assert!(
            got.iter().any(|l| l.color == EDGE_COLOR),
            "radius=0 still draws the current chunk's red edge"
        );
    }

    #[test]
    fn corners_draws_eight_short_red_legs() {
        let got = lines(RenderMode::Corners, ChunkConfig::default());
        assert_eq!(got.len(), 8, "four corners times two legs each");
        assert!(
            got.iter().all(|l| l.color == EDGE_COLOR),
            "corner legs use the jar's edge red"
        );
        assert!(
            got.iter().all(|l| {
                let dx = l.to[0] - l.from[0];
                let dz = l.to[2] - l.from[2];
                (dx.abs() <= 3.0 && dz.abs() < 1e-9) || (dz.abs() <= 3.0 && dx.abs() < 1e-9)
            }),
            "each corner leg is at most 3 blocks long and axis-aligned"
        );
    }

    #[test]
    fn regions_draws_red_lines_at_512_block_boundaries() {
        let got = lines(RenderMode::Regions, ChunkConfig::default());
        assert!(
            !got.is_empty(),
            "REGIONS must draw the region boundary at x=0/z=0"
        );
        assert!(
            got.iter().all(|l| l.color == EDGE_COLOR),
            "region boundaries use the jar's edge red"
        );
        assert!(
            got.iter().all(|l| [l.from, l.to]
                .iter()
                .all(|p| (p[0] - cam()[0]).abs() <= 40.0 && (p[2] - cam()[2]).abs() <= 40.0)),
            "region lines stay inside the requested extent (camera-relative)"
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
        let got = plan_light(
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

    #[test]
    fn number_mode_uses_the_configured_safe_colour() {
        let cfg = parse_config("render_spawnSafeColor=0x0000FF\n");
        let light = LightConfig {
            numbers: true,
            safe_color: opaque(cfg.spawn_safe_color),
            ..LightConfig::default()
        };
        let got = plan_light(&[sample(14, 15)], light);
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
        assert!(
            should_stat(5, 1),
            "an interval of 1 stats every tick"
        );
    }
}
