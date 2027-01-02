# Makes a folder of pretend pictures and runs both versions on it.
here=$(cd "$(dirname "$0")" && pwd); export PYTHONDONTWRITEBYTECODE=1 TZ=UTC COLUMNS=78
fresh() { dir=$(mktemp -d)/trip; mkdir "$dir"; while read -r at name; do echo "$name" > "$dir/$name"; touch -t "$at" "$dir/$name"; done <<'LIST'
202612280914 IMG_2041.JPG
202612280914 IMG_2042.JPG
202612281130 IMG_2043.JPG
202612290802 boat.png
202612290815 notes.txt
LIST
}
run() { # version, output, arguments
  fresh; out="$here/$2"; shift_v=$1; shift 2
  { echo "\$ tidy trip $*"; (cd "$dir/.." && PYTHONPATH="$here/$shift_v" python3 -m tidy trip "$@" 2>&1); code=$?; echo; echo "exit code $code"; echo; echo "\$ ls trip"; ls "$dir"; } > "$out"; }
run before run-before.txt
run now run-now.txt
run now run-yes.txt --yes
run now run-json.txt --json
for v in before now; do { echo "\$ tidy --help"; PYTHONPATH="$here/$v" python3 -m tidy --help; } > "$here/help-$v.txt"; done
