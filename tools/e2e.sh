#!/usr/bin/env bash
# In-game check for Inventory HUD Tweaks (SDK package 0.1.1).
#
# This is a CLIENT-TIER port with a BINDING CLIENT GATE: the proof must be a
# parsed, ctl-readable value under --offscreen, not a screenshot. The value is
# the inventory slot order / occupied stone slots read from `ctl inventory`.
# FAMILY=other-fallback (default) runs the three /OTHER fallback-order legs; FAMILY=sort runs the three sort legs; FAMILY=throw runs the three
# ThrowAll legs: three stone stacks in slots 9..11, an apple in slot 12 and a
# stick in hotbar 0, then `/invtweaks throw minecraft:stone` must clear only
# the stone (`.counts["minecraft:stone"] == 0`). FAMILY=quickstack runs the three
# quick-stack legs: stone in main slot 9 and a matching stone stack in an open
# chest, then `/invtweaks quickstack` must move the stone into the container
# (parsed `ctl menu`) while a non-matching apple stays in the player inventory.
# FAMILY=sortcontainer runs the three external-sort legs: five distinct stacks are
# seeded in a vanilla chest in scrambled id order, `/invtweaks sortcontainer` must
# order the container's own slots (parsed `ctl menu` >=300) into item-id order
# while the player's inventory stays untouched; the unmodded control keeps the
# scrambled order and SELFTEST=sortcontainer asserts it, ending EXIT:1.
# FAMILY=condense runs the three condensing legs: 18 stone in main slot 9 and 30
# stone in slot 10, then `/invtweaks sort` must merge them into slot 9 = 48 with
# slot 10 empty (parsed `ctl inventory`, never a screenshot). The unmodded control
# keeps 18/30 and SELFTEST=condense asserts 18/30, ending EXIT:1.
# FAMILY=config-rules runs the three slot-rule legs: stone in main slot 9 and an
# apple in slot 10. First an UNLOCKED `/invtweaks sort` proves the base sort moves
# the apple into slot 9 (fail-capable setup). The inventory is re-seeded, then
# `/invtweaks lock 9` writes a per-world rules file and `/invtweaks rules` reads
# the lock back (both parsed `ctl chat` replies). A second `/invtweaks sort` must
# then leave slot 9 = stone and slot 10 = apple (the locked slot is untouched),
# and the reply must report the locked slot. The unmodded control keeps both;
# SELFTEST=config-rules asserts the SORTED order (apple in slot 9), ending EXIT:1.
# FAMILY=container-override runs the three per-container sort-range legs (upstream's
# `ContOverride.sortRange`): a chest holds five distinct stacks in scrambled id order
# in slots 300..304, `/invtweaks container 300-302` writes a per-world range, and
# `/invtweaks sortcontainer` must order ONLY 300-302 (apple,diamond,stone) while 303
# and 304 keep coal and iron_ingot. The unmodded control keeps all five scrambled and
# SELFTEST=container-override asserts the FULL sorted order, ending EXIT:1.
# FAMILY=frozen-rules runs the three /FROZEN slot-rule legs: main slot 9 is frozen,
# 8 stone sit in it and an open chest holds 4 stone, then `/invtweaks quickstack`
# must leave both counts alone (parsed `ctl inventory` + `ctl menu`, never a
# screenshot), with the rule read back through `/invtweaks rules`. The unmodded
# control keeps both, and SELFTEST=frozen-rules asserts the moved counts (0/12),
# ending EXIT:1.
# FAMILY=other-fallback (default) runs the three /OTHER fallback-order legs (upstream's
# `Ruleset.compiledFallbackRules`): stone in main slot 9 and an apple in slot 10,
# `/invtweaks other D9-A1` writes the reversed fallback, `/invtweaks rules` reads
# it back, and `/invtweaks sort` must place apple in slot 35 and stone in 34
# (parsed `ctl inventory`), leaving 9 and 10 empty. The unmodded control keeps
# both in 9/10 and SELFTEST=other-fallback asserts the DEFAULT order (apple in
# 9), ending EXIT:1.
#
#   Scenario A (positive): five distinct stacks are placed into main-inventory
#     slots 9..13 in a deliberately scrambled id order. `/invtweaks sort` is sent
#     with `ctl chat` (native mod commands need the chat path, not `ctl command`).
#     The reply names the count and the slots, and `ctl inventory` must show the
#     five ids in ascending item-id order in slots 9..13. A stack in hotbar slot 0
#     must be untouched (upstream's default `D /LOCKED`).
#   Scenario B (control, unmodded game): the SAME scrambled inventory is set up on
#     the identical Nightly WITHOUT the package. `/invtweaks sort` is an unknown
#     command and the slot order stays scrambled. This proves the reorder comes
#     from the package, not from the harness.
#   Scenario C (SELFTEST=1): the positive leg asserts the scrambled order instead
#     of the sorted one, so it MUST fail (EXIT:1) on the real build.
#
# Every leg ends with EXIT:<status> from the cleanup trap.
# A green default leg also captures one in-game frame into SHOT_DIR in that same
# leg (owner ruling 2026-12-19): the frame is read-open corroboration, never the
# oracle - every assertion above is a parsed ctl value.
set -Eeuo pipefail
export LC_ALL=C

# Resolve this script before `cd "$SCRATCH"` so the control-child recursion below
# works on hosted runners where `$0` is a relative path (tools/e2e.sh).
E2E_SELF_PATH=$(readlink -f "$0")
CLONE=${CLONE:-$(cd "$(dirname "$0")/../../.." && pwd)}
PORT=${PORT:-$CLONE}
CTL=${CTL:-}
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
E2E_TMP=${E2E_TMP:-/tmp/opencode}
SOCK=${SOCK:-$E2E_TMP/invtweaks-e2e.sock}
LOG=${LOG:-$CLONE/ports/_shared/evidence/invtweaks-e2e/e2e-default.log}
SHOT_DIR=${SHOT_DIR:-$CLONE/ports/_shared/evidence/invtweaks/shots}
SELFTEST=${SELFTEST:-0}
CONTROL=${CONTROL:-0}
FAMILY=${FAMILY:-other-fallback}
WORLD=${WORLD:-InvTweaksE2E}

