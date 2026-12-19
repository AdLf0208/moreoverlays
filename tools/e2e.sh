#!/usr/bin/env bash
# moreoverlays e2e — a fail-capable client oracle for the chunk-boundary overlay.
#
#   GAME=<launcher-built game> CTL=<ctl> RES=<prepared 26.3> tools/e2e.sh
#   CONTROL_GAME=<same Nightly without the package>   # the unmodded control
#   SELFTEST=1 tools/e2e.sh                            # inverts every assertion
#
# The mod's four modes are reached with the jar's own F9 key. Each mode's frame
# is captured with `ctl screenshot --offscreen` and parsed into red/green/yellow
# pixel counts over the world region only. The same scene on the unmodded game
# must show none of them, and the SELFTEST run must reject the real values.
set -uo pipefail

CLONE=${CLONE:-$PWD}
PORT=${PORT:-$CLONE}
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-7ec3f5b/horizon-ctl}
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
TMP=${E2E_TMP:-/tmp/opencode}
SOCK=${SOCK:-$TMP/moreoverlays-e2e.sock}
EVIDENCE=${EVIDENCE:-$CLONE/ports/_shared/evidence/moreoverlays-e2e}
SELFTEST=${SELFTEST:-0}

[ -n "$GAME" ] || { echo "GAME must name a launcher-built game carrying moreoverlays.hmod" >&2; exit 1; }
[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing game: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }
mkdir -p "$TMP" "$(dirname "$SOCK")" "$EVIDENCE"

SCRATCH=$(mktemp -d "$TMP/moreoverlays-home.XXXXXX")
HOME_DIR=$SCRATCH/home
mkdir -p "$HOME_DIR"
export HORIZON_HOME=$HOME_DIR
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1

ctl() { "$CTL" --socket "$SOCK" "$@"; }
KEYNAME=""
tap_f9() {
    local cand reply rc
    if [ -n "$KEYNAME" ]; then
        ctl key "$KEYNAME" tap >/dev/null 2>&1
        return $?
    fi
    # The jar binds F9 (GLFW 298); probe how this ctl spells function keys once,
    # then reuse the working spelling. A plain letter is the fallback.
    for cand in f9 F9 key.keyboard.f9 fkey9 g f3; do
        reply=$(ctl key "$cand" tap 2>&1); rc=$?
        echo "  key candidate '$cand': exit=$rc reply=$reply"
        if [ "$rc" -eq 0 ]; then KEYNAME=$cand; return 0; fi
    done
    return 1
}

tap_f7() {
    # This ctl spells function keys `key.keyboard.<f>`; F7 is GLFW 296 in the jar.
    ctl key key.keyboard.f7 tap >/dev/null 2>&1
}
fail() { echo "FAIL: $*" >&2; ctl logs --lines 200 >&2 2>/dev/null || true; exit 1; }
phase_fail() {
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: $*" >&2
        REJECTED=$((REJECTED + 1))
    else
        fail "$*"
    fi
}
expect_zero() { # label value
    if [ "$SELFTEST" = 1 ]; then
        [ "$2" -gt 0 ] || phase_fail "$1: expected overlay pixels in the inverted run, got $2"
    else
        [ "$2" -eq 0 ] || fail "$1: expected no overlay pixels, got $2"
    fi
}
expect_ge() { # label value minimum
    if [ "$SELFTEST" = 1 ]; then
        [ "$2" -lt "$3" ] || phase_fail "$1: expected the inverted (absent) pixels, got $2 >= $3"
    else
        [ "$2" -ge "$3" ] || fail "$1: expected at least $3 overlay pixels, got $2"
    fi
}

REJECTED=0
cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    rm -rf "$SCRATCH" || true
    echo "EXIT:$status"
}
trap cleanup EXIT

