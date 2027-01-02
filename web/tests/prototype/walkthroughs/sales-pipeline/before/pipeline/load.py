"""Reads what the tills sent, one JSON object for each line."""
import json


def load(path):
    with open(path) as lines:
        return [json.loads(line) for line in lines]
