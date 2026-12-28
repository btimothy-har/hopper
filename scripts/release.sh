#!/usr/bin/env bash
# Builds the release file for this machine into target/release-files, and uploads nothing.
#
# macOS gives hopper-macos-<arch>.tar.gz and Linux hopper-linux-<arch>.tar.gz. The one for Linux is static, so it
# runs on any distribution. It needs the musl target of Rust and musl-gcc.
# HOPPER_WEB_BUILT=1 takes web/dist as it is, for a machine without Node.
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { printf 'release: %s\n' "$*" >&2; exit 1; }

arch=$(uname -m)
[[ $arch == arm64 ]] && arch=aarch64
case $(uname -s) in
  Darwin) name=hopper-macos-$arch target='' ;;
  Linux) name=hopper-linux-$arch target=$arch-unknown-linux-musl ;;
  *) fail "there is no release for $(uname -s)" ;;
esac

if [[ ${HOPPER_WEB_BUILT:-} != 1 ]]; then
  (cd web && pnpm install --frozen-lockfile && pnpm build)
fi
[[ -f web/dist/index.html ]] || fail "web/dist is empty: build the web app first"

# Messages of a panic name source files. Nobody needs to know where they were on this machine.
root=$PWD
cargo_home=${CARGO_HOME:-$HOME/.cargo}
rust=$(rustc --print sysroot)
RUSTFLAGS="--remap-path-prefix=$root=hopper --remap-path-prefix=$cargo_home=cargo"
export RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$rust=rust"
export CARGO_TARGET_DIR=$root/target/release-build
cargo build --locked --release -p hopper ${target:+--target "$target"}
program=$CARGO_TARGET_DIR/${target:+$target/}release/hopper

# grep reads to the end here, since a pipe that closes early would look like a failure.
if grep -aF -e "$HOME" -e "$root" "$program" >/dev/null; then
  fail "the program holds a path of this machine"
fi
if [[ -z $target ]] && otool -L "$program" | tail -n +2 | grep -vE '^\s+(/usr/lib|/System)/' >&2; then
  fail "the program needs a library that other Macs do not have"
fi

out=$root/target/release-files
mkdir -p "$out"
# Without the name of whoever builds it, and without what macOS would add.
if tar --version | grep -q GNU; then
  owner=(--owner=root:0 --group=root:0)
else
  owner=(--uid 0 --gid 0 --uname root --gname root --no-xattrs --no-mac-metadata)
fi
tar -czf "$out/$name.tar.gz" "${owner[@]}" -C "$(dirname "$program")" hopper
printf '%s\n' "$out/$name.tar.gz"
