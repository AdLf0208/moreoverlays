#!/usr/bin/env bash
# moreoverlays e2e — a fail-capable client oracle for the chunk-boundary overlay.
#
#   GAME=<launcher-built game> CTL=<ctl> RES=<prepared 26.4.1> tools/e2e.sh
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
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-ee172b7/horizon-ctl}
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.4.1}}
TMP=${E2E_TMP:-/tmp/opencode}
SOCK=${SOCK:-$TMP/moreoverlays-e2e.sock}
EVIDENCE=${EVIDENCE:-${SHOT_DIR:-$CLONE/ports/_shared/evidence/moreoverlays-e2e}}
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

ensure_light_on() {
    # F7 toggles ONE enabled flag (the jar's LightOverlayHandler.enabled), so
    # the last parsed line is the whole key state: OFF vs not-OFF. The renderer
    # name in it is the config's spawn_numbers at that press, not key state.
    local mode
    mode=$(light_last_mode)
    if [ -z "$mode" ] || [ "$mode" = "OFF" ]; then
        tap_f7
        ctl wait 2 >/dev/null
    fi
}

ensure_light_off() {
    local mode
    mode=$(light_last_mode)
    if [ -n "$mode" ] && [ "$mode" != "OFF" ]; then
        tap_f7
        ctl wait 2 >/dev/null
    fi
}

light_last_mode() {
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'Light Overlay: [A-Z]*' "$GAME_LOG" 2>/dev/null | tail -1 | awk '{print $NF}'
}

check_light_mode() { # WANT
    # The parsed readback of the F7 press: the jar's enabled flag, named with
    # the renderer the file's spawn_numbers selects.
    local want=$1 got
    got=$(light_last_mode)
    echo "  parsed light mode readback: ${got:-none} (want $want)"
    if [ "$SELFTEST" = 1 ]; then
        [ "$got" != "$want" ] \
            || phase_fail "light mode log (selftest): expected $want to be absent, got $got"
    else
        [ "$got" = "$want" ] || fail "light mode log: expected $want, got ${got:-none}"
    fi
}

check_chunk_bar() { # WANT mode name
    # The jar's action-bar wording for the F9 key: "Chunk Border Overlay: <MODE>".
    # The last occurrence is this press's, since earlier legs tapped F9 too.
    local want=$1 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'Chunk Border Overlay: [A-Z]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed chunk action-bar readback: ${got:-none} (want Chunk Border Overlay: $want)"
    if [ "$SELFTEST" = 1 ]; then
        [ "$got" != "Chunk Border Overlay: $want" ] \
            || phase_fail "chunk action-bar log (selftest): expected $want to be absent"
    else
        [ "$got" = "Chunk Border Overlay: $want" ] \
            || fail "chunk action-bar log: expected $want, got ${got:-none}"
    fi
}

check_light_bar() { # WANT Enabled|Disabled
    # The jar's action-bar wording for the F7 key (LightOverlayHandler.setEnabled).
    local want="Light Overlay $1" got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'Light Overlay \(Enabled\|Disabled\)' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed light action-bar readback: ${got:-none} (want $want)"
    if [ "$SELFTEST" = 1 ]; then
        [ "$got" != "$want" ] \
            || phase_fail "light action-bar log (selftest): expected $want to be absent, got $got"
    else
        [ "$got" = "$want" ] || fail "light action-bar log: expected $want, got ${got:-none}"
    fi
}
fail() {
    echo "FAIL: $*" >&2
    ctl logs --lines 200 >&2 2>/dev/null || true
    # The mod's own println! lines are not in the game's logger buffer; read
    # them from the log file beside the socket so a failure shows the counters.
    GAME_LOG=${SOCK%.sock}.log
    grep 'moreoverlays:' "$GAME_LOG" 2>/dev/null | tail -40 >&2 || true
    exit 1
}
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
expect_more() { # label value other
    if [ "$SELFTEST" = 1 ]; then
        [ "$2" -le "$3" ] || phase_fail "$1 (selftest): expected the inverted run to stay flat, got $2 > $3"
    else
        [ "$2" -gt "$3" ] || fail "$1: expected more than $3, got $2"
    fi
}

expect_same() { # label value other
    # An equality that must hold in the real run and must NOT hold in the
    # SELFTEST run, so the same frame pair also proves the assertion can fail.
    if [ "$SELFTEST" = 1 ]; then
        [ "$2" -ne "$3" ] || phase_fail "$1 (selftest): expected the values to differ, got $2 == $3"
    else
        [ "$2" -eq "$3" ] || fail "$1: expected the values to be equal, got $2 != $3"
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

write_light_config() { # game_dir spawn_numbers
    # The light legs' file: the scan window plus the renderer choice. The
    # renderer is NOT key state: the jar's reloadHandlerInternal picks
    # NumberOverlayRenderer iff rendersettings.spawn_numbers, else
    # CrossOverlayRenderer, whenever the overlay is (re)built.
    local dir=$1 numbers=$2
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "rendersettings.spawn_numbers=$numbers"
    } >"$dir/config/moreoverlays/config.cfg"
}

light_phases() { # tag-prefix game_dir
    local p=$1 dir=$2
    # F7 is ONE enabled flag (javap: ClientRegistrationHandler flips
    # LightOverlayHandler.enabled via setEnabled(!isEnabled())). The renderer
    # is the file's spawn_numbers. The sealed, unlit room is "always spawn"
    # everywhere, so cross mode draws the jar's red crosses; a lit cell is SAFE
    # and draws no cross but does draw a green number.
    ensure_light_off
    write_light_config "$dir" false
    ctl wait 40 >/dev/null
    tap_f7
    ctl wait 20 >/dev/null
    check_light "${p}-cross-dark" 25 0
    check_light_mode CROSS
    tap_f7
    ctl wait 20 >/dev/null
    check_light "${p}-off-dark" 0 0
    check_light_mode OFF
    # A flame-free light source in the ceiling: a torch's own rendered flame is
    # itself counted as red/yellow by the pixel classifier, which would make the
    # "no cross" assertion measure the light source, not the mod.
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the light-room glowstone"
    # The scan is budgeted: wait out a whole pass (and more) before reading it,
    # or the frame still shows the previous, dark pass's cells.
    ctl wait 120 >/dev/null
    # The SAME key press now draws numbers, because the file says so: this is
    # the family rule of the slice (the old port cycled three states of its own).
    write_light_config "$dir" true
    ctl wait 40 >/dev/null
    tap_f7
    ctl wait 20 >/dev/null
    check_light "${p}-number-lit" 0 25
    check_light_mode NUMBER
    tap_f7
    ctl wait 20 >/dev/null
    check_light "${p}-off-lit" 0 0
    check_light_mode OFF
}

