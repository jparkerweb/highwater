#!/usr/bin/env bash
# Installs, updates and uninstalls Highwater for real, checking each step. It changes the user's
# PATH and Start menu, so it only runs on a throwaway machine such as GitHub's.
#
#   CI=true scripts/test-windows-installer.sh path/to/setup.exe
set -euo pipefail
[ "${CI:-}" = true ] || { echo "This changes your PATH and Start menu. It's meant for CI." >&2; exit 1; }
export MSYS2_ARG_CONV_EXCL='*'

setup=$1
app="$(cygpath -u "$LOCALAPPDATA")/Programs/Highwater"
data="$(cygpath -u "$APPDATA")/Highwater"
link="$(cygpath -u "$APPDATA")/Microsoft/Windows/Start Menu/Programs/Highwater.lnk"
log="$(cygpath -u "$RUNNER_TEMP")/setup.log"

fail() { echo "::error::$*"; cat "$log" 2>/dev/null || true; exit 1; }
user_path() { reg query 'HKCU\Environment' /v Path | tr -d '\r' | sed -nE 's/^ +Path +//p'; }
install() {
  timeout 120 "$setup" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART "/LOG=$(cygpath -w "$log")" || fail "setup ended with $?"
}

reg add 'HKCU\Environment' /v Path /t REG_EXPAND_SZ /d '%USERPROFILE%\keep me;C:\Also Keep' /f > /dev/null
before=$(user_path)
mkdir -p "$data"
echo '{"check_updates":false}' > "$data/settings.json"

echo "== Install"
install
[ -f "$app/highwater.exe" ] && [ -f "$app/tide.exe" ] || fail "the programs are missing"
[ -f "$link" ] || fail "the Start menu entry is missing"
[ "$(user_path)" = "$before;$(cygpath -w "$app")" ] || fail "PATH is wrong: $(user_path)"

echo "== Update, with both programs running"
"$app/highwater.exe" --sample --quiet & window=$!
# Started apart from this job's terminal, as an agent would start it.
powershell -NoProfile -Command "Start-Process -WindowStyle Hidden -FilePath '$(cygpath -w "$app/tide.exe")' -ArgumentList 'mcp'"
sleep 5
kill -0 "$window" 2>/dev/null && echo "highwater is running" || echo "highwater can't run on this machine, so only tide is tested"
tasklist | grep -qi '^tide.exe' || fail "tide isn't running"
echo old > "$app/LICENSE.txt"
install
if tasklist | grep -qi '^highwater.exe'; then fail "highwater was left running"; fi
tasklist | grep -qi '^tide.exe' || fail "the running tide was closed, but should keep going"
[ -f "$app/tide.exe.old" ] || fail "the running tide wasn't moved aside"
[ "$(head -c 3 "$app/LICENSE.txt")" != old ] || fail "the files weren't replaced"
[ "$(user_path)" = "$before;$(cygpath -w "$app")" ] || fail "PATH changed on update: $(user_path)"

echo "== Update again, once tide has stopped"
taskkill /F /IM tide.exe > /dev/null
sleep 2
install
[ ! -e "$app/tide.exe.old" ] || fail "the old tide wasn't cleaned up"

echo "== Uninstall"
timeout 120 "$app/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART || fail "uninstall ended with $?"
for _ in $(seq 30); do [ -e "$app" ] || break; sleep 1; done
[ ! -e "$app" ] || fail "files were left behind: $(ls "$app")"
[ ! -e "$link" ] || fail "the Start menu entry was left behind"
[ "$(user_path)" = "$before" ] || fail "PATH wasn't restored: $(user_path)"
[ -f "$data/settings.json" ] || fail "the settings were deleted"
echo "All good"