[ -n "$CTL" ] && [ -x "$CTL" ] || { echo "CTL must be an executable horizon-ctl" >&2; exit 1; }
[ -n "$GAME" ] && [ -x "$GAME" ] || { echo "GAME must be a launcher-built horizon-client carrying invtweaks.hmod" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }
command -v jq >/dev/null || { echo "missing jq" >&2; exit 1; }

mkdir -p "$(dirname "$LOG")" "$(dirname "$SOCK")" "$SHOT_DIR"
exec > >(tee -a "$LOG") 2>&1

SCRATCH=$(mktemp -d "$E2E_TMP/invtweaks-home.XXXXXX")
export HORIZON_HOME=$SCRATCH/game HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data XDG_CONFIG_HOME=$SCRATCH/config HORIZON_NO_AUDIO=1
mkdir -p "$SCRATCH/config"
cd "$SCRATCH"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
say() { echo "+ $*"; }
fail() { echo "FAIL: $*" >&2; ctl logs --lines 20 >&2 || true; exit 1; }
chat() { ctl messages 40 | jq -r '.chat[] // empty'; }
# Parsed slot order of the occupied main-inventory slots (9..35), by slot number.
main_order() { ctl inventory | jq -r '[.main[] | select(.item != null) | .item] | join(",")'; }
hotbar0() { ctl inventory | jq -r '.hotbar[] | select(.slot == 0) | .item // empty'; }

finish() {
    local status=$?
    trap - EXIT
    # One frame per green default leg, after its assertions passed (the trap runs
    # on the leg's own exit). SELFTEST and control legs are excluded. A capture
    # that writes no PNG fails the leg instead of passing silently.
    if [ "$status" -eq 0 ] && [ "$SELFTEST" = 0 ] && [ "$CONTROL" = 0 ]; then
        local shot=$SHOT_DIR/default-$FAMILY.png
        if ctl screenshot "$shot" >/dev/null 2>&1 && [ -s "$shot" ]; then
            echo "frame: $shot $(sha256sum "$shot" | cut -d' ' -f1) $(stat -c %s "$shot") B"
        else
            echo "FAIL: ctl screenshot did not write $shot in the default leg" >&2
            status=1
        fi
    fi
    ctl quit >/dev/null 2>&1 || true
    sleep 2
    rm -rf "$SCRATCH" 2>/dev/null || true
    printf 'EXIT:%s\n' "$status" >> "$LOG"
    echo "EXIT:$status"
    exit "$status"
}
trap finish EXIT

SCRAMBLED='minecraft:stone,minecraft:apple,minecraft:diamond,minecraft:coal,minecraft:iron_ingot'
# The chest seed (setup_sortcontainer_container) uses its own order: slots 300..302
# must be genuinely out of order, or a narrowed /CONTAINER sort correctly reports
# "already in order" and the override leg would prove nothing.
BOX_SCRAMBLED='minecraft:stone,minecraft:diamond,minecraft:apple,minecraft:coal,minecraft:iron_ingot'
SORTED='minecraft:apple,minecraft:coal,minecraft:diamond,minecraft:iron_ingot,minecraft:stone'

# ThrowAll (`/invtweaks throw minecraft:stone`) proof values. Three stone stacks
# sit in main slots 9..11, an apple in slot 12 and a stick in hotbar slot 0. The
# parsed readbacks are the occupied stone slots, the stone item count and the
# apple's slot; a screenshot is never the oracle.
stone_slots() { ctl inventory | jq -r '[.main[] | select(.item == "minecraft:stone") | .slot] | join(",")'; }
stone_count() { ctl inventory | jq -r '.counts["minecraft:stone"] // 0'; }
apple_slot12() { ctl inventory | jq -r '.main[] | select(.slot == 12) | .item // empty'; }

# QuickStack (`/invtweaks quickstack`) proof values. The oracle is a parsed
# `ctl menu` container slot count and a parsed `ctl inventory` player count,
# never a screenshot: the container's stone must grow exactly as the player's
# shrinks, and the apple must stay in main slot 10.
player_stone() { ctl inventory | jq -r '[.main[] | select(.item == "minecraft:stone") | .count] | add // 0'; }
player_apple_slot10() { ctl inventory | jq -r '.main[] | select(.slot == 10) | .item // empty'; }
# `ctl menu` lists the container's own slots at ids >= 300 and the player's
# inventory slots at their raw 0..40 ids; only the former are the container.
box_stone() { ctl menu | jq -r '[.slots[] | select(.slot >= 300 and .stack.item == "minecraft:stone") | .stack.count] | add // 0'; }
menu_stone_slots() { ctl menu | jq -r '[.slots[] | select(.slot >= 300 and .stack.item == "minecraft:stone") | .slot] | join(",")'; }

# External sort (`/invtweaks sortcontainer`) proof values: the parsed item-id
# order of the container's own slots (menu ids >= 300, lowest slot first) and
# the total count across them. The player's parsed slot order is the oracle for
# "the player inventory was untouched"; no screenshot is involved.
box_order() { ctl menu | jq -r '[.slots[] | select(.slot >= 300 and .stack.item != null)] | sort_by(.slot) | map(.stack.item) | join(",")'; }
box_total() { ctl menu | jq -r '[.slots[] | select(.slot >= 300 and .stack.item != null) | .stack.count] | add // 0'; }
box_slots_used() { ctl menu | jq -r '[.slots[] | select(.slot >= 300 and .stack.item != null) | .slot] | join(",")'; }

