#!/usr/bin/env bash
# `make linux` and `make linux-clean`. No folder of this machine is shared into the container, only a copy goes in.
set -euo pipefail
cd "$(dirname "$0")/.."

image=localhost/hopper-linux
volume=hopper-linux-cache
label=hopper.linux
# A run that nobody is left to end is ended by this, in seconds.
longest=3600

fail() {
  echo "make linux: $*" >&2
  exit 1
}

command -v podman >/dev/null ||
  fail "podman is not installed. Install it from https://podman.io, then run: podman machine init && podman machine start"
podman info >/dev/null 2>&1 ||
  fail "podman does not answer. On a Mac its machine has to run: podman machine start, or podman machine init first" \
    "where there is none. \`podman info\` says more"

running() {
  podman ps --quiet --filter "label=$label"
}

# Every image that this made, by its name, or by its id where it has none: two working copies that build at once leave
# one of the two without a name, which only its label tells from other people's.
ours() {
  podman images --filter "label=$label" --format '{{.Repository}} {{.Tag}} {{.ID}}' |
    awk '{ print ($1 == "<none>" ? $3 : $1 ":" $2) }'
}

case ${1:-run} in
  clean)
    [[ -z $(running) ]] || fail "a run is going on. Wait for it to end, then run make linux-clean again"
    for each in $(podman ps --all --quiet --filter "label=$label"); do
      podman rm "$each" >/dev/null
    done
    for each in $(ours); do
      podman rmi "$each" >/dev/null
      echo "removed the image $each"
    done
    if podman volume exists "$volume"; then
      podman volume rm "$volume" >/dev/null
      echo "removed the volume $volume"
    fi
    echo "The base image docker.io/library/debian:trixie-slim is left, since others may use it."
    exit 0
    ;;
  run) ;;
  *) fail "it takes nothing, or \`clean\`" ;;
esac

rust=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
pnpm=$(sed -n 's/.*"packageManager": "pnpm@\([^"+]*\).*/\1/p' web/package.json)
[[ -n $rust && -n $pnpm ]] || fail "rust-toolchain.toml or web/package.json no longer says a version the way it did"
# What the image is made of. Another working copy with the same gets the same image.
made_of=$({
  cat crates/host/linux/Containerfile crates/host/pinned/install.sh crates/host/pinned/.pre-commit-config.yaml
  echo "$rust $pnpm"
} | shasum -a 256 | cut -c1-12)

name=hopper-linux-$$-$RANDOM
login=$(mktemp)
end() {
  podman rm --force --time 0 "$name" >/dev/null 2>&1 || true
  # An image that lost its name to a build beside this one. The last run to end removes it.
  for each in $(ours); do
    [[ $each == *:* ]] || podman rmi "$each" >/dev/null 2>&1 || true
  done
  rm -f "$login"
}
trap end EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
# All that is pulled is public. An empty file of logins keeps the person's own, and the helpers they name, out of it:
# podman asks those even where it pulls nothing.
echo '{}' >"$login"
export REGISTRY_AUTH_FILE=$login

if ! podman image exists "$image:$made_of"; then
  echo "make linux: building the image $image:$made_of. This takes a few minutes, once."
  # Without layers, a build leaves one image and nothing beside it.
  podman build --layers=false --force-rm --label "$label" \
    --build-arg "RUST_VERSION=$rust" --build-arg "PNPM_VERSION=$pnpm" \
    --tag "$image:$made_of" --file crates/host/linux/Containerfile crates/host
fi
# An image of other versions would stay for good. One that a run still uses is not removed, and goes another time.
for each in $(ours); do
  [[ $each == "$image:$made_of" ]] || podman rmi "$each" >/dev/null 2>&1 || true
done

podman run --detach --rm --name "$name" --label "$label" --systemd=always --timeout "$longest" \
  --volume "$volume:/cache" "$image:$made_of" /sbin/init >/dev/null

# What is committed or could be: not what git ignores, and nothing outside of this folder. A file that was deleted and
# is still in git's list is left out.
git ls-files -z --cached --others --exclude-standard --deduplicate |
  while IFS= read -r -d '' file; do
    if [[ -e $file || -L $file ]]; then printf '%s\0' "$file"; fi
  done |
  COPYFILE_DISABLE=1 tar --null -T - -cf - |
  podman exec --interactive --user tester "$name" tar -xf - -C /work

# Waited for from the side, so that a signal ends the container at once and not after the tests.
status=0
podman exec --user tester --workdir /work "$name" ./crates/host/linux/inside.sh &
wait $! || status=$?

size=$(podman image inspect --format '{{.Size}}' "$image:$made_of")
downloads=$(podman exec "$name" du -sh /cache 2>/dev/null | cut -f1) || downloads='?'
echo
echo "make linux: kept for the next run, for every working copy: the image $image:$made_of" \
  "($((size / 1000000)) MB) and the volume $volume ($downloads). make linux-clean removes both."
if ((status)); then
  echo "make linux: failed with $status" >&2
fi
exit "$status"
