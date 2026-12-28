#!/usr/bin/env bash
# Installs the pinned core of Herdr into ~/.local/bin, for the engines' tests on a machine of GitHub's.
set -euo pipefail
cd "$(dirname "$0")"
version=$(sed -n 's/^ *rev: v//p' .pre-commit-config.yaml)
curl -fsSL https://releases.herdr.dev/core/install.sh | HC_VERSION=${version:?} sh
[[ $(~/.local/bin/herdr-core --version) == "hc $version" ]]