action_bar_leg() { # tag
    # The jar announces both toggles on the action bar
    # (LocalPlayer.displayClientMessage(component, true)): "Chunk Border
    # Overlay: <MODE>" in red from F9 and "Light Overlay Enabled/Disabled" in
    # yellow from F7. Each message is proved as a frame differential: the
    # frame captured right after the press minus the same scene 70 ticks
    # later, after the message's 60-tick lifetime, so static world and HUD
    # pixels cancel and only the text's own coloured pixels remain. The parsed
    # log line beside each pair is the second, independent readback.
    local tag=$1 shown expired delta
    ensure_light_off
    ensure_chunk_none
    tap_f9
    ctl wait 2 >/dev/null
    shown=$(capture "$tag-chunk-shown" bar)
    ctl wait 70 >/dev/null
    expired=$(capture "$tag-chunk-expired" bar)
    delta=$(( $(jq -r .red <<<"$shown") - $(jq -r .red <<<"$expired") ))
    echo "  $tag chunk action bar: red $delta more than the expired frame ($(jq -r .red <<<"$expired") static)"
    expect_ge "$tag chunk action bar red" "$delta" 25
    check_chunk_bar CORNERS
    ensure_chunk_none
    tap_f7
    ctl wait 2 >/dev/null
    shown=$(capture "$tag-light-shown" bar)
    ctl wait 70 >/dev/null
    expired=$(capture "$tag-light-expired" bar)
    delta=$(( $(jq -r .yellow <<<"$shown") - $(jq -r .yellow <<<"$expired") ))
    echo "  $tag light action bar: yellow $delta more than the expired frame ($(jq -r .yellow <<<"$expired") static)"
    expect_ge "$tag light action bar yellow" "$delta" 25
    check_light_bar Enabled
    tap_f7
    ctl wait 2 >/dev/null
    shown=$(capture "$tag-light-off-shown" bar)
    ctl wait 70 >/dev/null
    expired=$(capture "$tag-light-off-expired" bar)
    delta=$(( $(jq -r .yellow <<<"$shown") - $(jq -r .yellow <<<"$expired") ))
    echo "  $tag light off action bar: yellow $delta more than the expired frame"
    expect_ge "$tag light off action bar yellow" "$delta" 25
    check_light_bar Disabled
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
    # The cross renderer: the file below sets spawn_numbers=false and the key
    # only has to be on (it is one enabled flag, not a cycle).
    ensure_light_on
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
    # The jar's own TOML spelling of the same settings must produce the same
    # parsed volume and the same crosses: a pack carrying the Java mod's
    # [lightoverlay] file keeps working. The section form also proves the
    # parser composes a header with its bare keys.
    write_jar_scan_config "$dir" 4 1
    ctl wait 100 >/dev/null
    local j4 rj4
    j4=$(capture "$tag-jar-hrange4" light)
    echo "  $tag-jar-hrange4: $j4"
    rj4=$(jq -r .red <<<"$j4")
    expect_same "$tag-jar-hrange4 red" "$rj4" "$r4"
    check_scan_log 4 81
    write_jar_scan_config "$dir" 6 1
    ctl wait 100 >/dev/null
    local j6 rj6
    j6=$(capture "$tag-jar-hrange6" light)
    echo "  $tag-jar-hrange6: $j6"
    rj6=$(jq -r .red <<<"$j6")
    expect_same "$tag-jar-hrange6 red" "$rj6" "$r6"
    check_scan_log 6 156
    # saveLevel=0 makes every cell early-Safe, so no cross is drawn at all;
    # the volume is unchanged, so the parsed cells line still reads 156.
    write_jar_scan_config "$dir" 6 0
    ctl wait 100 >/dev/null
    local j0
    j0=$(capture "$tag-jar-saveLevel0" light)
    echo "  $tag-jar-saveLevel0: $j0"
    expect_zero "$tag-jar-saveLevel0 red" "$(jq -r .red <<<"$j0")"
    check_scan_log 6 156
    check_safe_log '[1-9]'
    # Back to the jar's default saveLevel for whatever runs next.
    write_jar_scan_config "$dir" 6 1
    ctl wait 100 >/dev/null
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

write_jar_scan_config() { # game_dir hrange save_level
    # The jar's own TOML spelling of the same settings: a [lightoverlay] table
    # header with bare keys under it. A pack carrying the Java mod's file must
    # read exactly like this file's flat `light.*` spelling.
    local dir=$1 h=$2 sl=$3
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "[lightoverlay]"
        echo "hrange=$h"
        echo "uprange=0"
        echo "downrange=0"
        echo "saveLevel=$sl"
        echo "spawn_numbers=false"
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
    # no light at all. The jar's ON_GROUND empty-spawn test requires the
    # headroom to be a valid empty-spawn block too (not a full cube, no fluid),
    # so a full stone ceiling would be vetoed even with ignoreLayer on. The
    # cavity's headroom is therefore a bottom slab (not full, dry: a valid
    # empty-spawn block) with a stone light seal one layer above it; only the
    # jar's checkCollision headroom half can now refuse the cell, and
    # light.ignoreLayer is the one thing that makes it draw.
    local tag=$1 dir=$2
    ensure_light_on
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot relight the layer room"
    ctl tp 8 51 8 >/dev/null || fail "cannot return to the layer cell"
    ctl look 0 60 >/dev/null || fail "cannot aim down at the cavity"
    ctl fill 3 49 3 13 49 13 minecraft:stone >/dev/null || fail "cannot wall the cavity"
    ctl fill 4 49 4 12 49 12 minecraft:air >/dev/null || fail "cannot carve the cavity"
    ctl fill 4 48 4 12 48 12 minecraft:stone >/dev/null || fail "cannot floor the cavity"
    ctl fill 0 48 0 16 48 16 minecraft:stone >/dev/null || fail "cannot seal the cavity floor"
    # The cavity ceiling: a bottom slab above every cavity cell except the
    # player's own column (the room floor block there stays stone, so the
    # player keeps standing at y=51), and a stone roof one block above the
    # slabs so the lit room above does not leak light into the dark cavity.
    ctl fill 4 50 4 7 50 12 "minecraft:oak_slab[type=bottom]" >/dev/null || fail "cannot lay the west slab ceiling"
    ctl fill 9 50 4 12 50 12 "minecraft:oak_slab[type=bottom]" >/dev/null || fail "cannot lay the east slab ceiling"
    ctl fill 8 50 4 8 50 7 "minecraft:oak_slab[type=bottom]" >/dev/null || fail "cannot lay the north slab ceiling"
    ctl fill 8 50 9 8 50 12 "minecraft:oak_slab[type=bottom]" >/dev/null || fail "cannot lay the south slab ceiling"
    ctl fill 4 51 4 7 51 12 minecraft:stone >/dev/null || fail "cannot lay the west light seal"
    ctl fill 9 51 4 12 51 12 minecraft:stone >/dev/null || fail "cannot lay the east light seal"
    ctl fill 8 51 4 8 51 7 minecraft:stone >/dev/null || fail "cannot lay the north light seal"
    ctl fill 8 51 9 8 51 12 minecraft:stone >/dev/null || fail "cannot lay the south light seal"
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

write_spawn_gate_config() { # game_dir note ignore simple
    # The spawn-list gate's file: the sealed room's small volume plus the two
    # settings the jar's shouldCheck/simpleCheck read. The note changes the
    # length so the live reload's stamp poll adopts every rewrite.
    local dir=$1 note=$2 ig=$3 sc=$4
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "light.ignoreSpawnList=$ig"
        echo "light.simpleCheck=$sc"
        echo "rendersettings.spawn_numbers=false"
    } >"$dir/config/moreoverlays/config.cfg"
}

spawn_gate_line() {
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: biome=[^"]*' "$GAME_LOG" 2>/dev/null | tail -1
}

check_gate_field() { # label pattern
    local label=$1 pat=$2 got
    got=$(spawn_gate_line)
    echo "  parsed spawn-gate readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if [[ "$got" =~ $pat ]]; then
            phase_fail "$label (selftest): expected $pat to be absent, got ${got:-none}"
        fi
    else
        [[ "$got" =~ $pat ]] || fail "$label: expected $pat, got ${got:-none}"
    fi
}

check_scan_setting() { # ignore simple
    # The two settings ride the existing `light scan` readback line, in its
    # field order (simpleCheck before ignoreSpawnList).
    local want="simpleCheck=$2 ignoreSpawnList=$1" got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light scan [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed scan settings readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "$want" <<<"$got"; then
            phase_fail "scan settings log (selftest): expected $want to be absent, got ${got:-none}"
        fi
    else
        grep -q "$want" <<<"$got" || fail "scan settings log: expected $want, got ${got:-none}"
    fi
}

spawn_gate_leg() { # tag game_dir
    # The jar's spawn-list gate (LightScannerBase.shouldCheck, javap of the
    # cached jar). On a client it answers true BEFORE the setting and the
    # biome are read, so the faithful oracle is: the readback names the biome
    # and its monster count, shouldCheck stays true with ignoreSpawnList
    # either way, and the crosses keep drawing. simpleCheck's per-entity-type
    # ON_GROUND placement has no host read at this pin (the type category and
    # key-id reads are backend-only): recorded blocked, not proved here.
    local tag=$1 dir=$2 f
    ensure_chunk_none
    light_scene
    ctl look 0 60 >/dev/null || fail "cannot aim down at the spawn-gate cells"
    write_spawn_gate_config "$dir" "spawn gate list on" false false
    ctl wait 60 >/dev/null
    ensure_light_off
    ensure_light_on
    ctl wait 20 >/dev/null
    f=$(capture "$tag-list-on" light)
    echo "  $tag-list-on: $f"
    check_scan_setting false false
    check_gate_field "$tag client always true" 'shouldCheck=true'
    check_gate_field "$tag biome named" 'biome=[a-z0-9_]+:[a-z0-9_/]+'
    check_gate_field "$tag monsters read" 'monsters=[0-9]+'
    expect_ge "$tag-list-on red" "$(jq -r .red <<<"$f")" 25
    write_spawn_gate_config "$dir" "spawn gate list ignored" true false
    ctl wait 120 >/dev/null
    f=$(capture "$tag-list-ignored" light)
    echo "  $tag-list-ignored: $f"
    check_scan_setting true false
    check_gate_field "$tag client always true ignored" 'shouldCheck=true'
    expect_ge "$tag-list-ignored red" "$(jq -r .red <<<"$f")" 25
    write_spawn_gate_config "$dir" "spawn gate simple check" false true
    ctl wait 120 >/dev/null
    f=$(capture "$tag-simple" light)
    echo "  $tag-simple: $f"
    check_scan_setting false true
    check_gate_field "$tag client always true simple" 'shouldCheck=true'
    expect_ge "$tag-simple red" "$(jq -r .red <<<"$f")" 25
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    ctl wait 60 >/dev/null
}

dims_line() { # entity
    GAME_LOG=${SOCK%.sock}.log
    grep -o "moreoverlays: dims $1 .*" "$GAME_LOG" 2>/dev/null | tail -1
}

check_dims_field() { # label entity pattern
    # The parsed `/moreoverlays dims` readback. SELFTEST inverts: the real
    # value must be absent (an assertion that cannot fail is not evidence).
    local label=$1 id=$2 pat=$3 got
    got=$(dims_line "$id")
    echo "  parsed dims readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if [[ "$got" =~ $pat ]]; then
            phase_fail "$label (selftest): expected $pat to be absent, got ${got:-none}"
        fi
    else
        [[ "$got" =~ $pat ]] || fail "$label: expected $pat, got ${got:-none}"
    fi
}

placement_line() { # entity
    GAME_LOG=${SOCK%.sock}.log
    grep -o "moreoverlays: placement $1 .*" "$GAME_LOG" 2>/dev/null | tail -1
}

check_placement_field() { # label entity pattern
    # The parsed `/moreoverlays placement` readback: ON_GROUND's valid-spawn
    # and spawn-AABB halves at one cell.
    local label=$1 id=$2 pat=$3 got
    got=$(placement_line "$id")
    echo "  parsed placement readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if [[ "$got" =~ $pat ]]; then
            phase_fail "$label (selftest): expected $pat to be absent, got ${got:-none}"
        fi
    else
        [[ "$got" =~ $pat ]] || fail "$label: expected $pat, got ${got:-none}"
    fi
}

check_scan_field() { # label pattern
    local label=$1 pat=$2 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light scan .*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed scan readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if [[ "$got" =~ $pat ]]; then
            phase_fail "$label (selftest): expected $pat to be absent, got ${got:-none}"
        fi
    else
        [[ "$got" =~ $pat ]] || fail "$label: expected $pat, got ${got:-none}"
    fi
}

check_scan_types_field() { # label pattern
    local label=$1 pat=$2 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light scan types .*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed scan types readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if [[ "$got" =~ $pat ]]; then
            phase_fail "$label (selftest): expected $pat to be absent, got ${got:-none}"
        fi
    else
        [[ "$got" =~ $pat ]] || fail "$label: expected $pat, got ${got:-none}"
    fi
}

veto_line() {
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: light pass veto .*' "$GAME_LOG" 2>/dev/null | tail -1
}

placement_count() {
    veto_line | grep -o 'placement=[0-9]*' | cut -d= -f2
}

expect_less() { # label value other
    if [ "$SELFTEST" = 1 ]; then
        [ "$2" -ge "$3" ] || phase_fail "$1 (selftest): expected the inverted run not to drop, got $2 < $3"
    else
        [ "$2" -lt "$3" ] || fail "$1: expected fewer than $3, got $2"
    fi
}

write_dims_config() { # game_dir note simple ignoreLayer
    local dir=$1 note=$2 simple=$3 ignore=$4
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=2"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "light.ignoreLayer=$ignore"
        echo "light.simpleCheck=$simple"
    } >"$dir/config/moreoverlays/config.cfg"
}

dims_leg() { # tag game_dir
    # The jar's placement gate (LightScannerVanilla.getSpawnModeAt, javap):
    # ON_GROUND.isSpawnPositionOk per summonable MONSTER type, the zombie
    # alone under light.simpleCheck. At ee172b7 the SDK reads a type's
    # registered dimensions (ItemsHost::entity_type_dimensions) and whether a
    # state is a valid spawn surface (BlockStates::is_valid_spawn), so the
    # per-type distinction is measured in game, not approximated.
    local tag=$1 dir=$2 x z
    light_scene
    ensure_light_off
    ctl chat "/moreoverlays dims minecraft:cow" >/dev/null
    ctl wait 2 >/dev/null
    check_dims_field "$tag cow" "minecraft:cow" 'width=0\.9 height=1\.4 eye_height=1\.3'
    ctl chat "/moreoverlays dims minecraft:zombie" >/dev/null
    ctl wait 2 >/dev/null
    check_dims_field "$tag zombie" "minecraft:zombie" 'width=0\.6 height=1\.95 eye_height=1\.74'
    ctl chat "/moreoverlays dims minecraft:not_a_real_entity" >/dev/null
    ctl wait 2 >/dev/null
    check_dims_field "$tag unknown" "minecraft:not_a_real_entity" 'unknown'
    # A top slab leaves 1.5 blocks of space: the cow (height 1.3) fits, the
    # zombie (height 1.95) does not - the same cell, two types.
    ctl setblock 4 52 4 "minecraft:stone_slab[type=top]" >/dev/null \
        || fail "cannot place the dims slab"
    ctl wait 1 >/dev/null
    ctl chat "/moreoverlays placement minecraft:cow 4 51 4" >/dev/null
    ctl wait 2 >/dev/null
    check_placement_field "$tag cow slab" "minecraft:cow" 'fits=true'
    ctl chat "/moreoverlays placement minecraft:zombie 4 51 4" >/dev/null
    ctl wait 2 >/dev/null
    check_placement_field "$tag zombie slab" "minecraft:zombie" 'fits=false'
    ctl chat "/moreoverlays placement minecraft:zombie 8 51 8" >/dev/null
    ctl wait 2 >/dev/null
    check_placement_field "$tag zombie open" "minecraft:zombie" 'fits=true'
    ctl setblock 4 52 4 minecraft:air >/dev/null
    # The scanner's own gate: a top-slab roof over the scan field leaves 1.5
    # blocks, so the zombie-only list vetoes every roofed cell while the full
    # monster list still finds a type that fits. ignoreLayer keeps the
    # headroom veto out of the count, so the placement counter is the signal.
    for x in 7 8 9; do
        for z in 7 8 9; do
            if [ "$x" != 8 ] || [ "$z" != 8 ]; then
                ctl setblock "$x" 52 "$z" "minecraft:stone_slab[type=top]" >/dev/null \
                    || fail "cannot place the dims roof at $x,52,$z"
            fi
        done
    done
    ensure_light_on
    local p0 p1
    write_dims_config "$dir" "dims roof, simple check" true true
    ctl wait 100 >/dev/null
    # The jar's typesToCheck predicate is canSummon() && MONSTER
    # (LightScannerVanilla.lambda$new$0, javap). At ee172b7 the pin exposes
    # entity_type_classification(kind) -> Option<MobCategory>; the remaining
    # canSummon() conjunct has no registered-type read. The independent oracle
    # is the prepared 26.4.1 entity-types.json: 46 entries carry
    # "category": "monster" (including minecraft:ender_dragon, whose category
    # the host returns explicitly), whereas instanceof Enemy admitted 42.
    check_scan_field "$tag simple list" 'simpleCheck=true.*placementTypes=1$'
    p0=$(placement_count)
    echo "  placement vetoes with the zombie alone: ${p0:-none}"
    expect_ge "$tag simple placement" "${p0:-0}" 1
    write_dims_config "$dir" "dims roof, full check" false true
    ctl wait 100 >/dev/null
    check_scan_field "$tag full list" 'simpleCheck=false.*placementTypes=46$'
    check_scan_types_field "$tag full types count" 'types=46 '
    for missed in minecraft:zombie_horse minecraft:camel_husk \
                  minecraft:zombie_nautilus minecraft:ender_dragon; do
        check_scan_types_field "$tag full types $missed" "$missed"
    done
    p1=$(placement_count)
    echo "  placement vetoes with the full list: ${p1:-none}"
    expect_less "$tag full placement" "${p1:-0}" "${p0:-0}"
    ctl fill 7 52 7 9 52 9 minecraft:air >/dev/null || fail "cannot clear the dims roof"
    ensure_light_off
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    ctl wait 60 >/dev/null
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

ensure_chunk_grid() {
    # The chunk-config leg needs GRID, the one mode that draws the radius
    # lattice: the parsed mode line says where the previous leg left the
    # cycle, so tap until it names GRID instead of assuming a count.
    local mode tries
    for tries in 1 2 3 4; do
        GAME_LOG=${SOCK%.sock}.log
        mode=$(grep -o 'Chunk Border Overlay: [A-Z]*' "$GAME_LOG" 2>/dev/null | tail -1 | awk '{print $NF}')
        if [ "$mode" = "GRID" ]; then
            return 0
        fi
        tap_f9
        ctl wait 2 >/dev/null
    done
    fail "could not reach the GRID chunk mode"
}

ensure_chunk_mode() { # MODE
    # Walk the F9 cycle until the parsed mode line names MODE.
    local want=$1 mode tries
    for tries in 1 2 3 4; do
        GAME_LOG=${SOCK%.sock}.log
        mode=$(grep -o 'Chunk Border Overlay: [A-Z]*' "$GAME_LOG" 2>/dev/null | tail -1 | awk '{print $NF}')
        if [ "$mode" = "$want" ]; then
            return 0
        fi
        tap_f9
        ctl wait 2 >/dev/null
    done
    fail "could not reach the $want chunk mode"
}

write_chunk_config() { # game_dir note radius middle thick [key value]
    # A fresh file per phase; the note changes the length so the live reload's
    # stamp poll adopts every rewrite even at the same millisecond. The optional
    # key/value is one extra setting (the jar's own TOML path for a colour).
    local dir=$1 note=$2 r=$3 m=$4 t=$5 key=${6:-} value=${7:-}
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "chunkbounds.radius=$r"
        echo "chunkbounds.middle=$m"
        echo "rendersettings.chunk_line_thick=$t"
        [ -n "$key" ] && echo "$key=$value"
    } >"$dir/config/moreoverlays/config.cfg"
}

check_chunk_log() { # radius middle thick
    local want="chunkbounds.radius=$1 chunkbounds.middle=$2 rendersettings.chunk_line_thick=$3" got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: config loaded[^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed chunk config readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "$want" <<<"$got"; then
            phase_fail "chunk config log (selftest): expected the values to be absent, got ${got:-none}"
        fi
    else
        grep -q "$want" <<<"$got" \
            || fail "chunk config log: expected $want, got ${got:-none}"
    fi
}

aim_middle() {
    # Face the chunk centre's middle marker before asserting its yellow. The
    # marker is one VERTICAL post (runtime `plan_lines`): a post exactly 90
    # degrees aside never projects into the view (the pin's camera: yaw 0 is
    # south, `rotation_faces_south_at_zero_yaw`), and the old flat line model's
    # horizontal line used to cross the frame from the side, which is what the
    # pre-span assertions measured. Stand off on BOTH axes so the post is not
    # collinear with a GRID boundary post: those are drawn after the middle and
    # would cover it on the same ray.
    # The offsets keep the middle's ray off every integer GRID post: from
    # (5,7) the ray to (8,8) meets x=16 at z=10.67, between the posts at 10
    # and 11, while a symmetric stand (4,4) would run through (16,16).
    ctl tp 5 70 7 >/dev/null || fail "cannot stand off the chunk centre"
    ctl look-at 8 70 8 >/dev/null || fail "cannot face the chunk middle"
}

chunk_config_leg() { # tag game_dir
    # The chunk renderer's settings as pixels, on the fixed platform view in
    # GRID mode: chunkbounds.radius is the width of the jar's red edge lattice
    # (its renderEdge posts span -16-radius*16 .. radius*16 around the chunk),
    # chunkbounds.middle is the yellow middle cross, rendersettings.chunk_line_thick
    # widens every line, and the three render_chunk*Color values are the jar's
    # [rendersettings] paths, one at a time: a colour that is really consumed
    # turns its channel on and the replaced one off. Each phase rewrites the
    # config file (live reload) and the parsed `config loaded` line names the
    # adopted values, so the frame and the readback are asserted together.
    local tag=$1 dir=$2 f r1 r2 r3 r4 y1 d_y d_b
    ensure_chunk_grid
    # The middle marker must be in view for the yellow assertions; the phase
    # restores the 25-degree view after.
    aim_middle
    write_chunk_config "$dir" "chunk radius one" 1 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-radius1")
    echo "  $tag-radius1: $f"
    r1=$(jq -r .red <<<"$f")
    y1=$(jq -r .yellow <<<"$f")
    check_chunk_log 1 true false
    expect_ge "$tag-radius1 red" "$r1" 25
    expect_ge "$tag-radius1 yellow" "$y1" 25
    write_chunk_config "$dir" "chunk radius two, a wider ring" 2 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-radius2")
    echo "  $tag-radius2: $f"
    r2=$(jq -r .red <<<"$f")
    check_chunk_log 2 true false
    expect_more "$tag-radius2 widened the red lattice" "$r2" "$r1"
    write_chunk_config "$dir" "middle cross off" 2 false false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-middleOff")
    echo "  $tag-middleOff: $f"
    r3=$(jq -r .red <<<"$f")
    check_chunk_log 2 false false
    # Not exact zero: the red lattice blends over the green current-chunk
    # boundary where they cross (measured 5 px against the cross's 798), so
    # assert the cross's own drop instead. The plane slice moved the lines onto
    # the floor's top face and made that overlap visible.
    expect_ratio_below "$tag-middleOff yellow" "$(jq -r .yellow <<<"$f")" "$y1" 1 4
    expect_ge "$tag-middleOff red" "$r3" 25
    write_chunk_config "$dir" "thick lines" 2 false true
    ctl wait 100 >/dev/null
    f=$(capture "$tag-thick")
    echo "  $tag-thick: $f"
    r4=$(jq -r .red <<<"$f")
    check_chunk_log 2 false true
    expect_more "$tag-thick widened the lines" "$r4" "$r3"
    # Back to one radius with every line and cross at its default, then one
    # colour at a time through the jar's [rendersettings] path only: the
    # replaced channel must fall to zero and blue must rise above its baseline
    # (the sky can already count as blue, so the comparison is relative).
    write_chunk_config "$dir" "colour baseline" 1 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-colour-default")
    echo "  $tag-colour-default: $f"
    d_y=$(jq -r .yellow <<<"$f")
    d_b=$(jq -r .blue <<<"$f")
    expect_ge "$tag-colour-default red" "$(jq -r .red <<<"$f")" 25
    expect_ge "$tag-colour-default green" "$(jq -r .green <<<"$f")" 25
    expect_ge "$tag-colour-default yellow" "$d_y" 25
    write_chunk_config "$dir" "edge colour blue" 1 true false rendersettings.chunk_edge_color 0x0000FF
    ctl wait 100 >/dev/null
    f=$(capture "$tag-colour-edge")
    echo "  $tag-colour-edge: $f"
    check_colour_log render_chunkEdgeColor=0x0000FF
    expect_zero "$tag-colour-edge red" "$(jq -r .red <<<"$f")"
    expect_more "$tag-colour-edge blue" "$(jq -r .blue <<<"$f")" "$d_b"
    write_chunk_config "$dir" "middle colour blue" 1 true false rendersettings.chunk_mid_color 0x0000FF
    ctl wait 100 >/dev/null
    f=$(capture "$tag-colour-middle")
    echo "  $tag-colour-middle: $f"
    check_colour_log render_chunkMiddleColor=0x0000FF
    # Not exact zero: the vanilla crosshair inverts whatever sits under it, so a
    # few pixels flip yellow->blue (or blue->yellow) with the line's colour.
    # The cross has to fall to a small fraction of its baseline instead.
    expect_ratio_below "$tag-colour-middle yellow" "$(jq -r .yellow <<<"$f")" "$d_y" 1 4
    expect_more "$tag-colour-middle blue" "$(jq -r .blue <<<"$f")" "$d_b"
    write_chunk_config "$dir" "grid colour blue" 1 true false rendersettings.chunk_grid_color 0x0000FF
    ctl wait 100 >/dev/null
    f=$(capture "$tag-colour-grid")
    echo "  $tag-colour-grid: $f"
    check_colour_log render_chunkGridColor=0x0000FF
    expect_zero "$tag-colour-grid green" "$(jq -r .green <<<"$f")"
    expect_more "$tag-colour-grid blue" "$(jq -r .blue <<<"$f")" "$d_b"
    # Back to the light legs' file and overlay state.
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    ctl wait 60 >/dev/null
    ctl look 0 25 >/dev/null || fail "cannot restore the chunk view pitch"
    ensure_chunk_none
}

chunk_plane_field() {
    # The parsed plane y of the last chunk-plane readback.
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: chunk plane y=[-0-9.]*' "$GAME_LOG" 2>/dev/null | tail -1 | cut -d= -f2
}

check_plane_eq() { # label slab plane floor plane
    [ -n "$2" ] || fail "$1: no parsed chunk plane readback"
    if [ "$SELFTEST" = 1 ]; then
        [ "$2" != "$3" ] || phase_fail "$1 (selftest): expected the planes to differ, got $2 == $3"
    else
        [ "$2" = "$3" ] || fail "$1: expected the same plane, got $2 vs $3"
    fi
}

chunk_plane_leg() { # tag game_dir
    # ChunkBoundsRenderer.renderOverlays (javap of the cached jar) derives every
    # span from `(int) player.getY()`: the grid boundary runs
    # `min(levelHeight, y-16) .. min(levelHeight, y+16)`, the radius posts and
    # the middle marker `min(minY, 0) .. levelHeight`. The parsed plane readback
    # is the truncated feet y - the centre of both spans - and NOT the old
    # eye-1.5 value. A bottom slab lifts the feet by half a block and keeps that
    # truncated y, so the parsed plane must not change while the camera rises.
    # The old red-row-mean corroboration is retired: every chunk line is a
    # vertical span now, so red covers the frame's rows in both poses and its
    # mean cannot move with the plane (it was a flat-line property); the parsed
    # plane equality is the plane's own fail-capable proof.
    local tag=$1 dir=$2 p0 p1 f
    ensure_chunk_grid
    ctl look 0 15 >/dev/null || fail "cannot aim at the chunk lattice"
    write_chunk_config "$dir" "plane on the floor" 1 true false
    ctl tp 8 70 8 >/dev/null || fail "cannot stand on the platform"
    ctl wait 100 >/dev/null
    ensure_chunk_none
    ensure_chunk_grid
    ctl wait 100 >/dev/null
    f=$(capture "$tag-floor")
    echo "  $tag-floor: $f"
    p0=$(chunk_plane_field)
    ctl tp 8 70 12 >/dev/null || fail "cannot step off the plane slab cell"
    ctl setblock 8 70 8 "minecraft:oak_slab[type=bottom]" >/dev/null || fail "cannot place the plane slab"
    ctl tp 8 70.5 8 >/dev/null || fail "cannot stand on the plane slab"
    ctl wait 100 >/dev/null
    ensure_chunk_none
    ensure_chunk_grid
    ctl wait 100 >/dev/null
    f=$(capture "$tag-slab")
    echo "  $tag-slab: $f"
    p1=$(chunk_plane_field)
    echo "  $tag planes: floor=${p0:-none} slab=${p1:-none}"
    check_plane_eq "$tag slab plane" "$p1" "$p0"
    ctl setblock 8 70 8 minecraft:air >/dev/null || fail "cannot clear the plane slab"
    ctl tp 8 70 8 >/dev/null || fail "cannot return to the platform"
    ctl wait 20 >/dev/null
    ctl look 0 25 >/dev/null || fail "cannot restore the chunk view pitch"
    ensure_chunk_none
}

span_field() {
    # The last parsed chunk-span readback: y and both spans.
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: chunk spans [^"]*' "$GAME_LOG" 2>/dev/null | tail -1
}

check_span_field() { # label want
    local label=$1 want=$2 got
    got=$(span_field)
    echo "  parsed span readback: ${got:-none} (want $want)"
    if [ "$SELFTEST" = 1 ]; then
        if [[ "$got" == *"$want"* ]]; then
            phase_fail "$label (selftest): expected $want to be absent, got ${got:-none}"
        fi
    else
        [[ "$got" == *"$want"* ]] || fail "$label: expected $want, got ${got:-none}"
    fi
}

chunk_span_leg() { # tag game_dir
    # ChunkBoundsRenderer.renderOverlays (javap of the cached jar) draws every
    # chunk line as a VERTICAL segment: renderEdge posts at the radius-loop
    # intersections and one at the middle, spanning min(minY, 0)..levelHeight,
    # and renderGrid fences along the current chunk's four boundaries spanning
    # minY..maxY. The parsed span readback names both spans; the frame proves
    # the shape: a radius growth adds red posts in columns AND rows, and the red
    # pixels occupy many rows (a post) instead of one band.
    local tag=$1 dir=$2 f y r0 r1 rr1 rc0 rc1 first last
    ensure_chunk_grid
    ctl look 0 15 >/dev/null || fail "cannot aim at the chunk lattice"
    # Stand off the chunk centre: the middle marker is one post exactly there,
    # and a post the camera sits on projects to a point.
    ctl tp 4 70 8 >/dev/null || fail "cannot stand off the chunk centre"
    write_chunk_config "$dir" "span radius zero" 0 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-radius0")
    echo "  $tag-radius0: $f"
    r0=$(jq -r .red <<<"$f")
    rc0=$(jq -r .red_col_count <<<"$f")
    y=$(ctl state | jq -r '.player.position[1] | floor')
    check_span_field "$tag grid span" "grid=$((y - 16))..$((y + 16))"
    check_span_field "$tag lattice floor" "lattice=0.."
    # The 26.4.1 Overworld build height is 384: the lattice runs past the world's
    # top, exactly as the jar's levelHeight does.
    check_span_field "$tag lattice top" "lattice=0..384"
    write_chunk_config "$dir" "span radius one, a wider lattice" 1 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-radius1")
    echo "  $tag-radius1: $f"
    r1=$(jq -r .red <<<"$f")
    rr1=$(jq -r .red_row_count <<<"$f")
    rc1=$(jq -r .red_col_count <<<"$f")
    expect_more "$tag radius grew the red posts" "$r1" "$r0"
    expect_more "$tag radius grew the red columns" "$rc1" "$rc0"
    # Every chunk line is a vertical span, so the red rows are saturated (the
    # whole sampled height) at any radius: the column count is the growth
    # discriminator, and many rows is the shape.
    expect_ge "$tag radius keeps full-height rows" "$rr1" 100
    first=$(jq -r '.red_rows[0]' <<<"$f")
    last=$(jq -r '.red_rows[1]' <<<"$f")
    expect_ge "$tag vertical row span" "$((last - first))" 50
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    ctl wait 60 >/dev/null
    ctl look 0 25 >/dev/null || fail "cannot restore the chunk view pitch"
    ensure_chunk_none
}

unconditional_leg() { # tag game_dir
    # The jar draws the radius lattice and the middle cross BEFORE the mode
    # switch (javap of ChunkBoundsRenderer.renderOverlays), so CORNERS and
    # REGIONS show them beside their own shape. radius=0 vs radius=1 is the
    # differential that can fail: before this slice the port ignored radius
    # outside GRID and drew no middle cross there at all.
    local tag=$1 dir=$2 r0 r1 f y_base
    ensure_chunk_mode CORNERS
    # The middle marker must be in view for the yellow assertions.
    aim_middle
    write_chunk_config "$dir" "corners radius zero" 0 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-corners-r0")
    echo "  $tag-corners-r0: $f"
    check_chunk_log 0 true false
    r0=$(jq -r .red <<<"$f")
    write_chunk_config "$dir" "corners radius one" 1 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-corners-r1")
    echo "  $tag-corners-r1: $f"
    check_chunk_log 1 true false
    r1=$(jq -r .red <<<"$f")
    expect_more "$tag corners lattice" "$r1" "$r0"
    y_base=$(jq -r .yellow <<<"$f")
    expect_ge "$tag corners middle yellow" "$y_base" 25
    write_chunk_config "$dir" "corners middle off" 1 false false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-corners-midOff")
    echo "  $tag-corners-midOff: $f"
    check_chunk_log 1 false false
    expect_ratio_below "$tag corners middle off yellow" "$(jq -r .yellow <<<"$f")" "$y_base" 1 4
    ensure_chunk_mode REGIONS
    write_chunk_config "$dir" "regions radius zero" 0 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-regions-r0")
    echo "  $tag-regions-r0: $f"
    check_chunk_log 0 true false
    r0=$(jq -r .red <<<"$f")
    write_chunk_config "$dir" "regions radius one" 1 true false
    ctl wait 100 >/dev/null
    f=$(capture "$tag-regions-r1")
    echo "  $tag-regions-r1: $f"
    check_chunk_log 1 true false
    expect_more "$tag regions lattice" "$(jq -r .red <<<"$f")" "$r0"
    expect_ge "$tag regions middle yellow" "$(jq -r .yellow <<<"$f")" 25
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    ctl wait 60 >/dev/null
    ctl look 0 25 >/dev/null || fail "cannot restore the chunk view pitch"
    ensure_chunk_none
}

check_config_loaded() { # tag field=value
    local tag=$1 want=$2 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: config loaded[^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  $tag parsed config readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "$want" <<<"$got"; then
            phase_fail "$tag config log (selftest): expected $want to be absent, got ${got:-none}"
        fi
    else
        grep -q "$want" <<<"$got" || fail "$tag config log: expected $want, got ${got:-none}"
    fi
}

config_screen_leg() { # tag game_dir
    # The jar's ConfigScreen: /moreoverlays config opens a screen of the mod's
    # own (the pin's mod_screen_open), the middle toggle edits a draft and Save
    # is the jar's only writer (ConfigScreen.save -> ModConfigSpec.save), so
    # the file is asserted before and after it. The widgets are the pin's real
    # ones (mod_api::client::widgets), read back through `ctl ui`, and the
    # parsed `config loaded` line follows the reload poll.
    local tag=$1 dir=$2 ui mid save got category
    mkdir -p "$dir/config/moreoverlays"
    printf 'chunkbounds.middle=true\nlight.hrange=4\nlight.uprange=0\nlight.downrange=0\n' \
        >"$dir/config/moreoverlays/config.cfg"
    ctl wait 40 >/dev/null
    ctl chat "/moreoverlays config" >/dev/null
    ctl wait 5 >/dev/null
    echo "  $tag screen: $(ctl screen | jq -c '{screen, buttons: (.buttons | length)}')"
    [ "$(ctl screen | jq -r .screen)" = mod ] \
        || fail "$tag: /moreoverlays config did not open a mod screen"
    capture "$tag-open"
    ui=$(ctl ui)
    # The screen opens on the jar's first category; the middle row lives on
    # Chunk Boundaries, the second page.
    category=$(jq -r '.widgets[] | select(.label == ">") | .id' <<<"$ui" | head -1)
    [ -n "$category" ] || fail "$tag: no category button: $ui"
    ctl click "$category" >/dev/null
    ctl wait 3 >/dev/null
    ui=$(ctl ui)
    capture "$tag-chunkbounds"
    mid=$(jq -r '.widgets[] | select((.label // "") | startswith("Show Mid Point")) | .id' <<<"$ui" | head -1)
    [ -n "$mid" ] || fail "$tag: no Show Mid Point widget: $ui"
    ctl click "$mid" >/dev/null
    ctl wait 3 >/dev/null
    ui=$(ctl ui)
    save=$(jq -r '.widgets[] | select(.label == "Save") | .id' <<<"$ui" | head -1)
    [ -n "$save" ] || fail "$tag: no Save widget: $ui"
    ctl click "$save" >/dev/null
    ctl wait 40 >/dev/null
    got=$(grep -o 'chunkbounds.middle=[a-z]*' "$dir/config/moreoverlays/config.cfg" | tail -1)
    echo "  $tag file after toggle+save: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        [ "$got" = "chunkbounds.middle=true" ] \
            || phase_fail "$tag: the toggle wrote $got (selftest rejects the real write)"
    else
        [ "$got" = "chunkbounds.middle=false" ] \
            || fail "$tag: expected the saved file to hold chunkbounds.middle=false, got ${got:-none}"
    fi
    check_config_loaded "$tag" chunkbounds.middle=false
    ctl key escape tap >/dev/null
    ctl wait 3 >/dev/null
    echo "  $tag after escape: $(ctl screen | jq -c '{screen}')"
    [ "$(ctl screen | jq -r .screen)" = playing ] \
        || fail "$tag: Escape did not return to the world"
    # The later legs expect the plain light file; the default run changed it.
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' \
        >"$dir/config/moreoverlays/config.cfg"
    ctl wait 40 >/dev/null
}

write_collision_config() { # game_dir [spawn_numbers]
    local dir=$1 numbers=${2:-false}
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "rendersettings.spawn_numbers=$numbers"
    } >"$dir/config/moreoverlays/config.cfg"
}

write_early_config() { # game_dir
    # hrange/up/down 0 scans exactly the player's own cell: the only sample
    # the frame can carry is that cell's.
    local dir=$1
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "light.hrange=0"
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

expect_ratio_above() { # label value total num den
    # value/total >= num/den in the default run; the SELFTEST run requires the
    # inverted reading and rejects the real one.
    if [ "$SELFTEST" = 1 ]; then
        if [ $(( $2 * $5 )) -ge $(( $3 * $4 )) ]; then
            phase_fail "$1: expected the inverted ratio, got $2/$3 >= $4/$5"
        fi
    else
        [ $(( $2 * $5 )) -ge $(( $3 * $4 )) ] || fail "$1: expected $2/$3 >= $4/$5"
    fi
}

expect_same_within() { # label got want tolerance_pct
    # The default run requires the two readings to agree within a small
    # tolerance (frame rasterisation can differ by a few pixels): the jar's
    # spelling must behave like this file's. The SELFTEST run requires them
    # to differ beyond the tolerance and rejects the real agreement.
    local pct=${4:-2} diff bound
    diff=$(( $2 > $3 ? $2 - $3 : $3 - $2 ))
    bound=$(( $3 * pct / 100 + 4 ))
    if [ "$SELFTEST" = 1 ]; then
        [ "$diff" -gt "$bound" ] \
            || phase_fail "$1 (selftest): expected the values to differ beyond $pct%, got $2 ~ $3 (diff $diff <= $bound)"
    else
        [ "$diff" -le "$bound" ] \
            || fail "$1: expected $2 ~ $3 within $pct% (diff $diff > $bound)"
    fi
}

expect_same() { # label got want
    # The default run requires the two readings to agree (the jar's spelling
    # must behave exactly like this file's); the SELFTEST run requires them to
    # differ and rejects the real agreement.
    if [ "$SELFTEST" = 1 ]; then
        [ "$2" -ne "$3" ] || phase_fail "$1 (selftest): expected the values to differ, got $2 == $3"
    else
        [ "$2" -eq "$3" ] || fail "$1: expected $2 == $3"
    fi
}

check_veto_log() { # tag collide liquid
    check_veto_pattern "$1" "collide=$2 liquid=$3"
}

check_veto_pattern() { # tag pattern
    # The last completed pass's veto counters. The pattern is exact where the
    # count is a rule of the scene and a range where the game may add flow
    # cells (the water source's spread state is not our rule).
    local tag=$1 pat=$2 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light pass veto [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed veto readback ($tag): ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if [[ "$got" =~ $pat ]]; then
            phase_fail "$tag veto log (selftest): expected the counters to be absent, got ${got:-none}"
        fi
    else
        [[ "$got" =~ $pat ]] || fail "$tag veto log: expected $pat, got ${got:-none}"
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

check_safe_log() { # safe
    local want=$1 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: light pass veto [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed safe readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "safe=$want" <<<"$got"; then
            phase_fail "earlySafe log (selftest): expected the counter to be absent, got $got"
        fi
    else
        grep -q "safe=$want" <<<"$got" \
            || fail "earlySafe log: expected safe=$want, got ${got:-none}"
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
    ensure_light_on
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
    # At least the water cell is liquid-vetoed; the exact count also sees the
    # source's own spread state (measured 2, the game's fluid bookkeeping, not The pixel differential below is
    # the behaviour proof.
    check_veto_pattern "$tag-water" 'collide=0 liquid=[1-9]'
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
    # The collision half is the rule; the liquid residue of the cleared source
    # is the game's flow bookkeeping (measured liquid=1), and the pixel
    # differential below proves the covered cross was removed.
    check_veto_pattern "$tag-slab" 'collide=[1-9]'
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

write_empty_config() { # game_dir note ignoreLayer
    local dir=$1 note=$2 ignore=$3
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "light.ignoreLayer=$ignore"
    } >"$dir/config/moreoverlays/config.cfg"
}

empty_spawn_leg() { # tag game_dir
    # Runs after collision_leg on its platform (hole A at 6,12, hole B at
    # 10,12, player at 8,8). The jar's ON_GROUND rule (LightScannerVanilla
    # .getSpawnModeAt -> SpawnPlacementTypes.ON_GROUND.isSpawnPositionOk)
    # requires the feet cell AND the headroom to be valid empty-spawn blocks:
    # not a full cube and liquid-free (the pin's isValidEmptySpawnBlock; the
    # signal-source / prevent-tag / burning conjuncts have no host read). The
    # port used to skip every non-replaceable cell instead, so a flower cell
    # (not replaceable, no collision, no fluid) drew nothing where the jar
    # draws its cross.
    local tag=$1 dir=$2 cy dry poppy covered grass rd rp rc rg
    ensure_chunk_none
    ensure_light_on
    cy=$(scan_y)
    echo "  empty-spawn scene: platform y=$cy, player $(ctl state | jq -c '.player.position')"
    ctl look 0 20 >/dev/null || fail "cannot aim at the empty-spawn holes"
    # The plant cells stand on dirt so the flower and short grass are
    # supported (a flower on stone pops off); dirt is a valid spawn surface
    # for the zombie, so the dry baseline still draws both crosses.
    ctl setblock 6 "$((cy - 1))" 12 minecraft:dirt >/dev/null || fail "cannot put dirt under hole A"
    write_empty_config "$dir" "empty-spawn baseline" false
    ctl wait 120 >/dev/null
    dry=$(capture "$tag-dry" light)
    echo "  $tag-dry: $dry"
    rd=$(jq -r .red <<<"$dry")
    expect_ge "$tag-dry red" "$rd" 50
    # Hole A holds a flower: not replaceable, but not a full cube and no
    # fluid, so the jar's empty-spawn test still passes and the cross stays.
    # An oxeye daisy (not a poppy) so the flower's own texture adds no
    # red/green/yellow pixels to the count.
    ctl setblock 6 "$cy" 12 minecraft:oxeye_daisy >/dev/null || fail "cannot place the flower"
    ctl wait 2 >/dev/null
    ctl chat "/moreoverlays placement minecraft:zombie 6 $cy 12" >/dev/null
    ctl wait 120 >/dev/null
    check_placement_field "$tag flower" "minecraft:zombie" 'emptyCell=true emptyAbove=true'
    poppy=$(capture "$tag-flower" light)
    echo "  $tag-flower: $poppy"
    rp=$(jq -r .red <<<"$poppy")
    expect_ratio_above "$tag-flower kept the cross" "$rp" "$rd" 3 4
    # The brief's tall-grass expectation, measured: short grass is a valid
    # empty-spawn cell too (it is replaceable and not a full cube), so it
    # keeps its cross - the artefact wins over the brief.
    ctl setblock 6 "$cy" 12 minecraft:short_grass >/dev/null || fail "cannot place the grass"
    ctl wait 2 >/dev/null
    ctl chat "/moreoverlays placement minecraft:zombie 6 $cy 12" >/dev/null
    ctl wait 120 >/dev/null
    check_placement_field "$tag grass" "minecraft:zombie" 'emptyCell=true'
    grass=$(capture "$tag-grass" light)
    echo "  $tag-grass: $grass"
    rg=$(jq -r .red <<<"$grass")
    expect_ratio_above "$tag-grass kept the cross" "$rg" "$rd" 3 4
    ctl setblock 6 "$cy" 12 minecraft:air >/dev/null || fail "cannot clear the grass"
    # The fluid half of the empty-spawn test, read directly: a waterlogged
    # slab is not a full cube but holds water, so the cell is refused.
    ctl setblock 6 "$cy" 12 "minecraft:oak_slab[type=bottom,waterlogged=true]" >/dev/null \
        || fail "cannot place the waterlogged slab"
    ctl wait 2 >/dev/null
    ctl chat "/moreoverlays placement minecraft:zombie 6 $cy 12" >/dev/null
    ctl wait 2 >/dev/null
    check_placement_field "$tag fluid cell" "minecraft:zombie" 'emptyCell=false emptyAbove=true cellLiquid=true'
    ctl setblock 6 "$cy" 12 minecraft:air >/dev/null || fail "cannot clear the fluid slab"
    # Hole A covered by a full block in the headroom with ignoreLayer on:
    # checkCollision's headroom half is skipped, but the jar's empty-spawn test
    # still reads the cell above, so the cell is refused (the cave spider, 0.5
    # tall, would have fitted the box). The parsed empty counter names the
    # reason.
    ctl setblock 6 "$((cy + 1))" 12 minecraft:stone >/dev/null || fail "cannot cover hole A"
    ctl wait 2 >/dev/null
    ctl chat "/moreoverlays placement minecraft:zombie 6 $cy 12" >/dev/null
    write_empty_config "$dir" "empty-spawn covered headroom" true
    ctl wait 120 >/dev/null
    covered=$(capture "$tag-full-above" light)
    echo "  $tag-full-above: $covered"
    rc=$(jq -r .red <<<"$covered")
    check_placement_field "$tag full above" "minecraft:zombie" 'emptyAbove=false'
    check_veto_pattern "$tag full above" 'empty=[1-9]'
    expect_ratio_below "$tag-full-above removed the covered cross" "$rc" "$rd" 3 4
    ctl setblock 6 "$((cy + 1))" 12 minecraft:air >/dev/null || fail "cannot uncover hole A"
    write_empty_config "$dir" "empty-spawn restored" false
    ctl wait 60 >/dev/null
}

scan_y() {
    # The scanned layer: the floored feet position of the settled player (the
    # scan origin is the jar's `player.blockPosition`, the camera's eye minus
    # its eye height, floored).
    jq -n --argjson py "$(ctl state | jq -r '.player.position[1]')" '$py | floor'
}

early_safe_leg() { # tag game_dir
    # Runs after collision_leg on its platform: hole A at (6, y, 12), hole B at
    # (10, y, 12), the player at (8, y, 8), so the cross legs already proved
    # both holes sit in the sampled box. A waterlogged slab under hole A and a
    # glowstone in its headroom make the jar's below and collision tests refuse
    # it; the block light is tested first, so a lit cell is Safe and its green
    # number is still drawn. Dark, the cell draws nothing (the number renderer
    # skips block light 0), and the same lit hole over solid ground is the
    # positive control.
    local tag=$1 dir=$2 cy over dark control
    ensure_chunk_none
    write_collision_config "$dir" true
    ensure_light_on
    cy=$(scan_y)
    echo "  early-safe scene: platform y=$cy, player $(ctl state | jq -c '.player.position')"
    ctl look 0 20 >/dev/null || fail "cannot aim at the holes"
    ctl setblock 6 "$((cy - 1))" 12 "minecraft:oak_slab[type=bottom,waterlogged=true]" >/dev/null \
        || fail "cannot place the waterlogged below slab"
    ctl setblock 6 "$((cy + 1))" 12 minecraft:glowstone >/dev/null || fail "cannot light the hole"
    ctl wait 120 >/dev/null
    # The parsed counter first: the lit cell must have decided Safe early.
    check_safe_log '[1-9]'
    over=$(capture "$tag-lit-over-liquid" light)
    echo "  $tag-lit-over-liquid: $over"
    expect_ge "$tag-lit-over-liquid green" "$(jq -r .green <<<"$over")" 10
    ctl setblock 6 "$((cy + 1))" 12 minecraft:air >/dev/null || fail "cannot clear the glowstone"
    ctl wait 120 >/dev/null
    dark=$(capture "$tag-dark" light)
    echo "  $tag-dark: $dark"
    expect_zero "$tag-dark green" "$(jq -r .green <<<"$dark")"
    check_below_log 1
    # Positive control: the same lit hole over solid ground.
    ctl setblock 6 "$((cy + 1))" 12 minecraft:glowstone >/dev/null \
        || fail "cannot relight the control hole"
    ctl setblock 6 "$((cy - 1))" 12 minecraft:stone >/dev/null \
        || fail "cannot restore the below stone"
    ctl wait 120 >/dev/null
    control=$(capture "$tag-lit-control" light)
    echo "  $tag-lit-control: $control"
    expect_ge "$tag-lit-control green" "$(jq -r .green <<<"$control")" 10
    ctl setblock 6 "$((cy + 1))" 12 minecraft:air >/dev/null \
        || fail "cannot clear the control glowstone"
}

write_scale_config() { # game_dir note key value [spawn_numbers]
    # A fresh file per phase; the note changes the length so the live reload's
    # stamp poll adopts every rewrite even at the same millisecond.
    local dir=$1 note=$2 key=$3 value=$4 numbers=${5:-false}
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "rendersettings.spawn_numbers=$numbers"
        if [ -n "$key" ]; then echo "$key=$value"; fi
    } >"$dir/config/moreoverlays/config.cfg"
}

check_scale_log() { # number_scale line_width
    local want="spawn_number_scale=$1 spawn_line_width=$2" got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'spawn_number_scale=[0-9.]* spawn_line_width=[0-9.]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed scale/width readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if [ "$got" = "$want" ]; then
            phase_fail "scale/width log (selftest): expected the values to be absent, got $got"
        fi
    else
        [ "$got" = "$want" ] || fail "scale/width log: expected $want, got ${got:-none}"
    fi
}

check_width_ceiling() {
    # The parsed width when the file holds the jar's own max literal
    # (1.7976931348623157E308): the platform's f32 ceiling, saturated. The
    # exact decimal spelling is the runtime's Display, so this asserts the
    # magnitude (nothing else can read that large) rather than re-spelling it.
    local got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'spawn_line_width=[0-9.]*' "$GAME_LOG" 2>/dev/null | tail -1 | cut -d= -f2)
    echo "  parsed line-width ceiling readback: ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if awk -v v="$got" 'BEGIN { exit !(v >= 3.4e38) }'; then
            phase_fail "width ceiling log (selftest): expected the ceiling to be absent, got $got"
        fi
    else
        awk -v v="$got" 'BEGIN { exit !(v >= 3.4e38) }' \
            || fail "width ceiling log: expected the f32 ceiling, got ${got:-none}"
    fi
}


scale_width_leg() { # tag game_dir
    # Runs after early_safe_leg on its platform. Hole A is relit from the
    # headroom so number mode draws a green digit there; the same frame is
    # captured at the jar's default spawn_number_scale (0.07) and at its
    # declared max (0.5): a bigger scale is a bigger glyph and more green
    # pixels. Cross mode then captures the dark crosses at the default
    # spawn_line_width (2.0) and at 8.0: a wider line covers more pixels.
    # The parsed `config loaded` line names the adopted values each time.
    local tag=$1 dir=$2 cy frame n0 n1 n2 n64 r0 r1
    ensure_chunk_none
    cy=$(scan_y)
    ctl look 0 20 >/dev/null || fail "cannot aim at the scale holes"
    ctl setblock 6 "$((cy + 1))" 12 minecraft:glowstone >/dev/null \
        || fail "cannot light the scale hole"
    ensure_light_on
    write_scale_config "$dir" "number scale default" "" "" true
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-number-scale-default" light)
    echo "  $tag-number-scale-default: $frame"
    n0=$(jq -r .green <<<"$frame")
    check_scale_log 0.07 2
    write_scale_config "$dir" "number scale max" rendersettings.spawn_number_scale 0.5 true
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-number-scale-max" light)
    echo "  $tag-number-scale-max: $frame"
    n1=$(jq -r .green <<<"$frame")
    check_scale_log 0.5 2
    expect_more "$tag-number-scale" "$n1" "$n0"
    # The jar's number renderer never reads spawn_line_width (it draws the
    # string with its Font), so the same lit frame keeps its green count at 2
    # and at 64; the cross phases below still grow with the width.
    write_scale_config "$dir" "number width default" "" "" true
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-number-width-2" light)
    echo "  $tag-number-width-2: $frame"
    n2=$(jq -r .green <<<"$frame")
    check_scale_log 0.07 2
    write_scale_config "$dir" "number width 64" rendersettings.spawn_line_width 64 true
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-number-width-64" light)
    echo "  $tag-number-width-64: $frame"
    n64=$(jq -r .green <<<"$frame")
    check_scale_log 0.07 64
    expect_ge "$tag-number-width-64 green" "$n64" 10
    expect_same_within "$tag-number-width" "$n64" "$n2" 2
    # Crosses only exist for non-Safe cells: the glowstone that lit the
    # number leg also lights the neighbouring hole, so it is cleared and a
    # whole pass is waited out before counting crosses.
    ctl setblock 6 "$((cy + 1))" 12 minecraft:air >/dev/null \
        || fail "cannot clear the scale hole light"
    ensure_light_on
    write_scale_config "$dir" "line width default" "" ""
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-width-default" light)
    echo "  $tag-width-default: $frame"
    r0=$(jq -r .red <<<"$frame")
    check_scale_log 0.07 2
    write_scale_config "$dir" "line width wide" rendersettings.spawn_line_width 8
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-width-wide" light)
    echo "  $tag-width-wide: $frame"
    r1=$(jq -r .red <<<"$frame")
    check_scale_log 0.07 8
    expect_more "$tag-line-width" "$r1" "$r0"
    write_scale_config "$dir" "restore" "" ""
    ctl wait 60 >/dev/null
}

line_width_range_leg() { # tag game_dir
    # The jar declares spawn_line_width in [0.0, f64::MAX] (Config.class:
    # defineInRange(name, 2.0, 0.0, 1.7976931348623157E308)); the port used to
    # cap both the config and the drawn width at 16 px. The config now takes the
    # jar's whole range (its max literal saturates at the platform's f32) and
    # the draw uses the measured bound: the same frame at the old cap and at the
    # jar max must grow, a moderate width past the old cap grows too, and a
    # negative value is the jar's 0.0 floor - each read back from the parsed
    # `config loaded` line.
    local tag=$1 dir=$2 frame r16 rmax r64
    ensure_chunk_none
    ctl look 0 20 >/dev/null || fail "cannot aim at the width cells"
    ensure_light_on
    write_scale_config "$dir" "line width old cap" rendersettings.spawn_line_width 16
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-width-16" light)
    echo "  $tag-width-16: $frame"
    r16=$(jq -r .red <<<"$frame")
    check_scale_log 0.07 16
    write_scale_config "$dir" "line width jar max" \
        rendersettings.spawn_line_width 1.7976931348623157E308
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-width-max" light)
    echo "  $tag-width-max: $frame"
    rmax=$(jq -r .red <<<"$frame")
    check_width_ceiling
    expect_more "$tag-width-max" "$rmax" "$r16"
    write_scale_config "$dir" "line width 64" rendersettings.spawn_line_width 64
    ctl wait 120 >/dev/null
    frame=$(capture "$tag-width-64" light)
    echo "  $tag-width-64: $frame"
    r64=$(jq -r .red <<<"$frame")
    check_scale_log 0.07 64
    expect_more "$tag-width-64" "$r64" "$r16"
    write_scale_config "$dir" "line width jar min" rendersettings.spawn_line_width -5
    ctl wait 120 >/dev/null
    check_scale_log 0.07 0
    write_scale_config "$dir" "restore" "" ""
    ctl wait 60 >/dev/null
}

write_number_colour_config() { # game_dir note save_level
    # Number mode with an explicit save level: the note changes the length so
    # the live reload's stamp poll adopts every rewrite.
    local dir=$1 note=$2 sl=$3
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "light.saveLevel=$sl"
        echo "rendersettings.spawn_numbers=true"
    } >"$dir/config/moreoverlays/config.cfg"
}

read_number_colours() { # tag -> NR NG NY
    local tag=$1 f
    f=$(capture "$tag" light)
    echo "  $tag: $f"
    NR=$(jq -r .red <<<"$f")
    NG=$(jq -r .green <<<"$f")
    NY=$(jq -r .yellow <<<"$f")
}

number_colour_leg() { # tag game_dir
    # The number renderer's colour per spawn mode (NumberOverlayRenderer,
    # javap of the cached jar): block light >= saveLevel -> spawn_safe_color,
    # else sky >= saveLevel -> spawn_night_color, else spawn_always_color.
    # A glowstone (the light source the earlier legs already prove) lights the
    # cells around it; saveLevel 15 keeps every lit cell below the save level,
    # so with no sky light in the sealed room they are ALWAYS (red) and on the
    # open surface (sky 15) NIGHT (yellow); saveLevel 1 turns them all SAFE
    # (green). Each pair is asserted as a differential: the colour that should
    # appear grows and the one that should vanish falls, so the light block's
    # own texture cannot carry an assertion. The F7 line names the renderer.
    local tag=$1 dir=$2
    local r_a g_a r_b g_b y_c g_c y_d g_d
    light_scene
    ctl look 0 40 >/dev/null || fail "cannot aim at the sealed number cells"
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot light the sealed number cells"
    write_number_colour_config "$dir" "number colour always" 15
    ctl wait 120 >/dev/null
    ensure_light_off
    ensure_light_on
    check_light_mode NUMBER
    read_number_colours "$tag-number-always"
    r_a=$NR; g_a=$NG
    expect_ge "$tag number always red" "$r_a" 25
    expect_zero "$tag number always green" "$g_a"
    write_number_colour_config "$dir" "number colour safe in the dark room" 1
    ctl wait 120 >/dev/null
    ensure_light_off
    ensure_light_on
    check_light_mode NUMBER
    read_number_colours "$tag-number-safe-dark"
    r_b=$NR; g_b=$NG
    expect_ge "$tag number safe dark green" "$g_b" 25
    expect_more "$tag number safe dark green grew" "$g_b" "$g_a"
    expect_ratio_below "$tag number always red fell" "$r_b" "$r_a" 1 4
    # The open surface: the same block light under sky 15 is the NIGHT mode.
    scene
    ctl look 0 35 >/dev/null || fail "cannot aim at the surface number cells"
    ctl setblock 8 69 10 minecraft:glowstone >/dev/null || fail "cannot light the surface number cells"
    write_number_colour_config "$dir" "number colour night" 15
    ctl wait 120 >/dev/null
    ensure_light_off
    ensure_light_on
    check_light_mode NUMBER
    read_number_colours "$tag-number-night"
    y_c=$NY; g_c=$NG
    expect_ge "$tag number night yellow" "$y_c" 25
    expect_zero "$tag number night green" "$g_c"
    write_number_colour_config "$dir" "number colour safe on the surface" 1
    ctl wait 120 >/dev/null
    ensure_light_off
    ensure_light_on
    check_light_mode NUMBER
    read_number_colours "$tag-number-safe-surface"
    y_d=$NY; g_d=$NG
    expect_ge "$tag number safe surface green" "$g_d" 25
    expect_more "$tag number safe surface green grew" "$g_d" "$g_c"
    expect_more "$tag number night yellow fell" "$y_c" "$y_d"
    # Back to the plain file the following legs expect.
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    ctl wait 60 >/dev/null
}

write_number_cell_config() { # game_dir note hrange save_level
    # Number mode with an explicit save level and width: the note changes the
    # length so the live reload's stamp poll adopts every rewrite.
    local dir=$1 note=$2 h=$3 sl=$4
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=$h"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "light.saveLevel=$sl"
        echo "rendersettings.spawn_numbers=true"
    } >"$dir/config/moreoverlays/config.cfg"
}

number_field() { # name
    # One field of the last completed number pass line.
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: number pass [^"]*' "$GAME_LOG" 2>/dev/null | tail -1 \
        | grep -o "$1=[0-9]*" | cut -d= -f2
}

check_number_field() { # name pattern
    local name=$1 want=$2 got
    got=$(number_field "$name")
    echo "  parsed number pass $name: ${got:-none} (want $want)"
    if [ "$SELFTEST" = 1 ]; then
        if [[ "$got" =~ $want ]]; then
            phase_fail "number pass $name (selftest): expected $want to be absent, got $got"
        fi
    else
        [[ "$got" =~ $want ]] || fail "number pass $name: expected $want, got ${got:-none}"
    fi
}

check_number_scan_log() { # hrange cells
    local h=$1 cells=$2 got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o 'moreoverlays: number scan [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed number scan readback (hrange $h): ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if grep -q "cells=$cells" <<<"$got"; then
            phase_fail "number scan hrange$h log (selftest): expected the volume to be absent, got $got"
        fi
    else
        grep -q "cells=$cells" <<<"$got" \
            || fail "number scan hrange$h log: expected cells=$cells, got ${got:-none}"
    fi
}

number_cell_leg() { # tag game_dir
    # The number renderer's own cell set (NumberOverlayRenderer, javap): its
    # box is the full hrange square with no behind clamp, and a cell draws when
    # the block below has a sturdy top face, the cell is not full, and block
    # light != 0 or the scanner cached the cell - without checkCollision, the
    # below tests or the placement gate.
    local tag=$1 dir=$2 f r0 g0 g1
    ensure_chunk_none
    light_scene
    write_number_cell_config "$dir" "number own box" 6 15
    # The F7 readback names the renderer of the config loaded at the press:
    # let the live-reload poll adopt the rewritten file first.
    ctl wait 40 >/dev/null
    ensure_light_off
    ensure_light_on
    check_light_mode NUMBER
    # 1. The box: a flat view clamps the scanner behind the player, the number
    # renderer keeps hrange on every side (13x13 vs 13x12 at hrange 6).
    ctl look 0 20 >/dev/null || fail "cannot aim flat at the number box"
    ctl wait 100 >/dev/null
    check_scan_log 6 156
    check_number_scan_log 6 169
    # 2. A dark cell the scanner cached draws the digit 0.
    write_number_cell_config "$dir" "number zero cells" 4 15
    ctl look 0 60 >/dev/null || fail "cannot aim down at the number cells"
    ctl wait 100 >/dev/null
    check_number_field zero '[1-9]'
    f=$(capture "$tag-zero" light)
    echo "  $tag-zero: $f"
    r0=$(jq -r .red <<<"$f")
    expect_ge "$tag-zero red" "$r0" 25
    g0=$(number_field glyphs)
    # 3. Lit cells under full ceilings: the scanner vetoes covered cells (the
    # collision-slab leg proves the cross disappears), the number renderer does
    # not run that test and draws their digits. Four ceilings two blocks clear
    # of the player's own box (a block inside it pushes the player and restarts
    # the pass), and no parsed veto counter here: the light pass restarts with
    # the camera in this scene, so the number pass's own counts are the signal.
    ctl setblock 6 52 6 minecraft:glowstone >/dev/null || fail "cannot place ceiling 1"
    ctl setblock 10 52 6 minecraft:glowstone >/dev/null || fail "cannot place ceiling 2"
    ctl setblock 6 52 10 minecraft:glowstone >/dev/null || fail "cannot place ceiling 3"
    ctl setblock 10 52 10 minecraft:glowstone >/dev/null || fail "cannot place ceiling 4"
    ctl wait 100 >/dev/null
    g1=$(number_field glyphs)
    echo "  number glyphs: dark $g0 -> ceiling-lit $g1"
    expect_more "$tag-number-ceiling glyphs" "$g1" "$g0"
    f=$(capture "$tag-ceiling" light)
    echo "  $tag-ceiling: $f"
    expect_more "$tag-number-ceiling red" "$(jq -r .red <<<"$f")" "$r0"
    ctl setblock 6 52 6 minecraft:air >/dev/null || fail "cannot clear ceiling 1"
    ctl setblock 10 52 6 minecraft:air >/dev/null || fail "cannot clear ceiling 2"
    ctl setblock 6 52 10 minecraft:air >/dev/null || fail "cannot clear ceiling 3"
    ctl setblock 10 52 10 minecraft:air >/dev/null || fail "cannot clear ceiling 4"
    ctl wait 60 >/dev/null
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    ctl wait 60 >/dev/null
}

origin_field() {
    # x y z of the last number scan line: the parsed origin of the number
    # renderer's box.
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: number scan [^"]*' "$GAME_LOG" 2>/dev/null | tail -1 \
        | sed -n 's/.*origin=\(-*[0-9][0-9]*\),\(-*[0-9][0-9]*\),\(-*[0-9][0-9]*\).*/\1 \2 \3/p'
}

check_number_origin() { # tag
    # The jar centres the number box on player.blockPosition() - the floor of
    # the FEET position (javap offsets 87-126) - while the port used the
    # scanner's camera-derived cell (the eye's floor minus one).
    local got want
    got=$(origin_field)
    want=$(ctl state | jq -r '.player.position | map(floor) | join(" ")')
    echo "  parsed number origin: ${got:-none} (player block position: $want)"
    if [ "$SELFTEST" = 1 ]; then
        [ "${got:-none}" != "$want" ] \
            || phase_fail "number origin (selftest): expected the origin to differ from the player block, got $got"
    else
        [ "$got" = "$want" ] \
            || fail "number origin: expected the player's block position '$want', got '${got:-none}'"
    fi
}

number_origin_leg() { # tag game_dir
    # NumberOverlayRenderer.renderOverlays reads Minecraft.player and centres
    # its box on Player.blockPosition() (javap offsets 87-126). A bottom slab
    # under the player lifts the feet to y = .5, so the eye crosses a block
    # boundary and the camera-derived cell reads one block above the feet cell.
    local tag=$1 dir=$2 py fy ey f drawn
    ensure_chunk_none
    light_scene
    # Stand the player off the target cell first: a setblock in the player's own
    # cell is refused (slice 9, run 50499977154).
    ctl tp 8 51 12 >/dev/null || fail "cannot step off the slab cell"
    ctl setblock 8 51 8 "minecraft:oak_slab[type=bottom]" >/dev/null || fail "cannot place the slab"
    ctl tp 8 51.5 8 >/dev/null || fail "cannot stand on the slab"
    ctl wait 40 >/dev/null
    write_number_cell_config "$dir" "number origin" 4 15
    ctl wait 40 >/dev/null
    ensure_light_off
    ensure_light_on
    check_light_mode NUMBER
    ctl look 0 60 >/dev/null || fail "cannot aim down at the origin cells"
    ctl wait 60 >/dev/null
    py=$(ctl state | jq -r '.player.position[1]')
    fy=$(jq -n --argjson y "$py" '$y | floor')
    ey=$(jq -n --argjson y "$py" '(($y + 1.62) | floor) - 1')
    echo "  origin scene: player y=$py feet cell=$fy camera-derived cell=$ey"
    # The pose must discriminate the two rules, or the equality below is vacuous.
    [ "$fy" -ne "$ey" ] || fail "the slab pose does not cross the eye boundary: both cells are $fy"
    check_number_origin "$tag-origin"
    # On the slab the scanner's own origin is one block above the number box
    # (that is the defect this leg pins), so its cache holds none of the number
    # cells; a ceiling glowstone gives them block light, which the number
    # renderer draws without the cache.
    ctl setblock 8 55 8 minecraft:glowstone >/dev/null || fail "cannot light the origin cells"
    drawn=0
    for _ in $(seq 1 20); do
        drawn=$(number_field drawn)
        [ "${drawn:-0}" -gt 0 ] && break
        ctl wait 10 >/dev/null
    done
    f=$(capture "$tag-origin" light)
    echo "  $tag-origin: $f"
    expect_ge "$tag-origin red" "$(jq -r .red <<<"$f")" 25
    ctl setblock 8 55 8 minecraft:air >/dev/null || fail "cannot clear the origin glowstone"
    ctl setblock 8 51 8 minecraft:air >/dev/null || fail "cannot clear the slab"
    ctl tp 8 51 8 >/dev/null || fail "cannot return to the room floor"
    ctl wait 20 >/dev/null
}

scan_origin_field() {
    # x y z of the last light scan line: the parsed origin of the scanner's box.
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: light scan [^"]*' "$GAME_LOG" 2>/dev/null | tail -1 \
        | sed -n 's/.*origin=\(-*[0-9][0-9]*\),\(-*[0-9][0-9]*\),\(-*[0-9][0-9]*\).*/\1 \2 \3/p'
}

check_scan_origin() { # tag
    # LightScannerBase.update floors the FEET position (javap: getX/getY/getZ
    # then Math.floor) and centres its box there; the port used the eye's cell
    # minus one, which on a slab reads one block higher.
    local got want
    got=$(scan_origin_field)
    want=$(ctl state | jq -r '.player.position | map(floor) | join(" ")')
    echo "  parsed light scan origin: ${got:-none} (player block position: $want)"
    if [ "$SELFTEST" = 1 ]; then
        [ "${got:-none}" != "$want" ] \
            || phase_fail "light scan origin (selftest): expected the origin to differ from the player block, got $got"
    else
        [ "$got" = "$want" ] \
            || fail "light scan origin: expected the player's block position '$want', got '${got:-none}'"
    fi
}

scan_origin_leg() { # tag game_dir
    # A bottom slab under the player lifts the feet to y = .5, so the eye
    # crosses a block boundary and the old eye-derived cell reads one above the
    # feet cell. The parsed `light scan … origin=` is the readback.
    local tag=$1 dir=$2 py fy ey f
    ensure_chunk_none
    light_scene
    ctl tp 8 51 12 >/dev/null || fail "cannot step off the slab cell"
    ctl setblock 8 51 8 "minecraft:oak_slab[type=bottom]" >/dev/null || fail "cannot place the slab"
    ctl tp 8 51.5 8 >/dev/null || fail "cannot stand on the slab"
    ctl wait 40 >/dev/null
    write_scan_config "$dir" 4 ""
    ctl wait 40 >/dev/null
    ensure_light_off
    ensure_light_on
    check_light_mode CROSS
    ctl wait 60 >/dev/null
    py=$(ctl state | jq -r '.player.position[1]')
    fy=$(jq -n --argjson y "$py" '$y | floor')
    ey=$(jq -n --argjson y "$py" '(($y + 1.62) | floor) - 1')
    echo "  scan origin scene: player y=$py feet cell=$fy eye-derived cell=$ey"
    # The pose must discriminate the two rules, or the equality below is vacuous.
    [ "$fy" -ne "$ey" ] || fail "the slab pose does not cross the eye boundary: both cells are $fy"
    check_scan_origin "$tag-origin"
    f=$(capture "$tag-origin" light)
    echo "  $tag-origin: $f"
    expect_ge "$tag-origin red" "$(jq -r .red <<<"$f")" 25
    ctl setblock 8 51 8 minecraft:air >/dev/null || fail "cannot clear the slab"
    ctl tp 8 51 8 >/dev/null || fail "cannot return to the room floor"
    ctl wait 20 >/dev/null
}

write_cadence_config() { # game_dir note interval
    # The scan cadence leg's file: the sealed room's small volume plus one
    # update interval. The note changes the length so the live reload's stamp
    # poll adopts every rewrite even at the same millisecond.
    local dir=$1 note=$2 iv=$3
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "light.update_interval_frames=$iv"
        echo "rendersettings.spawn_numbers=false"
    } >"$dir/config/moreoverlays/config.cfg"
}

safe_field() {
    # The parsed safe count of the last completed light pass (empty: none yet).
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: light pass veto [^"]*' "$GAME_LOG" 2>/dev/null | tail -1 \
        | grep -o 'safe=[0-9]*' | cut -d= -f2
}

probe() { # label
    # The player's position and the last completed pass beside each phase, so
    # an unstable scene names what moved instead of only failing a count.
    local line
    GAME_LOG=${SOCK%.sock}.log
    line=$(grep -o 'moreoverlays: light pass veto [^"]*' "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  probe $1: pos=$(ctl state 2>/dev/null | jq -c '.player.position' 2>/dev/null) last=[${line:-none}]"
}

wait_safe_above() { # base max_ticks -> last parsed safe (still base on timeout)
    # The frame rate is the limit here, not the ticks: under llvmpipe the
    # harness renders at roughly one frame a second, so a pass may not run at
    # all inside a short tick window. A bounded wait for the parsed value to
    # rise is the honest form of "the scan ran again".
    local base=${1:-0} max=$2 spent=0 got
    got=$(safe_field)
    while [ "$spent" -lt "$max" ] && { [ -z "$got" ] || [ "$got" -le "$base" ]; }; do
        ctl wait 5 >/dev/null
        spent=$((spent + 5))
        got=$(safe_field)
    done
    echo "${got:-}"
}

cadence_leg() { # tag game_dir
    # The scan's update cadence (LightOverlayHandler.onClientTick, javap of the
    # cached jar): the scanner updates on every max(1,
    # light.update_interval_frames)th client tick (and at once on a block move
    # or a yaw turn wider than 15 degrees). The parsed pass line's safe count
    # is the readback; the sealed room is dark, so the ceiling glowstone is
    # the only thing that can raise it. F7 resets the jar's tick counter, so
    # the interval's phase is known from each press.
    local tag=$1 dir=$2 s0 s1 s2 s3 s4
    ensure_chunk_none
    light_scene
    ctl look 0 60 >/dev/null || fail "cannot aim down at the cadence cells"
    write_cadence_config "$dir" "cadence interval one" 1
    ctl wait 40 >/dev/null
    ensure_light_off
    ensure_light_on
    ctl wait 20 >/dev/null
    s0=$(safe_field)
    echo "  $tag interval=1 baseline safe=${s0:-none}"
    probe "$tag interval=1 baseline"
    expect_zero "$tag interval=1 baseline" "${s0:-0}"
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the cadence glowstone"
    s1=$(wait_safe_above "${s0:-0}" 60)
    echo "  $tag interval=1 after the wait safe=${s1:-none}"
    expect_more "$tag interval=1 safe rose" "${s1:-0}" "${s0:-0}"
    # Let the light settle and take the stable value the interval-200 half must converge to.
    ctl wait 40 >/dev/null
    s1=$(safe_field)
    echo "  $tag interval=1 settled safe=${s1:-none}"
    probe "$tag interval=1 settled"
    capture "$tag-interval1" light >/dev/null
    # A long interval, not 20: under llvmpipe a frame takes about a second
    # (20 ticks), so a 6-tick window after a =20 rewrite could hold no frame at
    # all and the "unchanged" assertion could not fail. At =200 the 30-tick
    # window below is guaranteed to hold a frame (if the scan ignored the
    # interval it would refresh there) while the next due tick is still far.
    write_cadence_config "$dir" "cadence interval two hundred" 200
    # The ceiling cell goes back to STONE, never air: the room sits under a
    # water body, and an open ceiling floods the layer and pushes the player
    # (measured: pos drifted 8,8 -> 5.5,5.9 with liquid counts rising).
    ctl setblock 8 56 8 minecraft:stone >/dev/null || fail "cannot seal the cadence ceiling"
    ctl wait 40 >/dev/null
    ensure_light_off
    ensure_light_on
    ctl wait 2 >/dev/null
    # A capture forces a frame, so the pass the F7 enable owed has completed
    # before the baseline is read: the next pass is the interval's own.
    capture "$tag-interval200-baseline" light >/dev/null
    s2=$(safe_field)
    echo "  $tag interval=200 baseline safe=${s2:-none}"
    probe "$tag interval=200 baseline"
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the cadence glowstone again"
    ctl wait 30 >/dev/null
    s3=$(safe_field)
    echo "  $tag interval=200 after 30 ticks safe=${s3:-none}"
    probe "$tag interval=200 after 30 ticks"
    expect_same "$tag interval=200 safe unchanged" "${s3:-0}" "${s2:-0}"
    s4=$(wait_safe_above "${s2:-0}" 260)
    echo "  $tag interval=200 converged safe=${s4:-none}"
    probe "$tag interval=200 converged"
    expect_more "$tag interval=200 converged" "${s4:-0}" "${s2:-0}"
    expect_same "$tag converged to the interval-1 value" "${s4:-0}" "${s1:-0}"
    capture "$tag-interval200" light >/dev/null
    ctl setblock 8 56 8 minecraft:stone >/dev/null || fail "cannot seal the cadence ceiling"
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    # The file poll itself runs on the live interval (200), so give it a full
    # interval to adopt the plain file before the next leg reads the config.
    ctl wait 220 >/dev/null
}

write_pause_config() { # game_dir note
    # The pause-gate leg's file: a one-tick cadence, so a scan that is not
    # gated would update on the very next tick, plus the small window and the
    # cross renderer.
    local dir=$1 note=$2
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "# $note"
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "light.update_interval_frames=1"
        echo "rendersettings.spawn_numbers=false"
    } >"$dir/config/moreoverlays/config.cfg"
}

pause_readback_line() {
    # The last parsed pause-gate readback, counter included.
    GAME_LOG=${SOCK%.sock}.log
    grep -o 'moreoverlays: light pause screen=[a-z_]* paused=[a-z]* ticks=[0-9]*' "$GAME_LOG" 2>/dev/null | tail -1
}

check_pause_line() { # want_screen want_paused
    # The parsed pause-gate readback: the topmost screen id the client
    # reports and whether the jar's `isPauseScreen` test pauses the scan.
    local want="moreoverlays: light pause screen=$1 paused=$2" full got
    full=$(pause_readback_line)
    got=${full% ticks=*}
    echo "  parsed pause-gate readback: ${full:-none} (want $1/$2)"
    if [ "$SELFTEST" = 1 ]; then
        [ "$got" != "$want" ] \
            || phase_fail "pause-gate log (selftest): expected $1/$2 to be absent"
    else
        [ "$got" = "$want" ] || fail "pause-gate log: expected $1/$2, got ${full:-none}"
    fi
}

pause_ticks() {
    # The jar's clientTickCounter at the last pause-gate readback: it advances
    # only while the overlay is enabled and no pause screen is open.
    local full
    full=$(pause_readback_line)
    if [ -n "$full" ]; then echo "${full##*ticks=}"; else echo ""; fi
}

wait_safe_equal() { # want max_ticks -> last parsed safe (not want on timeout)
    local want=$1 max=$2 spent=0 got
    got=$(safe_field)
    while [ "$spent" -lt "$max" ] && [ "${got:-x}" != "$want" ]; do
        ctl wait 5 >/dev/null
        spent=$((spent + 5))
        got=$(safe_field)
    done
    echo "${got:-}"
}

pause_gate_leg() { # tag game_dir
    # The jar's pause test is the open SCREEN, not the applied pause state:
    # `LightOverlayHandler.onClientTick` returns while
    # `client.screen != null && client.screen.isPauseScreen()`.
    # With a one-tick cadence the parsed safe count is the readback: a
    # ceiling glowstone raises it as soon as a scan runs. While the pause
    # menu is open the scan must not run; with the creative inventory open
    # (AbstractContainerScreen overrides isPauseScreen false at 26.4.1) it must.
    local tag=$1 dir=$2 s0 s1 s2 s3 s4 t_pause_in t_pause_out t_inv_in t_inv_out
    ensure_chunk_none
    light_scene
    ctl look 0 60 >/dev/null || fail "cannot aim down at the pause-gate cells"
    write_pause_config "$dir" "pause gate one tick"
    ctl wait 40 >/dev/null
    ensure_light_off
    ensure_light_on
    ctl wait 20 >/dev/null
    s0=$(safe_field)
    echo "  $tag baseline safe=${s0:-none}"
    probe "$tag baseline"
    expect_zero "$tag baseline" "${s0:-0}"
    # 1. The pause menu: no scan while it is open.
    ctl key escape tap >/dev/null || fail "cannot open the pause menu"
    ctl wait 5 >/dev/null
    echo "  $tag ctl screen after escape: $(ctl screen | jq -c '{screen}')"
    check_pause_line paused true
    t_pause_in=$(pause_ticks)
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the pause-gate glowstone"
    echo "  $tag ceiling while paused: $(ctl block 8 56 8 2>/dev/null | jq -c '.block' 2>/dev/null)"
    ctl wait 60 >/dev/null
    s1=$(safe_field)
    echo "  $tag paused safe=${s1:-none}"
    probe "$tag paused"
    expect_same "$tag safe unchanged while paused" "${s1:-0}" "${s0:-0}"
    capture "$tag-paused" light >/dev/null
    # 2. Closing it lets the next pass see the glowstone.
    ctl key escape tap >/dev/null || fail "cannot close the pause menu"
    ctl wait 5 >/dev/null
    check_pause_line none false
    t_pause_out=$(pause_ticks)
    echo "  $tag pause ticks: entry=${t_pause_in:-none} exit=${t_pause_out:-none}"
    expect_same "$tag pause ticks entry/exit (the gate kept the counter still)" \
        "${t_pause_in:-0}" "${t_pause_out:-0}"
    s2=$(wait_safe_above "${s1:-0}" 120)
    echo "  $tag after closing safe=${s2:-none}"
    probe "$tag after closing"
    expect_more "$tag safe rose after closing" "${s2:-0}" "${s0:-0}"
    capture "$tag-closed" light >/dev/null
    # 3. The inventory is not a pause screen: the same placement raises the
    # count with it open. (Creative mode opens the creative screen.)
    ctl setblock 8 56 8 minecraft:stone >/dev/null || fail "cannot seal the pause-gate ceiling"
    s3=$(wait_safe_equal 0 120)
    echo "  $tag inventory baseline safe=${s3:-none}"
    ctl key e tap >/dev/null || fail "cannot open the inventory"
    ctl wait 5 >/dev/null
    echo "  $tag ctl screen after e: $(ctl screen | jq -c '{screen}')"
    check_pause_line creative false
    t_inv_in=$(pause_ticks)
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the inventory glowstone"
    s4=$(wait_safe_above "${s3:-0}" 120)
    echo "  $tag inventory safe=${s4:-none}"
    probe "$tag inventory"
    expect_more "$tag safe rose with the inventory open" "${s4:-0}" "${s3:-0}"
    capture "$tag-inventory" light >/dev/null
    ctl key e tap >/dev/null || fail "cannot close the inventory"
    ctl wait 5 >/dev/null
    check_pause_line none false
    t_inv_out=$(pause_ticks)
    echo "  $tag inventory ticks: entry=${t_inv_in:-none} exit=${t_inv_out:-none}"
    expect_more "$tag inventory ticks rose (the counter ran)" "${t_inv_out:-0}" "${t_inv_in:-0}"
    ctl setblock 8 56 8 minecraft:stone >/dev/null || fail "cannot seal the inventory ceiling"
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    ctl wait 40 >/dev/null
}

check_one() { # label value want (0 = expect zero, N = expect >= N, - = skip)
    case "$3" in
        -) ;;
        0) expect_zero "$1" "$2" ;;
        *) expect_ge "$1" "$2" "$3" ;;
    esac
}

check_frame() { # tag red green yellow blue (each 0 = zero, N = >= N, - = skip)
    local tag=$1 counts
    counts=$(capture "$tag" light)
    echo "  $tag: $counts"
    check_one "$tag red" "$(jq -r .red <<<"$counts")" "$2"
    check_one "$tag green" "$(jq -r .green <<<"$counts")" "$3"
    check_one "$tag yellow" "$(jq -r .yellow <<<"$counts")" "$4"
    check_one "$tag blue" "$(jq -r .blue <<<"$counts")" "$5"
}

check_colour_log() { # key=0xVALUE
    local want=$1 key=${1%%=*} got
    GAME_LOG=${SOCK%.sock}.log
    got=$(grep -o "$key=0x[0-9A-F]*" "$GAME_LOG" 2>/dev/null | tail -1)
    echo "  parsed colour readback ($key): ${got:-none}"
    if [ "$SELFTEST" = 1 ]; then
        if [ "$got" = "$want" ]; then
            phase_fail "$key log (selftest): expected the value to be absent, got $got"
        fi
    else
        [ "$got" = "$want" ] || fail "$key log: expected $want, got ${got:-none}"
    fi
}

write_colour_config() { # game_dir key value
    # Every rewrite changes the file's length, so the live reload's stamp poll
    # adopts it even when the mtime has the same millisecond.
    local dir=$1 key=$2 value=$3
    mkdir -p "$dir/config/moreoverlays"
    {
        echo "light.hrange=4"
        echo "light.uprange=0"
        echo "light.downrange=0"
        echo "rendersettings.spawn_numbers=false"
        if [ -n "$key" ]; then echo "$key=$value"; fi
    } >"$dir/config/moreoverlays/config.cfg"
}

colour_leg() { # tag game_dir
    # The two remaining spawn colours as pixels. In the sealed dark room every
    # spawnable cell is "spawns always" (block 0, sky 0), so its cross takes
    # render_spawnAlwaysColor; on the open surface every cell is "spawns at
    # night" (block 0, sky 15), so its cross takes render_spawnNColor. Each
    # colour is first proved through the port's own key, then through the jar's
    # TOML path alone (a pack carrying the Java mod's values), then the default
    # file is the differential: the jar colour is back and no blue is left.
    local tag=$1 dir=$2
    local SOCK=$TMP/moreoverlays-$tag.sock
    write_colour_config "$dir" render_spawnAlwaysColor 0x0000FF
    launch "$GAME" "MoreOverlaysColour$tag" "$dir" || fail "cannot launch the colour game"
    light_scene
    tap_f7
    ctl wait 20 >/dev/null
    check_frame "$tag-always-port" 0 0 0 25
    check_colour_log render_spawnAlwaysColor=0x0000FF
    write_colour_config "$dir" rendersettings.spawn_always_color 0x0000FF
    ctl wait 120 >/dev/null
    check_frame "$tag-always-jar" 0 0 0 25
    check_colour_log render_spawnAlwaysColor=0x0000FF
    write_colour_config "$dir" "" ""
    ctl wait 120 >/dev/null
    check_frame "$tag-always-default" 25 0 0 0
    check_colour_log render_spawnAlwaysColor=0xFF0000
    # Night colour: up on the open surface of the same world, every cell is
    # "spawns at night" (block 0, sky 15).
    scene
    # A steep down view keeps the sky out of the sampled band, so every blue or
    # yellow pixel counted is the overlay's.
    ctl look 0 30 >/dev/null || fail "cannot aim down at the night cells"
    ctl wait 4 >/dev/null
    write_colour_config "$dir" render_spawnNightColor 0x0000FF
    ctl wait 120 >/dev/null
    check_frame "$tag-night-port" - - 0 25
    check_colour_log render_spawnNightColor=0x0000FF
    write_colour_config "$dir" rendersettings.spawn_night_color 0x0000FF
    ctl wait 120 >/dev/null
    check_frame "$tag-night-jar" - - 0 25
    check_colour_log render_spawnNightColor=0x0000FF
    write_colour_config "$dir" "" ""
    ctl wait 120 >/dev/null
    check_frame "$tag-night-default" - - 25 0
    check_colour_log render_spawnNightColor=0xFFFF00
    ctl quit >/dev/null 2>&1 || true
    sleep 1
}

config_leg() { # tag game game_dir [control]
    local tag=$1 game=$2 dir=$3 control=${4:-0}
    local SOCK=$TMP/moreoverlays-$tag.sock
    # The SDK's config service reads `<game-dir>/config/<mod id>/...`. Write the
    # file before launch so the mod's one-time read sees the changed value.
    mkdir -p "$dir/config/moreoverlays"
    printf 'render_spawnSafeColor=0x0000FF\nrendersettings.spawn_numbers=true\nlight.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$dir/config/moreoverlays/config.cfg"
    launch "$game" "MoreOverlaysConfig$tag" "$dir" || fail "cannot launch the config game"
    light_scene
    # spawn_numbers=true in the file, so ONE F7 press enables the number
    # renderer: the key only toggles the jar's enabled flag.
    tap_f7
    ctl wait 20 >/dev/null
    # The number renderer skips a cell whose BLOCK light is 0 (the jar's own
    # NumberOverlayRenderer rule), so a sealed dark room draws no numbers at all
    # and no colour could ever be observed. Light one ceiling cell, exactly
    # as the light-overlay phase does, so the lit cell gets its number.
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the config-leg glowstone"
    ctl wait 120 >/dev/null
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
    aim_middle
    check_mode none 0 0 0
    tap_f9
    ctl wait 2 >/dev/null
    check_mode corners 15 0 10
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
    check_mode regions 10 0 10
    tap_f9
    ctl wait 2 >/dev/null
    check_mode none-again 0 0 0
    echo "PASS: all four chunk-boundary modes drew (or omitted) their own colours"
    echo "== the chunk renderer's remaining config: radius, middle and thick as pixels =="
    chunk_config_leg chunkcfg "$SCRATCH/game"
    echo "PASS: a wider radius grew the red lattice, middle off removed the yellow cross, thick widened the lines"
    echo "== the chunk plane: the jar's truncated feet y, not an eye-relative plane =="
    chunk_plane_leg chunkplane "$SCRATCH/game"
    echo "PASS: the slab kept the parsed plane while the camera rose, so the red rows moved down"
    echo "== the vertical spans: posts from the spans, not one horizontal band =="
    chunk_span_leg chunkspan "$SCRATCH/game"
    echo "PASS: the parsed spans named the grid and lattice spans and a wider radius added posts along both axes"
    echo "== the unconditional lattice and middle cross: drawn in CORNERS and REGIONS too =="
    unconditional_leg chunkuncond "$SCRATCH/game"
    echo "PASS: the radius lattice grew and the middle cross appeared in CORNERS and REGIONS, and middle off removed it"
    echo "== the config screen: /moreoverlays config opens it, the middle toggle saves =="
    config_screen_leg cfgscreen "$SCRATCH/game"
    echo "PASS: the config screen opened, the middle toggle saved chunkbounds.middle=false and Escape returned to the world"
    echo "== the light overlay: sealed dark room, one torch, F7 on/off and spawn_numbers =="
    light_scene
    light_phases light "$SCRATCH/game"
    echo "PASS: F7 toggled the overlay once, spawn_numbers chose crosses or numbers, and a second press turned it off"
    echo "== the action-bar messages: F9 names the chunk mode, F7 says enabled/disabled =="
    action_bar_leg chunkbar
    echo "PASS: both toggle messages showed on the action bar as HUD pixels and as the parsed log line"
    echo "== the scan volume: hrange widens the window to a cell 5 blocks away =="
    scan_leg scan "$SCRATCH/game"
    echo "PASS: the far hole drew a cross only once light.hrange reached it"
    echo "== the ceiling veto: ignoreLayer decides whether the sealed cavity draws =="
    layer_leg layer "$SCRATCH/game"
    echo "PASS: the sealed cavity drew nothing by default and crosses with ignoreLayer"
    echo "== the spawn-list gate: the biome's monster list is read, the client always draws =="
    spawn_gate_leg spawngate "$SCRATCH/game"
    echo "PASS: the readback named the biome and its monster count, shouldCheck stayed true with ignoreSpawnList either way, and the crosses kept drawing"
    echo "== the placement gate: per-type dimensions, the spawn box and simpleCheck =="
    dims_leg dims "$SCRATCH/game"
    echo "PASS: the dims readback named the cow and zombie sizes, the 1.5-block cell fitted the cow but not the zombie, and simpleCheck narrowed the scanner's type list"
    echo "== the exact collision/liquid test: water and a covered cell draw no cross =="
    collision_leg collision "$SCRATCH/game"
    echo "PASS: the water cell and the covered cell drew no cross while their dry neighbour did"
    echo "== the ON_GROUND empty-spawn halves: a poppy cell keeps its cross, a covered one is vetoed =="
    empty_spawn_leg emptyspawn "$SCRATCH/game"
    echo "PASS: the poppy and grass cells kept their crosses, the waterlogged cell was refused, and a covered headroom vetoed with the empty counter"
    echo "== the early Safe return: a lit cell over a waterlogged slab keeps its number =="
    early_safe_leg early "$SCRATCH/game"
    echo "PASS: the early-safe cell drew its number while lit and none when dark"
    echo "== the number scale and the line width: bigger settings draw more pixels =="
    scale_width_leg scale "$SCRATCH/game"
    echo "PASS: a bigger number scale and a wider line each grew their overlay's pixel count"
    echo "== the line width's jar range: no 16 px cap, the jar max saturates, the min is 0 =="
    line_width_range_leg widthrange "$SCRATCH/game"
    echo "PASS: the width past the old 16 px cap grew the red count at the jar max and at 64, the jar max read back saturated and a negative read back 0"
    echo "== the number colours per spawn mode: always red, night yellow, safe green =="
    number_colour_leg number "$SCRATCH/game"
    echo "PASS: the number switched red -> green with the save level in the dark room and yellow -> green on the surface"
    echo "== the number renderer's own cell set: box, zero cells and vetoed lit cells =="
    number_cell_leg numbercell "$SCRATCH/game"
    echo "PASS: the number box kept the unclamped hrange, cached dark cells drew their 0 and vetoed lit cells drew digits"
    echo "== the number box origin: the player's feet cell, not the camera's eye cell =="
    number_origin_leg numberorigin "$SCRATCH/game"
    echo "PASS: the number box origin was the floored feet position, one below the camera-derived cell"
    echo "== the light scanner origin: the player's feet cell, not the camera's eye cell =="
    scan_origin_leg scanorigin "$SCRATCH/game"
    echo "PASS: the scanner's parsed origin was the floored feet position, one below the camera-derived cell"
    echo "== the scan cadence: update_interval_frames paces the light pass =="
    cadence_leg cadence "$SCRATCH/game"
    echo "PASS: the light pass followed the interval: it refreshed at once at 1 and waited at 20, then converged"
    echo "== the pause gate: the open screen pauses the scan, the inventory does not =="
    pause_gate_leg pause "$SCRATCH/game"
    echo "PASS: the scan stayed flat while the pause menu was open and rose once it closed, and the inventory did not pause it"
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    echo "== the config file: render_spawnSafeColor changes the lit number's pixels =="
    config_leg cfg "$GAME" "$SCRATCH/cfgame"
    echo "PASS: the lit number used the configured blue and no default-green pixels"
    echo "== the spawn colours: always (sealed room) and night (sky-lit) cross colours =="
    ctl quit >/dev/null 2>&1 || true
    colour_leg colour "$SCRATCH/colourgame"
    echo "PASS: the always and night crosses used the configured blue, the jar's TOML paths and the defaults"
else
    echo "== SELFTEST: invert every mode assertion =="
    mkdir -p "$SCRATCH/game/config/moreoverlays"
    printf 'light.hrange=4\nlight.uprange=0\nlight.downrange=0\n' >"$SCRATCH/game/config/moreoverlays/config.cfg"
    launch "$GAME" MoreOverlaysSelfTest || fail "cannot launch the modded game"
    scene
    aim_middle
    check_mode none 0 0 0
    tap_f9
    ctl wait 2 >/dev/null
    check_mode corners 15 0 10
    tap_f9
    ctl wait 2 >/dev/null
    check_mode grid 15 15 15
    tap_f9
    ctl wait 2 >/dev/null
    check_mode regions 10 0 10
    echo "== SELFTEST: invert the chunk-config assertions too =="
    chunk_config_leg selftest-chunkcfg "$SCRATCH/game"
    echo "== SELFTEST: invert the chunk-plane assertions too =="
    chunk_plane_leg selftest-chunkplane "$SCRATCH/game"
    echo "== SELFTEST: invert the vertical-span assertions too =="
    chunk_span_leg selftest-chunkspan "$SCRATCH/game"
    echo "== SELFTEST: invert the unconditional lattice and middle assertions too =="
    unconditional_leg selftest-chunkuncond "$SCRATCH/game"
    echo "== SELFTEST: invert the config-screen assertions too =="
    config_screen_leg selftest-cfgscreen "$SCRATCH/game"
    echo "== SELFTEST: invert the light-overlay assertions too =="
    light_scene
    light_phases selftest-light "$SCRATCH/game"
    echo "== SELFTEST: invert the action-bar assertions too =="
    action_bar_leg selftest-chunkbar
    echo "== SELFTEST: invert the scan-volume assertions too =="
    scan_leg selftest-scan "$SCRATCH/game"
    echo "== SELFTEST: invert the ceiling-veto assertions too =="
    layer_leg selftest-layer "$SCRATCH/game"
    echo "== SELFTEST: invert the spawn-list gate assertions too =="
    spawn_gate_leg selftest-spawngate "$SCRATCH/game"
    echo "== SELFTEST: invert the placement-gate assertions too =="
    dims_leg selftest-dims "$SCRATCH/game"
    echo "== SELFTEST: invert the collision/liquid assertions too =="
    collision_leg selftest-collision "$SCRATCH/game"
    echo "== SELFTEST: invert the empty-spawn assertions too =="
    empty_spawn_leg selftest-emptyspawn "$SCRATCH/game"
    echo "== SELFTEST: invert the early-Safe assertions too =="
    early_safe_leg selftest-early "$SCRATCH/game"
    echo "== SELFTEST: invert the number-scale and line-width assertions too =="
    scale_width_leg selftest-scale "$SCRATCH/game"
    echo "== SELFTEST: invert the line-width-range assertions too =="
    line_width_range_leg selftest-widthrange "$SCRATCH/game"
    echo "== SELFTEST: invert the number-colour assertions too =="
    number_colour_leg selftest-number "$SCRATCH/game"
    echo "== SELFTEST: invert the number-own-cell assertions too =="
    number_cell_leg selftest-numbercell "$SCRATCH/game"
    echo "== SELFTEST: invert the number-origin assertions too =="
    number_origin_leg selftest-numberorigin "$SCRATCH/game"
    echo "== SELFTEST: invert the scanner-origin assertions too =="
    scan_origin_leg selftest-scanorigin "$SCRATCH/game"
    echo "== SELFTEST: invert the scan-cadence assertions too =="
    cadence_leg selftest-cadence "$SCRATCH/game"
    echo "== SELFTEST: invert the pause-gate assertions too =="
    pause_gate_leg selftest-pause "$SCRATCH/game"
    echo "== SELFTEST: invert the config assertion — expect the default green =="
    config_leg selftest-cfg "$GAME" "$SCRATCH/selftest-cfgame"
    echo "== SELFTEST: invert the spawn-colour assertions too =="
    ctl quit >/dev/null 2>&1 || true
    colour_leg selftest-colour "$SCRATCH/selftest-colourgame"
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
