#!/usr/bin/env bash
# All of Rust's tests, with the slow programs at once. CI runs it on macOS, where one after another takes about twice
# as long. Each line says which group it is from, and a failure in any group fails the whole.
#
# Everything is built before the first group starts, and then nothing builds: cargo puts a program there anew also when
# there is nothing to build, and on macOS a test that starts it just then finds none (decision 120).
set -euo pipefail
cd "$(dirname "$0")/.."
notes=$(mktemp -d)
trap 'rm -rf "$notes"' EXIT
failed=()

# Asked for the whole workspace, cargo also builds the programs that tests start, the examples included.
all=(cargo test --locked --workspace --all-features)
"${all[@]}" --no-run --message-format=json-render-diagnostics > "$notes/built.json"
# Only cargo runs these, so they come first.
"${all[@]}" --no-fail-fast --doc || failed+=(documentation)

jq -r 'select(.reason == "compiler-artifact" and .executable != null)
  | [.profile.test, .target.kind[0], .target.name, .manifest_path, .executable] | @tsv' \
  "$notes/built.json" | sort -u > "$notes/programs"

# The slow programs have a group of their own. Every test program that is in none of them is in `rest`, and what tests a
# crate from within is in `units`.
groups=(binary core rest units)
for group in "${groups[@]}"; do : > "$notes/$group"; done
while IFS=$'\t' read -r is_test kind name manifest program; do
  [[ $is_test == true ]] || continue
  case "$kind $name" in
    "test binary") group=binary ;;
    "test fake" | "test real_core") group=core ;;
    "test "*) group=rest ;;
    *) group=units ;;
  esac
  printf '%s\t%s\n' "$(dirname "$manifest")" "$program" >> "$notes/$group"
done < "$notes/programs"

# Which file each built program is. One that was put there anew is another file.
files() {
  local program
  cut -f5 "$notes/programs" | while IFS= read -r program; do
    ls -i "$program" 2> /dev/null || echo "gone $program"
  done
}
# Runs what cargo would run, where cargo would run it.
run() {
  local folder program bad=0
  while IFS=$'\t' read -r folder program; do
    echo "     Running ${program#"$PWD/"}"
    (cd "$folder" && exec "$program" < /dev/null) || { echo "Failed: ${program#"$PWD/"}"; bad=1; }
  done < "$notes/$1"
  return "$bad"
}
prefixed() {
  local line
  while IFS= read -r line || [[ -n $line ]]; do printf '%s| %s\n' "$1" "$line"; done
}

files > "$notes/before"
export HOPPER_TEST_ALL_BUILT=1 CARGO="$PWD/scripts/no-cargo/cargo" PATH="$PWD/scripts/no-cargo:$PATH"
pids=()
for group in "${groups[@]}"; do
  (run "$group" 2>&1 | prefixed "$group") &
  pids+=($!)
done
for i in "${!groups[@]}"; do
  wait "${pids[i]}" || failed+=("${groups[i]}")
done

files > "$notes/after"
if ! diff "$notes/before" "$notes/after" > "$notes/anew"; then
  echo "Something built while the tests ran, and took these away from them for a moment:" >&2
  sed -nE 's/^< +[0-9]+ /  /p' "$notes/anew" >&2
  failed+=("what was built")
fi
if ((${#failed[@]})); then
  names=$(printf ', %s' "${failed[@]}")
  echo "Tests failed in: ${names:2}. Look for the lines that start with that name." >&2
  exit 1
fi
