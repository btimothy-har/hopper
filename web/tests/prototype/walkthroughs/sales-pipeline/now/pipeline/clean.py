"""Leaves out what is no sale, and what was sent twice."""


def clean(events):
    sales = [one for one in events if one["cents"] > 0]
    return once(sales)


def once(events):
    """A till sends again until it gets an answer, always with the same id. The first one counts."""
    seen = set()
    kept = []
    for one in sorted(events, key=lambda one: one["arrived_at"]):
        if one["id"] in seen:
            continue
        seen.add(one["id"])
        kept.append(one)
    return kept