launch() { # game world [game_dir]
    local dir=${3:-$SCRATCH/game}
    rm -f "$SOCK"
    "$CTL" --socket "$SOCK" launch --game "$1" --world "$2" --seed 20261105 \
        --creative --offscreen --wait --game-dir "$dir" --resources "$RES" \
        >"$SCRATCH/launch.json" 2>&1 || { cat "$SCRATCH/launch.json" >&2; return 1; }
    echo "  launched $2: $(jq -c '{ok, screen, player: .player.position}' <"$SCRATCH/launch.json" 2>/dev/null)"
}

scene() {
    # A flat stone floor around the player: no natural red/green/yellow in the
    # sampled world region, so every coloured pixel must come from the overlay.
    ctl fill -24 69 -24 40 69 40 minecraft:stone >/dev/null || fail "cannot fill the test floor"
    ctl tp 8 70 8 >/dev/null || fail "cannot teleport to the test cell"
    # Horizon's pitch is positive downward (`look 90 10` in the ctl docs).
    ctl look 0 25 >/dev/null || fail "cannot aim down at the chunk grid"
    ctl wait 4 >/dev/null
    echo "  scene: $(ctl state | jq -c '{pos: .player.position, pitch}')"
}

capture() { # tag [box]
    local path="$EVIDENCE/$1.png"
    ctl screenshot "$path" >/dev/null 2>&1 || fail "cannot capture $1"
    [ -s "$path" ] || fail "empty screenshot $path"
    python3 "$PORT/tools/png_counts.py" "$path" "${2:-}"
}

check_mode() { # tag red_min green_min yellow_min
    local counts r g y
    counts=$(capture "$1")
    echo "  $1: $counts"
    r=$(jq -r .red <<<"$counts")
    g=$(jq -r .green <<<"$counts")
    y=$(jq -r .yellow <<<"$counts")
    case "$2" in
        0) expect_zero "$1 red" "$r" ;;
        *) expect_ge "$1 red" "$r" "$2" ;;
    esac
    case "$3" in
        0) expect_zero "$1 green" "$g" ;;
        *) expect_ge "$1 green" "$g" "$3" ;;
    esac
    case "$4" in
        0) expect_zero "$1 yellow" "$y" ;;
        *) expect_ge "$1 yellow" "$y" "$4" ;;
    esac
}

light_scene() {
    # A sealed 13x13 stone room directly BELOW the loaded chunk scene: the
    # chunks under the player are already loaded, so a teleport to x/z 8 is
    # safe (a far-away teleport is silently refused when its chunks are not).
    # Enclosing it drives BOTH stored light layers to 0 at the spawnable cells,
    # so an unlit cell is the jar's "spawns always" (red) case, not the
    # daytime "spawns at night" (yellow) case a surface cell would produce.
    # 17x17 so the whole radius-6 scan (x/z 2..14 around x/z 8) is interior,
    # even when the player's x drifts a little during the teleport.
    ctl fill 0 50 0 16 56 16 minecraft:air >/dev/null || fail "cannot carve the light room"
    ctl fill 0 50 0 16 50 16 minecraft:stone >/dev/null || fail "cannot fill light-room floor"
    ctl fill 0 51 0 0 55 16 minecraft:stone >/dev/null || fail "cannot fill light-room wall x=0"
    ctl fill 16 51 0 16 55 16 minecraft:stone >/dev/null || fail "cannot fill light-room wall x=16"
    ctl fill 0 51 0 16 55 0 minecraft:stone >/dev/null || fail "cannot fill light-room wall z=0"
    ctl fill 0 51 16 16 55 16 minecraft:stone >/dev/null || fail "cannot fill light-room wall z=16"
    ctl fill 0 56 0 16 56 16 minecraft:stone >/dev/null || fail "cannot fill light-room ceiling"
    ctl tp 8 51 8 >/dev/null || fail "cannot teleport into the light room"
    ctl look 0 60 >/dev/null || fail "cannot aim down at the light cells"
    ctl wait 4 >/dev/null
    echo "  light scene: $(ctl state | jq -c '{pos: .player.position, pitch}')"
}

