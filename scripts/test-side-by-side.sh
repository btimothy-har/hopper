#!/usr/bin/env bash
# All of Rust's tests, with the slow programs at once. CI runs it on macOS, where one after another takes about twice
# as long. Each line says which group it is from, and a failure in any group fails the whole.
set -euo pipefail
cd "$(dirname "$0")/.."
all=(cargo test --locked --workspace --all-features --no-fail-fast)

# Cargo is asked for the test programs, so that a new one is never left out.
names=$(cargo metadata --no-deps --locked --format-version 1 |
  jq -r '.packages[].targets[] | select(.kind == ["test"]) | .name' | sort -u)
others=()
for name in $names; do
  case $name in
    binary | fake | real_core) ;;
    *) others+=(--test "$name") ;;
  esac
done

# The slow programs have a group of their own. Every program that is in none of them is in `rest`.
binary() { "${all[@]}" --test binary; }
core() { "${all[@]}" --test fake --test real_core; }
rest() { "${all[@]}" "${others[@]}"; }
units() {
  local failed=0
  "${all[@]}" --lib --bins || failed=1
  # Cargo runs these only by themselves.
  "${all[@]}" --doc || failed=1
  return "$failed"
}

# Built once first, so that the groups do not wait for each other's build.
"${all[@]}" --no-run
cargo build --locked --workspace --all-features --bin hopper --examples

prefixed() {
  local line
  while IFS= read -r line || [[ -n $line ]]; do printf '%s| %s\n' "$1" "$line"; done
}
groups=(binary core rest units)
pids=()
for group in "${groups[@]}"; do
  ("$group" 2>&1 | prefixed "$group") &
  pids+=($!)
done
failed=()
for i in "${!groups[@]}"; do
  wait "${pids[i]}" || failed+=("${groups[i]}")
done
if ((${#failed[@]})); then
  echo "Tests failed in: ${failed[*]}. Look for the lines that start with that name." >&2
  exit 1
fi