# container-override proof values: the parsed item-id order of the container's own
# slots (menu ids >= 300) restricted to the override range 300..302, and the item
# in each slot beyond the range, which must never move.
box_order_range() { ctl menu | jq -r '[.slots[] | select(.slot >= 300 and .slot <= 302 and .stack.item != null)] | sort_by(.slot) | map(.stack.item) | join(",")'; }
box_item() { ctl menu | jq -r --argjson s "$1" '[.slots[] | select(.slot == $s) | .stack.item // empty] | join("")'; }

# Condense (`/invtweaks sort`) proof values: the parsed counts of main slots 9
# and 10 and the item id in slot 10. No screenshot is the oracle.
slot9_stone() { ctl inventory | jq -r '.main[] | select(.slot == 9) | .count // 0'; }
slot10_stone() { ctl inventory | jq -r '.main[] | select(.slot == 10) | .count // 0'; }
slot9_item() { ctl inventory | jq -r '.main[] | select(.slot == 9) | .item // empty'; }
slot10_item() { ctl inventory | jq -r '.main[] | select(.slot == 10) | .item // empty'; }
# other-fallback (`/invtweaks other` + `/invtweaks sort`) proof values: the item
# in any main-inventory slot, by slot number.
main_slot_item() { ctl inventory | jq -r --argjson s "$1" '.main[] | select(.slot == $s) | .item // empty'; }

# config-rules (`/invtweaks lock 9` + `/invtweaks sort`) proof values: the parsed
# item ids in main slots 9 and 10, and the parsed chat replies of the rule commands.
setup_config_rules_inventory() {
    ctl command "clear @s" >/dev/null
    ctl command "item replace entity @s inventory.0 with minecraft:stone" >/dev/null
    ctl command "item replace entity @s inventory.1 with minecraft:apple" >/dev/null
    ctl wait 3
    [ "$(slot9_item)" = "minecraft:stone" ] || fail "rules setup: slot 9 has $(slot9_item)"
    [ "$(slot10_item)" = "minecraft:apple" ] || fail "rules setup: slot 10 has $(slot10_item)"
    echo "  seeded slot 9 = $(slot9_item), slot 10 = $(slot10_item)"
}

setup_other_inventory() {
    ctl command "clear @s" >/dev/null
    ctl command "item replace entity @s inventory.0 with minecraft:stone" >/dev/null
    ctl command "item replace entity @s inventory.1 with minecraft:apple" >/dev/null
    ctl wait 3
    [ "$(slot9_item)" = "minecraft:stone" ] || fail "other setup: slot 9 has $(slot9_item)"
    [ "$(slot10_item)" = "minecraft:apple" ] || fail "other setup: slot 10 has $(slot10_item)"
    echo "  seeded slot 9 = $(slot9_item), slot 10 = $(slot10_item)"
}

setup_condense_inventory() {
    ctl command "clear @s" >/dev/null
    # `inventory.0` is the SDK's main slot 9; `inventory.1` is slot 10.
    ctl command "item replace entity @s inventory.0 with minecraft:stone 18" >/dev/null
    ctl command "item replace entity @s inventory.1 with minecraft:stone 30" >/dev/null
    ctl wait 3
    [ "$(slot9_stone)" = 18 ] || fail "condense setup: slot 9 has $(slot9_stone) stone, wanted 18"
    [ "$(slot10_stone)" = 30 ] || fail "condense setup: slot 10 has $(slot10_stone) stone, wanted 30"
    echo "  seeded slot 9 = $(slot9_stone) stone, slot 10 = $(slot10_stone) stone"
}

setup_quickstack_inventory() {
    ctl command "clear @s" >/dev/null
    # `inventory.0` is the SDK's main slot 9; `inventory.1` is slot 10.
    ctl command "item replace entity @s inventory.0 with minecraft:stone 8" >/dev/null
    ctl command "item replace entity @s inventory.1 with minecraft:apple 2" >/dev/null
    ctl wait 3
    [ "$(player_stone)" = 8 ] || fail "quick setup: player stone $(player_stone), wanted 8"
    [ "$(player_apple_slot10)" = "minecraft:apple" ] || fail "quick setup lost the apple in slot 10"
}

setup_quickstack_container() {
    # Build the rig beside the player, whose chunk is loaded. A fixed coordinate
    # far from spawn is refused with "That position is not loaded" by ctl setblock.
    local px py pz cx cy
    read -r px py pz < <(ctl state | jq -r '.player.position | map(floor) | @tsv')
    cx=$((px + 2)); cy=$py
    echo "  chest rig at $cx,$cy,$pz (player at $px,$py,$pz)"
    ctl setblock $((px + 1)) $((py - 1)) "$pz" minecraft:stone >/dev/null || fail "cannot lay the first floor block"
    ctl setblock "$cx" $((py - 1)) "$pz" minecraft:stone >/dev/null || fail "cannot lay the chest floor"
    # Fresh worlds can generate snow at eye height between the player and the
    # chest, which makes every face "not visible from here". Clear that column.
    ctl setblock $((px + 1)) $((py + 1)) "$pz" minecraft:air >/dev/null || true
    ctl setblock "$cx" $((py + 1)) "$pz" minecraft:air >/dev/null || true
    ctl setblock "$cx" "$cy" "$pz" minecraft:chest >/dev/null || fail "cannot set the chest"
    ctl command "item replace block $cx $cy $pz container.0 with minecraft:stone 4" >/dev/null \
        || fail "cannot seed the chest with 4 stone"
    ctl wait 3
    ctl close >/dev/null 2>&1 || true
    ctl wait 2
    # The player stands west of the chest; try that face first, then the others
    # in case terrain put the player on a different side of the rig.
    local face reply opened=0
    for face in west north east south up; do
        reply=$(ctl interact "$cx" "$cy" "$pz" "$face" 2>&1) || true
        echo "  interact $face: $reply"
        if ctl wait-for screen container --timeout 4 >/dev/null 2>&1; then
            opened=1
            break
        fi
    done
    [ "$opened" = 1 ] || fail "no chest menu opened (screen=$(ctl state | jq -r '.screen // ""'))"
    ctl wait 3
    echo "  chest menu: stone slots '$(menu_stone_slots)' with $(box_stone) stone"
    [ "$(box_stone)" = 4 ] || fail "quick setup: container stone $(box_stone), wanted 4"
}

