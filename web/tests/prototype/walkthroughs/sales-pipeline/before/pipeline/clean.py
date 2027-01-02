"""Leaves out what is no sale."""


def clean(events):
    return [one for one in events if one["cents"] > 0]
