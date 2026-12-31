#!/bin/sh
# Installs Hopper, or brings it up to date. `hopper upgrade` runs this same file.
#
#   curl -fsSL https://raw.githubusercontent.com/btimothy-har/hopper/main/scripts/install.sh | sh
#
# It downloads the newest release for this machine, checks it, and lets the program in it do the rest.
# HOPPER_RELEASES is another place to download from. The first argument is a version that is not worth installing again.
set -eu

# Everything is in a function, so that a download of this file that is cut short does nothing.
main() {
  releases=${HOPPER_RELEASES:-https://github.com/btimothy-har/hopper/releases/latest/download}
  known=${1:-}
  for tool in curl tar; do
    command -v "$tool" >/dev/null 2>&1 || fail "$tool is missing: install it first"
  done
  case $(uname -s) in
    Linux) os=linux ;;
    Darwin) os=macos ;;
    *) fail "there is no Hopper for $(uname -s)" ;;
  esac
  case $(uname -m) in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) fail "there is no Hopper for $(uname -m)" ;;
  esac
  [ "$os-$arch" != macos-x86_64 ] || fail "there is no Hopper for a Mac with an Intel processor"
  file=hopper-$os-$arch.tar.gz
  folder=$(mktemp -d)
  trap 'rm -rf "$folder"' EXIT
  for name in "$file" SHA256SUMS; do
    curl -fsSL "$releases/$name" -o "$folder/$name" || fail "$releases/$name cannot be downloaded"
  done
  cd "$folder"
  if command -v sha256sum >/dev/null 2>&1; then found=$(sha256sum "$file"); else found=$(shasum -a 256 "$file"); fi
  wanted=$(awk -v file="$file" '$2 == file { print $1 }' SHA256SUMS)
  [ -n "$wanted" ] || fail "SHA256SUMS does not name $file"
  [ "${found%% *}" = "$wanted" ] || fail "the download is damaged: try again"
  tar -xzf "$file"
  version=$(./hopper version) || fail "this release does not run on this machine"
  if [ "$version" = "hopper $known" ]; then
    # Only for the person to read. A reader that has gone must neither stop the check nor kill this shell with SIGPIPE.
    (trap '' PIPE; printf 'Hopper %s is the newest there is.\n' "$known") 2>/dev/null || :
    return
  fi
  ./hopper install
}

fail() {
  printf 'hopper: %s\n' "$*" >&2
  exit 1
}

main "$@"