# External sort rig: a deliberately scrambled player inventory (stone, apple,
# diamond in slots 9..11 plus a locked hotbar stick) beside a vanilla chest with
# five distinct stacks seeded in scrambled id order in its slots 0..4.
PLAYER_SCRAMBLED='minecraft:stone,minecraft:apple,minecraft:diamond'
setup_sortcontainer_inventory() {
    ctl command "clear @s" >/dev/null
    ctl command "item replace entity @s inventory.0 with minecraft:stone" >/dev/null
    ctl command "item replace entity @s inventory.1 with minecraft:apple" >/dev/null
    ctl command "item replace entity @s inventory.2 with minecraft:diamond" >/dev/null
    ctl command "item replace entity @s hotbar.0 with minecraft:stick" >/dev/null
    ctl wait 3
    [ "$(main_order)" = "$PLAYER_SCRAMBLED" ] || fail "sort setup: player order $(main_order)"
    [ "$(hotbar0)" = "minecraft:stick" ] || fail "sort setup lost the hotbar stick"
}

setup_sortcontainer_container() {
    local px py pz cx cy face reply opened=0
    read -r px py pz < <(ctl state | jq -r '.player.position | map(floor) | @tsv')
    cx=$((px + 2)); cy=$py
    echo "  chest rig at $cx,$cy,$pz (player at $px,$py,$pz)"
    ctl setblock $((px + 1)) $((py - 1)) "$pz" minecraft:stone >/dev/null || fail "cannot lay the first floor block"
    ctl setblock "$cx" $((py - 1)) "$pz" minecraft:stone >/dev/null || fail "cannot lay the chest floor"
    # Fresh worlds can generate snow at eye height between the player and the
    # chest, which makes every face "not visible from here". Clear that column.
    ctl setblock $((px + 1)) $((py + 1)) "$pz" minecraft:air >/dev/null || true
    ctl setblock "$cx" $((py + 1)) "$pz" minecraft:air >/dev/null || true
    ctl setblock "$cx" "$cy" "$pz" minecraft:chest >/dev/null || fail "cannot set the chest"
    # scrambled id order: stone, diamond, apple, coal, iron_ingot. Slots 300..302
    # (the /CONTAINER override range) must ALSO be out of order — stone,diamond,apple
    # — or a narrowed sort legitimately reports "already in order" and that leg
    # would prove nothing.
    local slot=0 item
    for item in minecraft:stone minecraft:diamond minecraft:apple minecraft:coal minecraft:iron_ingot; do
        ctl command "item replace block $cx $cy $pz container.$slot with $item" >/dev/null \
            || fail "cannot seed chest slot $slot with $item"
        slot=$((slot + 1))
    done
    ctl wait 3
    ctl close >/dev/null 2>&1 || true
    ctl wait 2
    for face in west north east south up; do
        reply=$(ctl interact "$cx" "$cy" "$pz" "$face" 2>&1) || true
        echo "  interact $face: $reply"
        if ctl wait-for screen container --timeout 4 >/dev/null 2>&1; then
            opened=1
            break
        fi
    done
    [ "$opened" = 1 ] || fail "no chest menu opened (screen=$(ctl state | jq -r '.screen // ""'))"
    ctl wait 3
    echo "  chest menu slots '$(box_slots_used)' order '$(box_order)' total $(box_total)"
    [ "$(box_order)" = "$BOX_SCRAMBLED" ] || fail "sort setup: container order $(box_order)"
    [ "$(box_total)" = 5 ] || fail "sort setup: container total $(box_total), wanted 5"
}

setup_throw_inventory() {
    ctl command "clear @s" >/dev/null
    ctl command "item replace entity @s inventory.0 with minecraft:stone" >/dev/null
    ctl command "item replace entity @s inventory.1 with minecraft:stone" >/dev/null
    ctl command "item replace entity @s inventory.2 with minecraft:stone" >/dev/null
    ctl command "item replace entity @s inventory.3 with minecraft:apple" >/dev/null
    ctl command "item replace entity @s hotbar.0 with minecraft:stick" >/dev/null
    ctl wait 3
    [ "$(stone_slots)" = "9,10,11" ] || fail "throw setup failed: stone in $(stone_slots)"
    [ "$(apple_slot12)" = "minecraft:apple" ] || fail "throw setup lost the apple in slot 12"
    [ "$(hotbar0)" = "minecraft:stick" ] || fail "throw setup lost the hotbar stick"
}

setup_inventory() {
    ctl command "clear @s" >/dev/null
    # `inventory.N` is the player's 27 main slots, which the SDK numbers 9..35.
    ctl command "item replace entity @s inventory.0 with minecraft:stone" >/dev/null
    ctl command "item replace entity @s inventory.1 with minecraft:apple" >/dev/null
    ctl command "item replace entity @s inventory.2 with minecraft:diamond" >/dev/null
    ctl command "item replace entity @s inventory.3 with minecraft:coal" >/dev/null
    ctl command "item replace entity @s inventory.4 with minecraft:iron_ingot" >/dev/null
    ctl command "item replace entity @s hotbar.0 with minecraft:stick" >/dev/null
    ctl wait 3
    [ "$(main_order)" = "$SCRAMBLED" ] || fail "setup failed: $(main_order)"
    [ "$(hotbar0)" = "minecraft:stick" ] || fail "setup lost the locked hotbar stack"
}

# Hosted default leg: the workflow supplies CONTROL_GAME but has no separate
# control step. Run the unmodded control first in the same default leg/transcript,
# then the positive leg. The control child skips the screenshot capture.
if [ "$CONTROL" = 0 ] && [ "$SELFTEST" = 0 ] && [ -n "${CONTROL_GAME:-}" ] && [ "${INVTWEAKS_CONTROL_CHILD:-0}" = 0 ]; then
    say "control leg: same scenario on the unmodded game first"
    INVTWEAKS_CONTROL_CHILD=1 CONTROL=1 SOCK="${SOCK%.sock}-control.sock" bash "$E2E_SELF_PATH"
    echo "== control leg finished (EXIT:0) =="
