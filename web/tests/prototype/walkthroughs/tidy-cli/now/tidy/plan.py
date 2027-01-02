"""What each picture is going to be called."""
from datetime import datetime

PICTURES = {".jpg", ".jpeg", ".png", ".heic"}


def new_name(file):
    taken = datetime.fromtimestamp(file.stat().st_mtime)
    return taken.strftime("%Y-%m-%d_%H-%M") + file.suffix.lower()


def plan(folder):
    moves = []
    used = set()
    for file in sorted(folder.iterdir()):
        if file.suffix.lower() not in PICTURES:
            continue
        wanted = file.with_name(new_name(file))
        to = wanted
        count = 2
        while to in used or (to.exists() and to != file):
            to = wanted.with_stem(f"{wanted.stem}_{count}")
            count += 1
        used.add(to)
        moves.append((file, to))
    return moves