check_light() { # tag red_min green_min
    local counts r g
    counts=$(capture "$1" light)
    echo "  $1: $counts"
    r=$(jq -r .red <<<"$counts")
    g=$(jq -r .green <<<"$counts")
    case "$2" in
        0) expect_zero "$1 red" "$r" ;;
        *) expect_ge "$1 red" "$r" "$2" ;;
    esac
    case "$3" in
        0) expect_zero "$1 green" "$g" ;;
        *) expect_ge "$1 green" "$g" "$3" ;;
    esac
}

light_phases() { # tag-prefix
    local p=$1
    # F7 press 1: crosses. The sealed, unlit room is "always spawn" everywhere,
    # so the jar's spawn_always_color red crosses must appear. The lit cells
    # (after the torch) are SAFE and get no cross at all.
    tap_f7
    ctl wait 20 >/dev/null
    check_light "${p}-cross-dark" 25 0
    # A flame-free light source in the ceiling: a torch's own rendered flame is
    # itself counted as red/yellow by the pixel classifier, which would make the
    # "no overlay pixels once lit" assertion measure the light source, not the mod.
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the light-room glowstone"
    # The scan is budgeted: wait out a whole pass (and more) before reading it,
    # or the frame still shows the previous, dark pass's crosses.
    ctl wait 120 >/dev/null
    check_light "${p}-cross-lit" 0 0
    # F7 press 2: numbers. A lit cell's green number is the artefact's
    # spawn_safe_color; a fully dark cell is skipped by the number renderer.
    tap_f7
    ctl wait 20 >/dev/null
    check_light "${p}-number-lit" 0 25
    GAME_LOG=${SOCK%.sock}.log
    LOG=$(cat "$GAME_LOG" 2>/dev/null || true)
    echo "  parsed light readback: $(grep -o 'Light Overlay: [A-Z]*' <<<"$LOG" | tail -1)"
    grep -q 'Light Overlay: NUMBER' <<<"$LOG" \
        || fail "the game log did not name the NUMBER light mode after two F7 taps"
}

scan_leg() { # tag game_dir
    # The scan volume is proved on the platform the light phases left behind:
    # a dark room (the ceiling light is removed) with one stone layer at the
    # feet, open only at the player's own column and one hole 5 blocks south.
    # Those are the only cells a mob could stand in, so the hole's cross can
    # appear only once hrange reaches 5 - a 0-to-1 differential on one cell.
    local tag=$1 dir=$2
    ctl setblock 8 56 8 minecraft:air >/dev/null || fail "cannot clear the ceiling light"
    # Aim flatter so the far hole is in frame (a 60-degree view is 43 degrees
    # off a 5-block hole; at 20 degrees the hole sits ~8 degrees above the view
    # axis, inside the sampled band). The 20-degree pitch is also the jar's
    # behind clamp case, read back in the logged volume.
    ctl look 0 20 >/dev/null || fail "cannot aim at the far hole"
    # Leave NUMBER mode: two F7 presses go NUMBER -> OFF -> CROSS.
    tap_f7
    tap_f7
    ctl fill 0 51 0 7 51 16 minecraft:stone >/dev/null || fail "cannot fill the platform west"
    ctl fill 9 51 0 16 51 16 minecraft:stone >/dev/null || fail "cannot fill the platform east"
    ctl fill 8 51 0 8 51 7 minecraft:stone >/dev/null || fail "cannot fill the platform north"
    ctl fill 8 51 9 8 51 16 minecraft:stone >/dev/null || fail "cannot fill the platform south"
    ctl setblock 8 51 13 minecraft:air >/dev/null || fail "cannot open the far hole"
    write_scan_config "$dir" 4 ""
    ctl wait 100 >/dev/null
    local c4 r4 c6 r6
    c4=$(capture "$tag-hrange4" light)
    echo "  $tag-hrange4: $c4"
    r4=$(jq -r .red <<<"$c4")
    expect_zero "$tag-hrange4 red" "$r4"
    check_scan_log 4 81
    # A same-length rewrite would still reload (the stamp's mtime decides), but
    # a longer file keeps the readback unambiguous.
    write_scan_config "$dir" 6 "# widened to six"
    ctl wait 100 >/dev/null
    c6=$(capture "$tag-hrange6" light)
    echo "  $tag-hrange6: $c6"
    r6=$(jq -r .red <<<"$c6")
    expect_ge "$tag-hrange6 red" "$r6" 25
    check_scan_log 6 156
}