fi

if [ "$CONTROL" = 1 ]; then
    say "launch (offscreen) the SAME build WITHOUT the package ($FAMILY)"
    [ -n "$CONTROL_GAME" ] && [ -x "$CONTROL_GAME" ] || fail "CONTROL_GAME is not set"
    rm -f "$SOCK"
    ctl launch --game "$CONTROL_GAME" --world "$WORLD" --seed 20261124 --creative --offscreen --wait --resources "$RES"
    ctl wait-ready 120
    if [ "$FAMILY" = throw ]; then
        setup_throw_inventory
        say "control: /invtweaks throw is unknown; the stone stacks must stay"
        ctl chat "/invtweaks throw minecraft:stone" >/dev/null || true
        ctl wait 3
        [ "$(stone_slots)" = "9,10,11" ] || fail "control: stone vanished without the package: $(stone_slots)"
        [ "$(apple_slot12)" = "minecraft:apple" ] || fail "control: the apple in slot 12 moved"
        echo "PASS: control kept stone in slots $(stone_slots) and the apple in slot 12; no throw happened"
        exit 0
    fi
    if [ "$FAMILY" = quickstack ]; then
        setup_quickstack_inventory
        setup_quickstack_container
        say "control: /invtweaks quickstack is unknown; neither stack may move"
        ctl chat "/invtweaks quickstack" >/dev/null || true
        ctl wait 3
        [ "$(player_stone)" = 8 ] || fail "control: player stone moved: $(player_stone)"
        [ "$(box_stone)" = 4 ] || fail "control: container stone changed: $(box_stone)"
        [ "$(player_apple_slot10)" = "minecraft:apple" ] || fail "control: the apple in slot 10 moved"
        echo "PASS: control kept player stone $(player_stone) and container stone $(box_stone); no quick-stack happened"
        exit 0
    fi
    if [ "$FAMILY" = sortcontainer ]; then
        setup_sortcontainer_inventory
        setup_sortcontainer_container
        say "control: /invtweaks sortcontainer is unknown; neither side may change"
        ctl chat "/invtweaks sortcontainer" >/dev/null || true
        ctl wait 3
        [ "$(box_order)" = "$BOX_SCRAMBLED" ] || fail "control: container was sorted without the package: $(box_order)"
        [ "$(main_order)" = "$PLAYER_SCRAMBLED" ] || fail "control: player order changed: $(main_order)"
        [ "$(hotbar0)" = "minecraft:stick" ] || fail "control: the hotbar stick moved"
        echo "PASS: control kept container order $(box_order) and player order $(main_order); no sort happened"
        exit 0
    fi
    if [ "$FAMILY" = container-override ]; then
        setup_sortcontainer_inventory
        setup_sortcontainer_container
        say "control: /invtweaks commands are unknown; all five chest stacks must stay scrambled"
        ctl chat "/invtweaks container 0-2" >/dev/null || true
        ctl chat "/invtweaks sortcontainer" >/dev/null || true
        ctl wait 3
        [ "$(box_order)" = "$BOX_SCRAMBLED" ] || fail "control: container was sorted without the package: $(box_order)"
        [ "$(box_item 303)" = "minecraft:coal" ] || fail "control: slot 303 became $(box_item 303)"
        [ "$(box_item 304)" = "minecraft:iron_ingot" ] || fail "control: slot 304 became $(box_item 304)"
        echo "PASS: control kept the scrambled order $(box_order); no range or sort happened"
        exit 0
    fi
    if [ "$FAMILY" = condense ]; then
        setup_condense_inventory
        say "control: /invtweaks sort is unknown; the two partial stacks must stay"
        ctl chat "/invtweaks sort" >/dev/null || true
        ctl wait 3
        [ "$(slot9_stone)" = 18 ] || fail "control: slot 9 became $(slot9_stone)"
        [ "$(slot10_stone)" = 30 ] || fail "control: slot 10 became $(slot10_stone)"
        echo "PASS: control kept slot 9 = $(slot9_stone) and slot 10 = $(slot10_stone) stone; no condense happened"
        exit 0
    fi
    if [ "$FAMILY" = frozen-rules ]; then
        setup_quickstack_inventory
        setup_quickstack_container
        say "control: /invtweaks commands are unknown; neither stack may move"
        ctl chat "/invtweaks freeze 9" >/dev/null || true
        ctl chat "/invtweaks quickstack" >/dev/null || true
        ctl wait 3
        [ "$(player_stone)" = 8 ] || fail "control: player stone moved: $(player_stone)"
        [ "$(box_stone)" = 4 ] || fail "control: container stone changed: $(box_stone)"
        echo "PASS: control kept player stone $(player_stone) and container stone $(box_stone); no rule or quick-stack happened"
        exit 0
    fi
    if [ "$FAMILY" = config-rules ]; then
        setup_config_rules_inventory
        say "control: /invtweaks commands are unknown; neither slot may change"
        ctl chat "/invtweaks lock 9" >/dev/null || true
        ctl chat "/invtweaks sort" >/dev/null || true
        ctl wait 3
        [ "$(slot9_item)" = "minecraft:stone" ] || fail "control: slot 9 became $(slot9_item)"
        [ "$(slot10_item)" = "minecraft:apple" ] || fail "control: slot 10 became $(slot10_item)"
        echo "PASS: control kept slot 9 = $(slot9_item) and slot 10 = $(slot10_item); no rule or sort happened"
        exit 0
    fi
    if [ "$FAMILY" = other-fallback ]; then
        setup_other_inventory
        say "control: /invtweaks commands are unknown; both stacks must stay in 9/10"
        ctl chat "/invtweaks other D9-A1" >/dev/null || true
        ctl chat "/invtweaks sort" >/dev/null || true
        ctl wait 3
        [ "$(slot9_item)" = "minecraft:stone" ] || fail "control: slot 9 became $(slot9_item)"
        [ "$(slot10_item)" = "minecraft:apple" ] || fail "control: slot 10 became $(slot10_item)"
        echo "PASS: control kept slot 9 = $(slot9_item) and slot 10 = $(slot10_item); no /OTHER or sort happened"
        exit 0
    fi
    setup_inventory
    say "control: /invtweaks sort is unknown; the slot order must not change"
    ctl chat "/invtweaks sort" >/dev/null || true
    ctl wait 3
    [ "$(main_order)" = "$SCRAMBLED" ] || fail "control: inventory changed without the package: $(main_order)"
    echo "PASS: control kept the scrambled slot order $(main_order) and never sorted it"
    exit 0
