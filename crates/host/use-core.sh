#!/usr/bin/env bash
# For a job of GitHub's: installs the pinned core, and tells the steps after this one where it is. With that, the
# browser tests run with it too.
set -euo pipefail
"$(dirname "$0")/pinned/install.sh"
echo "$HOME/.local/bin" >> "${GITHUB_PATH:?}"
echo "HOPPER_TEST_CORE=$HOME/.local/bin/herdr-core" >> "${GITHUB_ENV:?}"