write_scan_config() { # game_dir hrange [extra]
    local dir=$1 h=$2 extra=${3:-}
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "light.hrange=$h"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "rendersettings.spawn_numbers=false"
        [ -n "$extra" ] && echo "$extra"
    } >"$dir/config/moreoverlays/config.cfg"
}

check_scan_log() { # hrange cells
    local h=$1 cells=$2 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light scan [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed scan readback (hrange $h): ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "cells=$cells" <<<"$got"; then
            phase_fail "scan-hrange$h log (selftest): expected the volume to be absent, got $got"
        fi
    else
        grep -q "cells=$cells" <<<"$got" \
            || fail "scan-hrange$h log: expected cells=$cells, got ${got:-none}"
    fi
}

write_layer_config() { # game_dir ignore_layer
    local dir=$1 ig=$2
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=4"
        echo "light.ignoreLayer=$ig"
        echo "rendersettings.spawn_numbers=false"
    } >"$dir/config/moreoverlays/config.cfg"
}

check_layer_log() { # ignore_layer
    local want=$1 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light scan [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed layer readback (ignoreLayer $want): ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "ignoreLayer=$want" <<<"$got"; then
            phase_fail "layer-ignoreLayer$want log (selftest): expected the setting to be absent, got $got"
        fi
    else
        grep -q "ignoreLayer=$want" <<<"$got" \
            || fail "layer-ignoreLayer$want log: expected ignoreLayer=$want, got ${got:-none}"
    fi
}

layer_leg() { # tag game_dir
    # The sealed room's own spawnable layer is lit again (the ceiling
    # glowstone goes back), so every cell there is SAFE and draws nothing. A
    # one-block cavity is then carved under the room floor: solid ground below,
    # the solid floor directly above the spawnable layer, no light at all. The
    # jar's two-block test vetoes every cavity cell; light.ignoreLayer is the
    # only thing that can make it draw.
    local tag=$1 dir=$2
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot relight the layer room"
    ctl tp 8 51 8 >/dev/null || fail "cannot return to the layer cell"
    ctl look 0 60 >/dev/null || fail "cannot aim down at the cavity"
    ctl fill 3 49 3 13 49 13 minecraft:stone >/dev/null || fail "cannot wall the cavity"
    ctl fill 4 49 4 12 49 12 minecraft:air >/dev/null || fail "cannot carve the cavity"
    ctl fill 4 48 4 12 48 12 minecraft:stone >/dev/null || fail "cannot floor the cavity"
    ctl fill 0 48 0 16 48 16 minecraft:stone >/dev/null || fail "cannot seal the cavity floor"
    ctl wait 4 >/dev/null
    write_layer_config "$dir" false
    ctl wait 100 >/dev/null
    local off on
    off=$(capture "$tag-ignoreLayer-false" low)
    echo "  $tag-ignoreLayer-false: $off"
    check_layer_log false
    expect_zero "$tag-ignoreLayer-false red" "$(jq -r .red <<<"$off")"
    write_layer_config "$dir" true
    ctl wait 100 >/dev/null
    on=$(capture "$tag-ignoreLayer-true" low)
    echo "  $tag-ignoreLayer-true: $on"
    check_layer_log true
    expect_ge "$tag-ignoreLayer-true red" "$(jq -r .red <<<"$on")" 25
}

ensure_chunk_none() {
    # The pixel-exact legs count red crosses, so the chunk-boundary overlay
    # must be out of the way. The default branch cycles back to NONE; the
    # SELFTEST branch stops on REGIONS. The parsed mode line says where we are,
    # so tap until it reads NONE (four taps are a full cycle).
    local mode tries
    for tries in 1 2 3 4; do
        GAME_LOG=${SOCK%.sock}.log
        mode=$(grep -o 'Chunk Border Overlay: [A-Z]*' "$GAME_LOG" 2>/dev/null | tail -1 | awk '{print $NF}')
        if [ -z "$mode" ] || [ "$mode" = "NONE" ]; then
            return 0
        fi
        tap_f9
        ctl wait 2 >/dev/null
    done
}

write_collision_config() { # game_dir
    local dir=$1
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "rendersettings.spawn_numbers=false"
    } >"$dir/config/moreoverlays/config.cfg"
}