fi

say "launch (offscreen renderer) with the package ($FAMILY)"
rm -f "$SOCK"
ctl launch --game "$GAME" --world "$WORLD" --seed 20261124 --creative --offscreen --wait --resources "$RES"
ctl wait-ready 120

if [ "$FAMILY" = quickstack ]; then
    setup_quickstack_inventory
    setup_quickstack_container
    say "positive: /invtweaks quickstack via ctl chat, then read parsed menu + inventory"
    ctl chat "/invtweaks quickstack" >/dev/null
    ctl wait 3
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  chat reply: $reply"
    echo "$reply" | grep -q "quick-stacked 1 stacks into the container" \
        || fail "no parsed quick-stack reply: $(chat | tr '\n' '|')"
    echo "  after quick-stack: player stone $(player_stone), container stone $(box_stone), apple slot10 $(player_apple_slot10)"
    if [ "$SELFTEST" = quickstack ]; then
        say "SELFTEST: assert no move (must fail on the real build)"
        [ "$(player_stone)" = 8 ] || fail "SELFTEST did not fail: player stone was $(player_stone)"
        [ "$(box_stone)" = 4 ] || fail "SELFTEST did not fail: container stone was $(box_stone)"
        echo "PASS: SELFTEST inverted assertion held"
        exit 0
    fi
    [ "$(player_stone)" = 0 ] || fail "player stone survived the quick-stack: $(player_stone)"
    [ "$(box_stone)" = 12 ] || fail "container stone was $(box_stone), wanted 12 (4 + 8)"
    [ "$(player_apple_slot10)" = "minecraft:apple" ] || fail "the non-matching apple in slot 10 moved"
    echo "PASS: /invtweaks quickstack moved 8 stone into the open container (4 -> 12) and left the apple in slot 10"
    exit 0
fi

if [ "$FAMILY" = sortcontainer ]; then
    setup_sortcontainer_inventory
    setup_sortcontainer_container
    say "positive: /invtweaks sortcontainer via ctl chat, then read parsed menu + inventory"
    ctl chat "/invtweaks sortcontainer" >/dev/null
    ctl wait 3
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  chat reply: $reply"
    # One of the five seeds (diamond, slot 302) is already in its sorted slot, so
    # the reply names four changed stacks; assert the parsed shape, not a fixed 5.
    echo "$reply" | grep -q "sorted [0-9]* container stacks into item-id order" \
        || fail "no parsed container-sort reply: $(chat | tr '\n' '|')"
    echo "  after sort: container slots '$(box_slots_used)' order '$(box_order)' total $(box_total); player order '$(main_order)'"
    if [ "$SELFTEST" = sortcontainer ]; then
        say "SELFTEST: assert the scrambled container order (must fail on the real build)"
        [ "$(box_order)" = "$BOX_SCRAMBLED" ] || fail "SELFTEST did not fail: container order was $(box_order)"
        echo "PASS: SELFTEST inverted assertion held"
        exit 0
    fi
    [ "$(box_total)" = 5 ] || fail "container total changed to $(box_total), wanted 5"
    [ "$(box_order)" = "$SORTED" ] || fail "container order $(box_order) != $SORTED"
    [ "$(main_order)" = "$PLAYER_SCRAMBLED" ] || fail "the player inventory was sorted too: $(main_order)"
    [ "$(hotbar0)" = "minecraft:stick" ] || fail "the locked hotbar stack moved"
    echo "PASS: /invtweaks sortcontainer ordered the chest slots to $(box_order) and left the player inventory at $(main_order)"
    exit 0
fi

if [ "$FAMILY" = container-override ]; then
    setup_sortcontainer_inventory
    setup_sortcontainer_container
    say "positive: /invtweaks container 300-302 writes the range, /invtweaks rules reads it back"
    ctl chat "/invtweaks container 0-2" >/dev/null
    ctl wait 2
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  container reply: $reply"
    echo "$reply" | grep -q "container sort range 0-2" || fail "no parsed range reply: $reply"
    ctl chat "/invtweaks rules" >/dev/null
    ctl wait 2
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  rules reply: $reply"
    echo "$reply" | grep -q "container range: 0-2" || fail "the rules file did not read back the range: $reply"

    say "positive: /invtweaks sortcontainer must sort only 300-302"
    ctl chat "/invtweaks sortcontainer" >/dev/null
    ctl wait 3
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  chat reply: $reply"
    echo "$reply" | grep -q "sorted [0-9]* container stacks into item-id order (override 0-2)" \
        || fail "no parsed narrow-sort reply: $reply"
    echo "  after sort: range order '$(box_order_range)' slot303 $(box_item 303) slot304 $(box_item 304)"
    if [ "$SELFTEST" = container-override ]; then
        say "SELFTEST: assert the NARROW range unsorted at slots 303/304 (must fail on the real build)"
        [ "$(box_item 303)" = "minecraft:apple" ] \
            || fail "SELFTEST did not fail: slot 303 was $(box_item 303), and the range did not reach it"
        echo "PASS: SELFTEST inverted assertion held"
        exit 0
    fi
    [ "$(box_order_range)" = "minecraft:apple,minecraft:diamond,minecraft:stone" ] \
        || fail "range 300-302 order $(box_order_range) != apple,diamond,stone"
    [ "$(box_item 303)" = "minecraft:coal" ] || fail "slot 303 moved to $(box_item 303)"
    [ "$(box_item 304)" = "minecraft:iron_ingot" ] || fail "slot 304 moved to $(box_item 304)"
    [ "$(box_total)" = 5 ] || fail "container total changed to $(box_total), wanted 5"
    [ "$(main_order)" = "$PLAYER_SCRAMBLED" ] || fail "the player inventory was sorted too: $(main_order)"
    echo "PASS: /invtweaks container 300-302 sorted only slots 300-302 to $(box_order_range) and left 303/304 alone"
    exit 0
