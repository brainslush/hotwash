#!/usr/bin/env bash
# hemtt build of the addons (.hemttout/build/addons/hotwash_main.pbo, hotwash_ace.pbo: every folder
# under addons/). The CBA headers it includes
# (\x\cba\addons\main\script_macros.hpp) come from `mise run get-cba`. Writes
# addons/main/script_build.hpp (git-ignored) first: ADDON_GIT, the commit the addon is built from
# (short hash, `-dirty` with uncommitted changes).
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ ! -f include/x/cba/addons/main/script_macros.hpp ]; then
  echo "no CBA headers under include/x/cba/addons/main/: run 'mise run get-cba' first" >&2
  exit 1
fi
git=$(git rev-parse --short HEAD 2> /dev/null || echo unknown)
[ -n "$(git status --porcelain --untracked-files=no 2> /dev/null)" ] && git="$git-dirty"
printf '// Written by tools/dev/build_mod.sh; not in git.\n#define ADDON_GIT "%s"\n' "$git" > addons/main/script_build.hpp
hemtt build
ls -l .hemttout/build/addons/*.pbo
echo "addon build $git"
