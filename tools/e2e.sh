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

CLONE=/home/adlf/Desktop/all_the_mods_10_rust_rewrite
PORT=$CLONE/ports/moreoverlays
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-11cd443/horizon-ctl}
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
    ctl wait 2 >/dev/null
    check_light "${p}-cross-dark" 25 0
    # A flame-free light source in the ceiling: a torch's own rendered flame is
    # itself counted as red/yellow by the pixel classifier, which would make the
    # "no overlay pixels once lit" assertion measure the light source, not the mod.
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the light-room glowstone"
    ctl wait 4 >/dev/null
    check_light "${p}-cross-lit" 0 0
    # F7 press 2: numbers. A lit cell's green number is the artefact's
    # spawn_safe_color; a fully dark cell is skipped by the number renderer.
    tap_f7
    ctl wait 2 >/dev/null
    check_light "${p}-number-lit" 0 25
    GAME_LOG=${SOCK%.sock}.log
    LOG=$(cat "$GAME_LOG" 2>/dev/null || true)
    echo "  parsed light readback: $(grep -o 'Light Overlay: [A-Z]*' <<<"$LOG" | tail -1)"
    grep -q 'Light Overlay: NUMBER' <<<"$LOG" \
        || fail "the game log did not name the NUMBER light mode after two F7 taps"
}

config_leg() { # tag game game_dir [control]
    local tag=$1 game=$2 dir=$3 control=${4:-0}
    local SOCK=$TMP/moreoverlays-$tag.sock
    # The SDK's config service reads `<game-dir>/config/<mod id>/...`. Write the
    # file before launch so the mod's one-time read sees the changed value.
    mkdir -p "$dir/config/moreoverlays"
    printf 'render_spawnSafeColor=0x0000FF\n' >"$dir/config/moreoverlays/config.cfg"
    launch "$game" "MoreOverlaysConfig$tag" "$dir" || fail "cannot launch the config game"
    light_scene
    tap_f7
    ctl wait 2 >/dev/null
    # The number renderer skips a cell whose BLOCK light is 0 (the jar's own
    # NumberOverlayRenderer rule), so a sealed dark room draws no numbers at all
    # and no colour could ever be observed. Light one ceiling cell first, exactly
    # as the light-overlay phase does, so the lit cell gets its number.
    ctl setblock 8 56 8 minecraft:glowstone >/dev/null || fail "cannot place the config-leg glowstone"
    ctl wait 4 >/dev/null
    tap_f7
    ctl wait 2 >/dev/null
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
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    echo "== the config file: render_spawnSafeColor changes the lit number's pixels =="
    config_leg cfg "$GAME" "$SCRATCH/cfgame"
    echo "PASS: the lit number used the configured blue and no default-green pixels"
else
    echo "== SELFTEST: invert every mode assertion =="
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
    echo "== SELFTEST: invert the config assertion — expect the default green =="
    config_leg selftest-cfg "$GAME" "$SCRATCH/selftest-cfgame"
    [ "$REJECTED" -gt 0 ] || fail "SELFTEST rejected no assertion: the oracle cannot fail"
    echo "SELFTEST: $REJECTED inverted assertion(s) rejected as expected"
    echo "FAIL: the SELFTEST leg failed on purpose (every real assertion can fail)"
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