fi

if [ "$FAMILY" = other-fallback ]; then
    setup_other_inventory
    say "positive: /invtweaks other D9-A1 writes the fallback order, /invtweaks rules reads it back"
    ctl chat "/invtweaks other D9-A1" >/dev/null
    ctl wait 2
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  other reply: $reply"
    echo "$reply" | grep -q "/OTHER set to D9-A1" || fail "no parsed /OTHER reply: $reply"
    ctl chat "/invtweaks rules" >/dev/null
    ctl wait 2
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  rules reply: $reply"
    echo "$reply" | grep -q "other: D9-A1" || fail "the rules file did not read back /OTHER: $reply"

    say "positive: /invtweaks sort must fill the main inventory in the reversed /OTHER order"
    ctl chat "/invtweaks sort" >/dev/null
    ctl wait 3
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  chat reply: $reply"
    echo "$reply" | grep -q "(/OTHER order)" || fail "the sort did not report the /OTHER order: $reply"
    echo "  after sort: slot34 $(main_slot_item 34), slot35 $(main_slot_item 35), slot9 $(slot9_item), slot10 $(slot10_item)"
    if [ "$SELFTEST" = other-fallback ] || [ "$SELFTEST" = 1 ]; then
        say "SELFTEST: assert the DEFAULT order (apple in 9) (must fail on the real build; (selftest: must fail); (selftest, must fail))"
        [ "$(slot9_item)" = "minecraft:apple" ] || fail "SELFTEST other-fallback did not fail: slot 9 was '$(slot9_item)' (the real /OTHER order leaves 9 empty, so the flipped default-order assertion fails and the real one can fail; (selftest: must fail); (selftest, must fail))"
        echo "PASS: SELFTEST inverted assertion held"
        exit 0
    fi
    [ "$(main_slot_item 35)" = "minecraft:apple" ] || fail "slot 35 was $(main_slot_item 35), wanted the apple"
    [ "$(main_slot_item 34)" = "minecraft:stone" ] || fail "slot 34 was $(main_slot_item 34), wanted the stone"
    [ -z "$(slot9_item)" ] || fail "slot 9 still holds $(slot9_item)"
    [ -z "$(slot10_item)" ] || fail "slot 10 still holds $(slot10_item)"
    echo "PASS: /invtweaks other D9-A1 put apple in slot 35 and stone in 34; slots 9/10 were vacated"
    exit 0
fi

if [ "$FAMILY" = throw ]; then
    setup_throw_inventory
    say "positive: /invtweaks throw minecraft:stone via ctl chat, then read parsed slots"
    ctl chat "/invtweaks throw minecraft:stone" >/dev/null
    ctl wait 3
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  chat reply: $reply"
    echo "$reply" | grep -q "threw 3 stacks of minecraft:stone" || fail "no parsed throw reply: $(chat | tr '\n' '|')"
    echo "  after throw: stone slots '$(stone_slots)' stone count $(stone_count) slot12 $(apple_slot12)"
    if [ "$SELFTEST" = 1 ]; then
        say "SELFTEST: assert the stone is still present (must fail on the real build)"
        [ "$(stone_slots)" = "9,10,11" ] || fail "SELFTEST did not fail: stone slots were '$(stone_slots)'"
        echo "PASS: SELFTEST inverted assertion held"
        exit 0
    fi
    [ -z "$(stone_slots)" ] || fail "stone stacks survived the throw: $(stone_slots)"
    [ "$(stone_count)" = 0 ] || fail "stone count after the throw was $(stone_count), wanted 0"
    [ "$(apple_slot12)" = "minecraft:apple" ] || fail "the apple in slot 12 moved"
    [ "$(hotbar0)" = "minecraft:stick" ] || fail "the hotbar stick moved"
    echo "PASS: /invtweaks throw minecraft:stone cleared all 3 stone stacks (count 0) and left the apple in slot 12"
    exit 0
fi

if [ "$FAMILY" = condense ]; then
    setup_condense_inventory
    say "positive: /invtweaks sort via ctl chat, then read parsed slot counts"
    ctl chat "/invtweaks sort" >/dev/null
    ctl wait 3
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  chat reply: $reply"
    echo "$reply" | grep -q "sorted [0-9]* stacks into slots 9-35" \
        || fail "no parsed sort reply: $(chat | tr '\n' '|')"
    echo "  after condense: slot 9 = $(slot9_stone) stone, slot 10 = $(slot10_stone) stone, item '$(slot10_item)'"
    if [ "$SELFTEST" = condense ]; then
        say "SELFTEST: assert the un-condensed 18/30 (must fail on the real build)"
        [ "$(slot9_stone)" = 18 ] || fail "SELFTEST did not fail: slot 9 was $(slot9_stone)"
        [ "$(slot10_stone)" = 30 ] || fail "SELFTEST did not fail: slot 10 was $(slot10_stone)"
        echo "PASS: SELFTEST inverted assertion held"
        exit 0
    fi
    [ "$(slot9_stone)" = 48 ] || fail "slot 9 was $(slot9_stone), wanted the merged 48"
    [ "$(slot10_stone)" = 0 ] || fail "slot 10 was $(slot10_stone), wanted empty"
    [ -z "$(slot10_item)" ] || fail "slot 10 still holds $(slot10_item)"
    echo "PASS: /invtweaks sort condensed 18 + 30 stone into slot 9 = 48 and emptied slot 10"
    exit 0
