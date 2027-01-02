import argparse
from pathlib import Path

from .plan import plan


def main():
    parser = argparse.ArgumentParser(prog="tidy", description="Name pictures after the time they were taken.")
    parser.add_argument("folder", type=Path)
    folder = parser.parse_args().folder
    for file, to in plan(folder):
        file.rename(to)
    print("Done.")
    return 0
