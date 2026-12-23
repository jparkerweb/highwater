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
desktop="$(cygpath -u "$(powershell -NoProfile -Command "[Environment]::GetFolderPath('Desktop')" | tr -d '\r')")/Highwater.lnk"
log="$(cygpath -u "$RUNNER_TEMP")/setup.log"
settings="$(cygpath -u "$RUNNER_TEMP")/settings-before.json"
window_works=no
app_ran=no

fail() { echo "::error::$*"; cat "$log" 2>/dev/null || true; exit 1; }
user_path() { reg query 'HKCU\Environment' /v Path | tr -d '\r' | sed -nE 's/^ +Path +//p'; }
# Without /SUPPRESSMSGBOXES a failing setup would wait here for a click.
run_setup() { timeout 120 "$setup" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART "/LOG=$(cygpath -w "$log")" "$@"; }
install() { run_setup "$@" || fail "setup ended with $?"; }

running() { tasklist /FI "IMAGENAME eq $1.exe" | grep -qi "^$1.exe"; }
# Setup opened Highwater, or tried to: the second argument is what its log then says.
opened() {
  if [ "$window_works" = yes ]; then
    for _ in $(seq 20); do running highwater && break; sleep 1; done
    running highwater || fail "$1"
    app_ran=yes
    # Time to start listening for --quit.
    sleep 5
    "$app/highwater.exe" --quit
    for _ in $(seq 10); do running highwater || break; sleep 1; done
    if running highwater; then fail "highwater didn't quit when asked"; fi
  else
    tr -d '\r' < "$log" | grep -A 3 -e "$2" | grep -qiF "$(cygpath -w "$app/highwater.exe")" || fail "$1"
  fi
}

# Keeps a file open so it can be read but not renamed, replaced or deleted, until release.
held=$(cygpath -u "$RUNNER_TEMP")/held
hold() {
  rm -f "$held"
  powershell -NoProfile -WindowStyle Hidden -Command "
    \$file = [IO.File]::Open('$(cygpath -w "$1")', 'Open', 'Read', 'Read')
    New-Item '$(cygpath -w "$held")' | Out-Null
    while (Test-Path '$(cygpath -w "$held")') { Start-Sleep -Milliseconds 200 }
    \$file.Close()" & holder=$!
  for _ in $(seq 30); do [ -e "$held" ] && return; sleep 1; done
  fail "couldn't hold $1 open"
}
release() { rm -f "$held"; wait "$holder" || true; }

# The app writes its own settings file once it has run, so then only our choice is compared.
kept() {
  if [ "$app_ran" = yes ]; then
    grep -qE '"check_updates": *false' "$data/settings.json" || fail "a setting was changed"
  else
    cmp "$data/settings.json" "$settings" || fail "the settings were changed"
  fi
  [ ! -e "$desktop" ] || fail "a desktop shortcut nobody asked for was added"
}

reg add 'HKCU\Environment' /v Path /t REG_EXPAND_SZ /d '%USERPROFILE%\keep me;C:\Also Keep' /f > /dev/null
before=$(user_path)
mkdir -p "$data"
echo '{"check_updates":false}' > "$data/settings.json"
cp "$data/settings.json" "$settings"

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
if kill -0 "$window" 2>/dev/null; then
  echo "highwater is running"
  window_works=yes
  app_ran=yes
else
  echo "highwater can't run on this machine, so only tide is tested"
fi
running tide || fail "tide isn't running"
echo old > "$app/LICENSE.txt"
install
if running highwater; then fail "highwater was left running"; fi
running tide || fail "the running tide was closed, but should keep going"
[ -f "$app/tide.exe.old" ] || fail "the running tide wasn't moved aside"
[ "$(head -c 3 "$app/LICENSE.txt")" != old ] || fail "the files weren't replaced"
[ "$(user_path)" = "$before;$(cygpath -w "$app")" ] || fail "PATH changed on update: $(user_path)"
kept

echo "== Update again, once tide has stopped"
taskkill /F /IM tide.exe > /dev/null
sleep 2
install
[ ! -e "$app/tide.exe.old" ] || fail "the old tide wasn't cleaned up"
kept

echo "== Update from inside Highwater, which opens it again"
install /REOPEN=1
opened "highwater wasn't opened again" '-- Run entry --'
kept

# Both programs are the ones from before, and nothing is left of the attempt.
put_back() {
  for name in highwater tide; do
    [ -f "$app/$name.exe" ] || fail "$name.exe is missing after a failed update"
    tail -c 3 "$app/$name.exe" | grep -q old || fail "$name.exe isn't the old one after a failed update"
    [ ! -e "$app/$name.exe.old" ] || fail "$name.exe.old was left behind by a failed update"
  done
  "$app/tide.exe" help > /dev/null || fail "tide doesn't run after a failed update"
  [ "$(user_path)" = "$before;$(cygpath -w "$app")" ] || fail "PATH changed on a failed update: $(user_path)"
  kept
}
# Extra bytes at the end tell the old programs from the new, and don't stop them running.
for name in highwater tide; do printf old >> "$app/$name.exe"; done

echo "== An update that can't move tide aside"
hold "$app/tide.exe"
if run_setup; then fail "setup said it worked, with tide.exe held open"; fi
put_back
if running highwater; then fail "highwater was opened without being asked to"; fi
release

echo "== An update that fails while copying, started from inside Highwater"
hold "$app/LICENSE.txt"
if run_setup /REOPEN=1; then fail "setup said it worked, with LICENSE.txt held open"; fi
put_back
opened "the old highwater wasn't opened again" 'Opening the old'
release

echo "== Update again, now that nothing is in the way"
install
for name in highwater tide; do
  if tail -c 3 "$app/$name.exe" | grep -q old; then fail "$name.exe wasn't replaced"; fi
  [ ! -e "$app/$name.exe.old" ] || fail "$name.exe.old wasn't cleaned up"
done
kept

echo "== Uninstall"
timeout 120 "$app/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART || fail "uninstall ended with $?"
for _ in $(seq 30); do [ -e "$app" ] || break; sleep 1; done
[ ! -e "$app" ] || fail "files were left behind: $(ls "$app")"
[ ! -e "$link" ] || fail "the Start menu entry was left behind"
[ "$(user_path)" = "$before" ] || fail "PATH wasn't restored: $(user_path)"
[ -f "$data/settings.json" ] || fail "the settings were deleted"
echo "All good"