fi

if [ "$FAMILY" = frozen-rules ]; then
    setup_quickstack_inventory
    setup_quickstack_container
    say "positive: /invtweaks freeze 9 writes the rules file, /invtweaks rules reads it back"
    ctl chat "/invtweaks freeze 9" >/dev/null
    ctl wait 2
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  freeze reply: $reply"
    echo "$reply" | grep -q "froze slot 9" || fail "no parsed freeze reply: $reply"
    ctl chat "/invtweaks rules" >/dev/null
    ctl wait 2
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  rules reply: $reply"
    echo "$reply" | grep -q "frozen slots: 9" || fail "the rules file did not read back the frozen slot: $reply"

    say "positive: /invtweaks quickstack with slot 9 frozen via ctl chat"
    ctl chat "/invtweaks quickstack" >/dev/null
    ctl wait 3
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  chat reply: $reply"
    echo "$reply" | grep -q "quick-stacked 0 stacks" || fail "no parsed no-move reply: $reply"
    echo "$reply" | grep -q "1 slot(s) frozen" || fail "the quick-stack did not report the frozen slot: $reply"
    echo "  after quick-stack: player stone $(player_stone), container stone $(box_stone), apple slot10 $(player_apple_slot10)"
    if [ "$SELFTEST" = frozen-rules ]; then
        say "SELFTEST: assert the frozen stone moved (must fail on the real build)"
        [ "$(player_stone)" = 0 ] || fail "SELFTEST did not fail: player stone was $(player_stone)"
        [ "$(box_stone)" = 12 ] || fail "SELFTEST did not fail: container stone was $(box_stone)"
        echo "PASS: SELFTEST inverted assertion held"
        exit 0
    fi
    [ "$(player_stone)" = 8 ] || fail "the frozen slot 9 gave up stone: $(player_stone)"
    [ "$(box_stone)" = 4 ] || fail "the container stone changed to $(box_stone), wanted 4"
    [ "$(player_apple_slot10)" = "minecraft:apple" ] || fail "slot 10 changed to $(player_apple_slot10)"
    echo "PASS: /invtweaks freeze 9 kept player stone 8 and container stone 4 through /invtweaks quickstack"
    exit 0
fi

if [ "$FAMILY" = config-rules ]; then
    setup_config_rules_inventory
    say "positive: prove the base sort works with no rules file (apple -> slot 9)"
    ctl chat "/invtweaks sort" >/dev/null
    ctl wait 3
    base_reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  base reply: $base_reply"
    echo "$base_reply" | grep -q "sorted [0-9]* stacks into slots 9-35" \
        || fail "no parsed base sort reply: $(chat | tr '\n' '|')"
    [ "$(slot9_item)" = "minecraft:apple" ] || fail "base sort did not move apple into slot 9: $(slot9_item)"
    [ "$(slot10_item)" = "minecraft:stone" ] || fail "base sort did not move stone into slot 10: $(slot10_item)"

    setup_config_rules_inventory
    say "positive: /invtweaks lock 9 writes the rules file, /invtweaks rules reads it back"
    ctl chat "/invtweaks lock 9" >/dev/null
    ctl wait 2
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  lock reply: $reply"
    echo "$reply" | grep -q "locked slot 9" || fail "no parsed lock reply: $(chat | tr '\n' '|')"
    ctl chat "/invtweaks rules" >/dev/null
    ctl wait 2
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  rules reply: $reply"
    echo "$reply" | grep -q "locked slots: 9" || fail "the rules file did not read back the lock: $reply"

    say "positive: /invtweaks sort with slot 9 locked via ctl chat"
    ctl chat "/invtweaks sort" >/dev/null
    ctl wait 3
    reply=$(chat | grep "invtweaks:" | tr '\n' '|')
    echo "  chat reply: $reply"
    echo "$reply" | grep -q "(1 slot(s) locked)" \
        || fail "the sort did not report the locked slot: $reply"
    echo "  after sort: slot 9 = $(slot9_item), slot 10 = $(slot10_item)"
    if [ "$SELFTEST" = config-rules ]; then
        say "SELFTEST: assert the unlocked sorted order (must fail on the real build)"
        [ "$(slot9_item)" = "minecraft:apple" ] || fail "SELFTEST did not fail: slot 9 was $(slot9_item)"
        echo "PASS: SELFTEST inverted assertion held"
        exit 0
    fi
    [ "$(slot9_item)" = "minecraft:stone" ] || fail "the locked slot 9 changed to $(slot9_item)"
    [ "$(slot10_item)" = "minecraft:apple" ] || fail "slot 10 changed to $(slot10_item)"
    echo "PASS: /invtweaks lock 9 kept stone in slot 9 and apple in slot 10 through /invtweaks sort"
    exit 0
fi

setup_inventory

say "positive: /invtweaks sort via ctl chat, then read the parsed slot order"
ctl chat "/invtweaks sort" >/dev/null
ctl wait 3
reply=$(chat | grep "invtweaks:" | tr '\n' '|')
echo "  chat reply: $reply"
echo "$reply" | grep -q "sorted [0-9]* stacks into slots 9-35" || fail "no parsed sort reply: $(chat | tr '\n' '|')"
after=$(main_order)
echo "  slot order after sort: $after"
[ "$(hotbar0)" = "minecraft:stick" ] || fail "the locked hotbar stack moved"

if [ "$SELFTEST" = 1 ]; then
    say "SELFTEST: assert the scrambled order (must fail on the real build)"
    [ "$after" = "$SCRAMBLED" ] || fail "SELFTEST did not fail: the order was $after"
    echo "PASS: SELFTEST inverted assertion held"
    exit 0
fi

[ "$after" = "$SORTED" ] || fail "slot order $after != $SORTED"
echo "PASS: /invtweaks sort reordered slots 9-13 into parsed item-id order $after, hotbar 0 locked"