expect_ratio_below() { # label value total num den
    # value/total <= num/den in the default run; the SELFTEST run requires the
    # inverted reading and rejects the real one.
    if [ "$SELFTEST" = 1 ]; then
        if [ $(( $2 * $5 )) -le $(( $3 * $4 )) ]; then
            phase_fail "$1: expected the inverted ratio, got $2/$3 <= $4/$5"
        fi
    else
        [ $(( $2 * $5 )) -le $(( $3 * $4 )) ] || fail "$1: expected $2/$3 <= $4/$5"
    fi
}

check_veto_log() { # tag collide liquid
    local tag=$1 want_c=$2 want_l=$3 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light pass veto [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed veto readback ($tag): ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "collide=$want_c liquid=$want_l" <<<"$got"; then
            phase_fail "$tag veto log (selftest): expected the counters to be absent, got ${got:-none}"
        fi
    else
        grep -q "collide=$want_c liquid=$want_l" <<<"$got" \
            || fail "$tag veto log: expected collide=$want_c liquid=$want_l, got ${got:-none}"
    fi
}

check_below_log() { # below
    local want=$1 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light pass veto [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed below readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "below=$want" <<<"$got"; then
            phase_fail "belowLiquid log (selftest): expected the counter to be absent, got $got"
        fi
    else
        grep -q "below=$want" <<<"$got" \
            || fail "belowLiquid log: expected below=$want, got ${got:-none}"
    fi
}

collision_leg() { # tag game_dir
    # The exact checkCollision: TEST_BB (the 0.3..0.7 middle column, one block
    # tall) and its one-block-up copy must be collision- and liquid-free. One
    # stone layer at the feet has three openings: the player's own cell (under
    # the camera), a dry hole and its neighbour. Only those cells can hold a
    # spawn, so every cross counted comes from a hole, and the two holes are
    # symmetric about the view axis (so one cross each: two dry holes = 2x).
    local tag=$1 dir=$2
    ensure_chunk_none
    ctl setblock 8 56 8 minecraft:air >/dev/null || fail "cannot clear the light-room ceiling"
    ctl tp 8 51 8 >/dev/null || fail "cannot stand in the collision layer"
    # The platform is built around the standing player, never on their cell:
    # a fill over the player pushes them on top of the layer and moves the
    # whole scan one block up (measured: the field then covers every cell).
    # Read the settled feet layer back instead of assuming it.
    local fy
    fy=$(ctl state | jq -r '.player.position[1] | floor')
    echo "  collision scene: $(ctl state | jq -c '{pos: .player.position}')"
    [ "$fy" -ge 50 ] || fail "the collision layer settled below the room floor: $fy"
    ctl fill 0 "$fy" 0 7 "$fy" 16 minecraft:stone >/dev/null || fail "cannot fill the west half"
    ctl fill 9 "$fy" 0 16 "$fy" 16 minecraft:stone >/dev/null || fail "cannot fill the east half"
    ctl fill 8 "$fy" 0 8 "$fy" 7 minecraft:stone >/dev/null || fail "cannot fill the north strip"
    ctl fill 8 "$fy" 9 8 "$fy" 16 minecraft:stone >/dev/null || fail "cannot fill the south strip"
    ctl setblock 6 "$fy" 12 minecraft:air >/dev/null || fail "cannot open the first hole"
    ctl setblock 10 "$fy" 12 minecraft:air >/dev/null || fail "cannot open the second hole"
    ctl look 0 20 >/dev/null || fail "cannot aim at the holes"
    write_collision_config "$dir"
    ctl wait 120 >/dev/null
    local dry wet slab rd rw rs
    dry=$(capture "$tag-both-dry" light)
    echo "  $tag-both-dry: $dry"
    rd=$(jq -r .red <<<"$dry")
    expect_ge "$tag-both-dry red" "$rd" 50
    # A water block is replaceable, so the old approximation drew a cross on
    # it; the jar's containsAnyLiquid(TEST_BB) refuses it while the dry
    # neighbour still draws.
    ctl setblock 6 "$fy" 12 minecraft:water >/dev/null || fail "cannot place the water"
    ctl wait 120 >/dev/null
    wet=$(capture "$tag-water" light)
    echo "  $tag-water: $wet"
    rw=$(jq -r .red <<<"$wet")
    check_veto_log "$tag-water" 0 1
    expect_ge "$tag-water dry-neighbour red" "$rw" 25
    expect_ratio_below "$tag-water removed the wet cross" "$rw" "$rd" 3 4
    # A bottom slab in the headroom is not a full block, so the jar's second
    # TEST_BB copy (one block up) is the shape that vetoes: the collision half,
    # not the full-block shortcut (the old port drew a cross under it).
    ctl setblock 6 "$fy" 12 minecraft:air >/dev/null || fail "cannot clear the water"
    ctl setblock 6 $((fy + 1)) 12 "minecraft:oak_slab[type=bottom]" >/dev/null || fail "cannot place the headroom slab"
    ctl wait 120 >/dev/null
    slab=$(capture "$tag-slab" light)
    echo "  $tag-slab: $slab"
    rs=$(jq -r .red <<<"$slab")
    check_veto_log "$tag-slab" 1 0
    expect_ge "$tag-slab dry-neighbour red" "$rs" 25
    expect_ratio_below "$tag-slab removed the covered cross" "$rs" "$rd" 3 4
    ctl setblock 6 $((fy + 1)) 12 minecraft:air >/dev/null || fail "cannot clear the headroom slab"
    # The headroom-liquid half of checkCollision is not separately observable:
    # an empty cell with empty headroom returns Pass before the box tests; a
    # non-empty `above` either collides in the headroom box or its fluid is
    # already read by the feet box's inclusive upper endpoint; and flowing water
    # one block up pours into the feet box, so any count would be flow noise.
    # It stays proved at rule level (`check_collision_vetoes_liquid_in_the_headroom_box`).
    ctl setblock 6 "$fy" 12 minecraft:air >/dev/null || fail "cannot clear the hole"
    # The block BELOW the cell: getSpawnModeAt rejects an empty one and any
    # liquid in its own AABB. A waterlogged slab is not air, so only the liquid
    # test can veto it; the same cell over plain stone still draws.
    ctl setblock 6 $((fy - 1)) 12 "minecraft:oak_slab[type=bottom,waterlogged=true]" >/dev/null || fail "cannot place the waterlogged below slab"
    ctl wait 120 >/dev/null
    local bl
    bl=$(capture "$tag-belowLiquid" light)
    echo "  $tag-belowLiquid: $bl"
    check_below_log 1
    expect_ge "$tag-belowLiquid dry-neighbour red" "$(jq -r .red <<<"$bl")" 25
    expect_ratio_below "$tag-belowLiquid removed the wet-below cross" "$(jq -r .red <<<"$bl")" "$rd" 3 4
    ctl setblock 6 $((fy - 1)) 12 minecraft:stone >/dev/null || fail "cannot restore the below stone"
}

config_leg() { # tag game game_dir [control]
    local tag=$1 game=$2 dir=$3 control=${4:-0}
    local SOCK=$TMP/moreoverlays-$tag.sock
    # The SDK's config service reads `<game-dir>/config/<mod id>/...`. Write the
    # file before launch so the mod's one-time read sees the changed value.
    mkdir -p "$dir/config/moreoverlays"
    printf 'render_spawnSafeColor=0x0000FF\nlight.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    launch "$game" "MoreOverlaysConfig$tag" "$dir" || fail "cannot launch the config game"
    light_scene
    tap_f7
    ctl wait 20 >/dev/null
    # The number renderer skips a cell whose BLOCK light is 0 (the jar's own
    # NumberOverlayRenderer rule), so a sealed dark room draws no numbers at all
    # and no colour could ever be observed. Light one ceiling cell first, exactly
    # as the light-overlay phase does, so the lit cell gets its number.
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the config-leg glowstone"
    ctl wait 120 >/dev/null
    tap_f7
    ctl wait 20 >/dev/null
    local counts r g b
    counts=$(capture "config-$tag" light)
    echo "  config-$tag: $counts"
    r=$(jq -r .red <<<"$counts")
    g=$(jq -r .green <<<"$counts")
    b=$(jq -r .blue <<<"$counts")
    if [ "$control" = 1 ]; then
        expect_zero "config-$tag blue" "$b"
        expect_zero "config-$tag green" "$g"
    else
        # Normal: the configured blue replaces the green default. SELFTEST
        # inverts both: it expects the default green and no blue, and must
        # reject both when the package actually uses the configured colour.
        expect_ge "config-$tag blue" "$b" 25
        expect_zero "config-$tag green" "$g"
        GAME_LOG=${SOCK%.sock}.log
        LOG=$(cat "$GAME_LOG" 2>/dev/null || true)
        echo "  parsed config readback: $(grep -o 'render_spawnSafeColor=0x[0-9A-F]*' <<<"$LOG" | tail -1)"
        grep -q 'render_spawnSafeColor=0x0000FF' <<<"$LOG" \
            || fail "the game log did not name the configured spawn-safe colour"
    fi
    ctl quit >/dev/null 2>&1 || true
    sleep 1
}

if [ "$SELFTEST" != 1 ]; then
    echo "== the modded game: four modes, reached with the jar's F9 key =="
    # hrange 4 and one layer keep a whole pass to a single frame (the runner
    # renders at about one frame a second under llvmpipe), so the cross/count
    # phases never read a half-filled or stale pass. The scan-volume leg later
    # rewrites this file with its own window.
    mkdir -p "$SCRATCH/game/config/moreoverlays"
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$SCRATCH/game/config/moreoverlays/config.cfg"
    launch "$GAME" MoreOverlaysChunkBounds || fail "cannot launch the modded game"
    scene
    check_mode none 0 0 0
    tap_f9
    ctl wait 2 >/dev/null
    check_mode corners 15 0 0
    tap_f9
    ctl wait 2 >/dev/null
    check_mode grid 15 15 15
    # The mode name is the parsed client readout: the jar announces
    # "Chunk Border Overlay: <MODE>" and the native mod writes the same line.
    GAME_LOG=${SOCK%.sock}.log
    LOG=$(cat "$GAME_LOG" 2>/dev/null || true)
    echo "  parsed mode readback: $(grep -o 'Chunk Border Overlay: [A-Z]*' <<<"$LOG" | tail -1)"
    grep -q 'Chunk Border Overlay: GRID' <<<"$LOG" \
        || fail "the game log did not name the GRID mode after two F9 taps"
    tap_f9
    ctl wait 2 >/dev/null
    check_mode regions 10 0 0
    tap_f9
    ctl wait 2 >/dev/null
    check_mode none-again 0 0 0
    echo "PASS: all four chunk-boundary modes drew (or omitted) their own colours"
    echo "== the light overlay: sealed dark room, one torch, F7 cross/number cycle =="
    light_scene
    light_phases light
    echo "PASS: the light overlay drew red crosses in the dark room, none once lit, and green numbers when lit"
    echo "== the scan volume: hrange widens the window to a cell 5 blocks away =="
    scan_leg scan "$SCRATCH/game"
    echo "PASS: the far hole drew a cross only once light.hrange reached it"
    echo "== the ceiling veto: ignoreLayer decides whether the sealed cavity draws =="
    layer_leg layer "$SCRATCH/game"
    echo "PASS: the sealed cavity drew nothing by default and crosses with ignoreLayer"
    echo "== the exact collision/liquid test: water and a covered cell draw no cross =="
    collision_leg collision "$SCRATCH/game"
    echo "PASS: the water cell and the covered cell drew no cross while their dry neighbour did"
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    echo "== the config file: render_spawnSafeColor changes the lit number's pixels =="
    config_leg cfg "$GAME" "$SCRATCH/cfgame"
    echo "PASS: the lit number used the configured blue and no default-green pixels"
else
    echo "== SELFTEST: invert every mode assertion =="
    mkdir -p "$SCRATCH/game/config/moreoverlays"
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$SCRATCH/game/config/moreoverlays/config.cfg"
    launch "$GAME" MoreOverlaysSelfTest || fail "cannot launch the modded game"
    scene
    check_mode none 0 0 0
    tap_f9
    ctl wait 2 >/dev/null
    check_mode corners 15 0 0
    tap_f9
    ctl wait 2 >/dev/null
    check_mode grid 15 15 15
    tap_f9
    ctl wait 2 >/dev/null
    check_mode regions 10 0 0
    echo "== SELFTEST: invert the light-overlay assertions too =="
    light_scene
    light_phases selftest-light
    echo "== SELFTEST: invert the scan-volume assertions too =="
    scan_leg selftest-scan "$SCRATCH/game"
    echo "== SELFTEST: invert the ceiling-veto assertions too =="
    layer_leg selftest-layer "$SCRATCH/game"
    echo "== SELFTEST: invert the collision/liquid assertions too =="
    collision_leg selftest-collision "$SCRATCH/game"
    echo "== SELFTEST: invert the config assertion — expect the default green =="
    config_leg selftest-cfg "$GAME" "$SCRATCH/selftest-cfgame"
    [ "$REJECTED" -gt 0 ] || fail "SELFTEST rejected no assertion: the oracle cannot fail"
    echo "SELFTEST: $REJECTED inverted assertion(s) rejected as expected"
    echo "FAIL: the SELFTEST leg failed on purpose (selftest, must fail): every real assertion can fail"
    exit 1
fi

if [ -n "$CONTROL_GAME" ] && [ -x "$CONTROL_GAME" ]; then
    echo "== the unmodded control: the same F9 taps draw nothing =="
    SOCK=$TMP/moreoverlays-control.sock
    launch "$CONTROL_GAME" MoreOverlaysControl || fail "cannot launch the control game"
    scene
    tap_f9
    tap_f9
    ctl wait 2 >/dev/null
    check_mode control-grid 0 0 0
    GAME_LOG=${SOCK%.sock}.log
    LOG=$(cat "$GAME_LOG" 2>/dev/null || true)
    if grep -q 'moreoverlays: Chunk Border Overlay' <<<"$LOG"; then
        fail "the unmodded control named the overlay: it is not package-independent"
    fi
    echo "== the unmodded control: the same light-room scene and F7 taps draw nothing =="
    light_scene
    check_light control-light-dark 0 0
    tap_f7
    tap_f7
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the control glowstone"
    ctl wait 4 >/dev/null
    check_light control-light-lit 0 0
    tap_f7
    ctl wait 2 >/dev/null
    check_light control-light-number 0 0
    GAME_LOG=${SOCK%.sock}.log
    LOG=$(cat "$GAME_LOG" 2>/dev/null || true)
    if grep -q 'moreoverlays: Light Overlay' <<<"$LOG"; then
        fail "the unmodded control named the light overlay: it is not package-independent"
    fi
    echo "== the unmodded control with the same config file draws nothing =="
    config_leg control-cfg "$CONTROL_GAME" "$SCRATCH/cfgcontrol" 1
    echo "PASS: the unmodded control drew no overlay pixels and named no mode"
fi
