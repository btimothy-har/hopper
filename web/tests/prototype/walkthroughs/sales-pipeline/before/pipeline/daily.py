"""Adds up the sales of a day."""
from collections import defaultdict


def daily(events):
    totals = defaultdict(int)
    for one in events:
        totals[one["arrived_at"][:10]] += one["cents"]
    return dict(sorted(totals.items()))


def write(db, totals, today):
    db.execute("insert into daily (day, cents) values (?, ?)", (today, totals.get(today, 0)))
