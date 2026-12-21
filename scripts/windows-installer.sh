#!/usr/bin/env bash
# Builds the Windows installer from programs that are already built. Run it in Git Bash.
# Inno Setup is downloaded once into target/, checked, and used from there: nothing is installed.
#
#   scripts/windows-installer.sh [folder with the .exe files] [output folder]
set -euo pipefail
cd "$(dirname "$0")/.."

bin=$(cygpath -aw "${1:-target/release}")
mkdir -p "${2:-dist}"
out=$(cygpath -aw "${2:-dist}")
version=$(tr -d '\r' < Cargo.toml | sed -nE 's/^version = "([^"]+)"$/\1/p' | sed -n 1p)

inno_version=6.7.3
inno_sha256=9c73c3bae7ed48d44112a0f48e66742c00090bdb5bef71d9d3c056c66e97b732
tools=target/inno-$inno_version

# Keep Git Bash from reading /OPTIONS as paths.
export MSYS2_ARG_CONV_EXCL='*'

if [ ! -f "$tools/ISCC.exe" ]; then
  mkdir -p target
  curl -sfL --retry 3 -o target/innosetup.exe \
    "https://github.com/jrsoftware/issrc/releases/download/is-${inno_version//./_}/innosetup-$inno_version.exe"
  echo "$inno_sha256  target/innosetup.exe" | sha256sum -c -
  target/innosetup.exe /PORTABLE=1 /CURRENTUSER /VERYSILENT /SUPPRESSMSGBOXES /NORESTART "/DIR=$(cygpath -aw "$tools")"
fi

"$tools/ISCC.exe" /Qp "/DVersion=$version" "/DBinDir=$bin" "/DOutDir=$out" installer/highwater.iss
ls -l "${2:-dist}"/highwater-v"$version"-windows-x64-setup.exe
