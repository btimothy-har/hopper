#!/usr/bin/env bash
# What `make linux` runs inside its container, on the copy of the source in /work: what CI's jobs for Linux run.
set -euo pipefail
cd /work

# For systemd, which some tests install Hopper into.
XDG_RUNTIME_DIR=/run/user/$(id -u)
export XDG_RUNTIME_DIR
# It starts beside the container, so give it a moment. `degraded` is a unit that failed and none of the tests'.
for _ in $(seq 150); do
  state=$(systemctl --user is-system-running 2>/dev/null || true)
  [[ $state != running && $state != degraded ]] || break
  sleep 0.2
done
if [[ $state != running && $state != degraded ]]; then
  echo "systemd did not start for the container's user: ${state:-no answer}" >&2
  exit 1
fi

# A missing core, service or nginx is a failure and not a skip. `HOPPER_TEST_CORE`, from the image, does that in the
# browser.
export HOPPER_REQUIRE_CORE=1 HOPPER_REQUIRE_SERVICE=1 HOPPER_REQUIRE_NGINX=1 CI=true
# The downloads stay from one run to the next, the build output does not, so it is kept small.
export CARGO_HOME=/cache/cargo pnpm_config_store_dir=/cache/pnpm
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0

# `make layout` asks git which files there are.
git init -q
git add -A

make check-rust check-web
