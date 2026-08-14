#!/usr/bin/env bash
# Device acceptance for the keyboard: proves FeatherKey is the keyboard that
# actually came up, and that a key tap actually inserts text.
#
# WHY THIS EXISTS
# ---------------
# A screenshot of a keyboard is not evidence that the keyboard works, and
# `mInputShown=true` is not evidence that OUR keyboard works. Both were used to
# report an IME fix as verified three times; all three were wrong:
#
#   * two rounds were verified by screenshot alone, so an input path that
#     deadlocked on first use went unnoticed until the user typed;
#   * the third checked `mInputShown` only. FeatherKey had failed, Android had
#     silently fallen back to the AOSP keyboard, and the check went green
#     against a DIFFERENT IME.
#
# So this script asserts three things a screenshot cannot:
#   1. `mCurImeId` is the IME under test — not whatever Android fell back to;
#   2. the IME window is actually shown;
#   3. tapping a letter key changes the focused field's text.
#
# Exit code is the verdict. Never report a device fix as working without it.
#
# Usage: apps/android/tools/verify-on-device.sh [serial] [ime-id]
set -uo pipefail

SERIAL="${1:-$(adb devices | awk 'NR==2{print $1}')}"
IME="${2:-com.featherkey/.ime.FeatherKeyImeService}"
URL="https://example.com"
fail=0
say() { printf '%s\n' "$*"; }
bad() { printf 'FAIL: %s\n' "$*"; fail=1; }

[ -n "$SERIAL" ] || { say "no device"; exit 1; }
a() { adb -s "$SERIAL" "$@"; }
say "device=$SERIAL ime=$IME"

# --- the IME under test must be the selected one ----------------------------
# Deliberately does NOT force-stop the IME process: killing the currently
# selected IME wedges the input-method manager on at least one device (Pixel 8
# Pro, Android 17) so that it never binds again until reboot. `adb install -r`
# already restarts the process, which is all a fresh build needs.
a shell ime enable "$IME" >/dev/null 2>&1
a shell ime set "$IME" >/dev/null 2>&1
sleep 2
sel=$(a shell settings get secure default_input_method 2>/dev/null | tr -d '\r')
[ "$sel" = "$IME" ] || bad "could not select '$IME' (settings say '$sel') — everything below would measure another keyboard"

# --- open a real text field and focus it ------------------------------------
# Focusing is retried rather than assumed: a tap that lands while the page is
# still loading silently does nothing, and an unfocused field would look
# identical to a broken keyboard.
a shell am force-stop app.vanadium.browser >/dev/null 2>&1
a shell am start -a android.intent.action.VIEW -d "$URL" >/dev/null 2>&1
sleep 6
shown=false
for attempt in 1 2 3; do
    a shell input touchscreen tap 390 176 >/dev/null 2>&1
    for _ in 1 2 3 4 5 6; do
        sleep 1
        shown=$(a shell dumpsys input_method 2>/dev/null | grep -m1 -o 'mInputShown=[a-z]*' | sed 's/.*=//' | tr -d '\r')
        [ "$shown" = "true" ] && break
    done
    [ "$shown" = "true" ] && break
    a shell input keyevent KEYCODE_BACK >/dev/null 2>&1; sleep 1
done

cur=$(a shell dumpsys input_method 2>/dev/null | grep -m1 -o 'mCurImeId=[^ ]*' | sed 's/.*=//' | tr -d '\r')

# 1. identity — the check that would have caught the silent LatinIME fallback
case "$cur" in
  "$IME") say "  ok   current IME is the one under test" ;;
  *)      bad "current IME is '$cur', not '$IME' — Android fell back; a green check here would be measuring the WRONG keyboard" ;;
esac

# 2. it is on screen
[ "$shown" = "true" ] && say "  ok   IME window is shown" || bad "IME window not shown (mInputShown=$shown)"

# --- 3. typing actually inserts text ----------------------------------------
# Key position is derived from the IME window, not hard-coded: the middle letter
# row sits below the suggestion strip (42dp) and one and a half rows (52dp) down.
# The `Frames:` line sits ~30 lines below the window header, not 2.
#
# `u[0-9]+`, not `u0`: on a multi-user device the IME runs as the foreground
# user, which is not user 0. A Pixel 8 Pro with work/secondary profiles reports
# `Window{... u11 InputMethod}`, and hardcoding u0 made this lookup find nothing
# and fail the whole run — on a build that was fine.
frame=$(a shell dumpsys window windows 2>/dev/null | grep -A40 -E 'Window #.*u[0-9]+ InputMethod\}' | grep -m1 -oE 'frame=\[0,[0-9]+\]')
# frame=[0,1569] -> 1569 (the SECOND number; the first is the x origin)
top=$(printf '%s' "$frame" | sed 's/.*,\([0-9]*\)\]/\1/')
dens=$(a shell wm density 2>/dev/null | grep -oE '[0-9]+' | head -1)
if [ -n "$top" ] && [ -n "$dens" ]; then
    d=$(awk "BEGIN{print $dens/160}")
    y=$(awk "BEGIN{printf \"%d\", $top + (42 + 52*1.5)*$d}")
    x=$(awk "BEGIN{printf \"%d\", 103}")
    before=$(a shell uiautomator dump /sdcard/fk_before.xml >/dev/null 2>&1; a shell cat /sdcard/fk_before.xml 2>/dev/null | tr -d '\r')
    a shell input touchscreen tap "$x" "$y" >/dev/null 2>&1
    sleep 2
    after=$(a shell uiautomator dump /sdcard/fk_after.xml >/dev/null 2>&1; a shell cat /sdcard/fk_after.xml 2>/dev/null | tr -d '\r')
    a shell rm -f /sdcard/fk_before.xml /sdcard/fk_after.xml >/dev/null 2>&1
    if [ -z "$before" ] || [ -z "$after" ]; then
        bad "could not read the UI tree — typing is UNVERIFIED (do not report success)"
    elif [ "$before" = "$after" ]; then
        bad "tapping a letter key at ($x,$y) changed nothing — the input path is dead"
    else
        say "  ok   a key tap changed the focused field"
    fi
else
    bad "could not locate the IME window — typing is UNVERIFIED (do not report success)"
fi

# still ours, and still up, after typing
cur2=$(a shell dumpsys input_method 2>/dev/null | grep -m1 -o 'mCurImeId=[^ ]*' | sed 's/.*=//' | tr -d '\r')
[ "$cur2" = "$IME" ] || bad "IME changed to '$cur2' while typing — it failed and Android swapped it out"

echo
if [ "$fail" -eq 0 ]; then echo "verify-on-device: PASSED"; else echo "verify-on-device: FAILED"; fi
exit "$fail"
