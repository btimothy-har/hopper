"""Adds up the sales of a day."""
from collections import defaultdict
from datetime import date, timedelta

from settings import DAYS_AGAIN


def daily(events):
    totals = defaultdict(int)
    for one in events:
        totals[one["sold_at"][:10]] += one["cents"]
    return dict(sorted(totals.items()))


def write(db, totals, today):
    """Writes the last days again, since a till that was offline sends its sales later."""
    for back in range(DAYS_AGAIN):
        day = str(date.fromisoformat(today) - timedelta(days=back))
        db.execute(
            "insert into daily (day, cents) values (?, ?)"
            " on conflict (day) do update set cents = excluded.cents",
            (day, totals.get(day, 0)),
        )
