"""What each picture is going to be called."""
from datetime import datetime


def new_name(file):
    taken = datetime.fromtimestamp(file.stat().st_mtime)
    return taken.strftime("%Y-%m-%d_%H-%M") + file.suffix.lower()


def plan(folder):
    return [(file, file.with_name(new_name(file))) for file in sorted(folder.iterdir()) if file.is_file()]
