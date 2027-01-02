import argparse
import json
from pathlib import Path

from .plan import plan


def main():
    parser = argparse.ArgumentParser(prog="tidy", description="Name pictures after the time they were taken.")
    parser.add_argument("folder", type=Path)
    parser.add_argument("--yes", action="store_true", help="rename them; without it, only show what would happen")
    parser.add_argument("--json", action="store_true", help="print one JSON object, for other programs")
    options = parser.parse_args()

    if not options.folder.is_dir():
        parser.error(f"{options.folder} is not a folder")

    moves = [(file, to) for file, to in plan(options.folder) if file != to]
    if options.json:
        print(json.dumps({"renamed": options.yes, "files": {a.name: b.name for a, b in moves}}, indent=2))
    else:
        for file, to in moves:
            print(f"{file.name:<14} → {to.name}")
    if options.yes:
        for file, to in moves:
            file.rename(to)
    elif not options.json:
        print(f"\n{len(moves)} to rename. Nothing is changed yet: add --yes.")
    return 0 if options.yes or not moves else 3
