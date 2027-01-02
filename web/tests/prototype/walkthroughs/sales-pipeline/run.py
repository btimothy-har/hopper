"""Makes two weeks of sales for a made-up chain of shops, runs both versions on them, and writes what they gave."""
import csv, importlib, json, random, sqlite3, sys, tempfile, time
from datetime import datetime, timedelta
from pathlib import Path

here = Path(__file__).parent
rnd = random.Random(7)
start = datetime(2027, 1, 4)
events, truth = [], {}
n = 0
for d in range(14):
    day = start + timedelta(days=d)
    truth[str(day.date())] = 0
    for _ in range(int(rnd.gauss(1500, 90) * (1.5 if day.weekday() in (4, 5) else 1))):
        n += 1
        shop = rnd.choice(["North", "Market", "Harbour", "Station"])
        sold = day + timedelta(seconds=rnd.randint(8 * 3600, 20 * 3600))
        cents = rnd.randint(250, 4200)
        if rnd.random() < 0.01: cents = -cents
        one = {"id": f"s{n}", "shop": shop, "cents": cents, "sold_at": sold.isoformat(timespec="seconds")}
        arrived = sold + timedelta(seconds=rnd.randint(1, 20))
        # The harbour's line was down on the afternoon of the 13th: it sent everything the next morning.
        if shop == "Harbour" and d == 9 and sold.hour >= 13: arrived = start + timedelta(days=10, hours=8, seconds=rnd.randint(0, 900))
        events.append({**one, "arrived_at": arrived.isoformat(timespec="seconds")})
        if cents > 0: truth[str(day.date())] += cents
        # Our server answered slowly on the 9th, so the tills sent again.
        again = rnd.choice([1, 1, 2]) if d == 5 and 11 <= sold.hour < 17 and rnd.random() < .8 else (1 if rnd.random() < .004 else 0)
        for k in range(again):
            events.append({**one, "arrived_at": (arrived + timedelta(seconds=30 * (k + 1))).isoformat(timespec="seconds")})
events.sort(key=lambda e: e["arrived_at"])
tmp = Path(tempfile.mkdtemp()); src = tmp / "events.jsonl"
src.write_text("\n".join(json.dumps(e) for e in events))
res, steps, took = {}, {}, {}
for v in ("before", "now"):
    for m in [m for m in sys.modules if m.startswith("pipeline") or m == "settings"]: del sys.modules[m]
    sys.path.insert(0, str(here / v)); sys.dont_write_bytecode = True
    load, clean, daily = (importlib.import_module("pipeline." + x) for x in ("load", "clean", "daily"))
    db = sqlite3.connect(tmp / (v + ".db")); db.executescript((here / v / "schema.sql").read_text())
    t = time.perf_counter()
    for d in range(14):
        today = str((start + timedelta(days=d)).date())
        # Each night's run sees what has arrived by then.
        seen = [e for e in load.load(src) if e["arrived_at"][:10] <= today]
        daily.write(db, daily.daily(clean.clean(seen)), today)
    took[v] = time.perf_counter() - t
    res[v] = dict(db.execute("select day, cents from daily"))
    raw = load.load(src); c = clean.clean(raw)
    pos = [e for e in raw if e["cents"] > 0]
    steps[v] = [("Sent by the tills", len(raw)), ("After leaving out refunds", len(pos)), ("After leaving out repeats", len(c))]
    sys.path.pop(0)
def out(name, head, rows):
    with open(here / name, "w", newline="") as f: w = csv.writer(f, lineterminator="\n"); w.writerow(head); w.writerows(rows)
short = lambda d: datetime.fromisoformat(d).strftime("%-d Jan")
out("days.csv", ["day", "before", "now"], [(short(d), round(res["before"][d] / 100), round(res["now"][d] / 100)) for d in truth])
for v in res: out(f"check-{v}.csv", ["day", "tills", "pipeline", "difference"], [(short(d), f"{truth[d]/100:.2f}", f"{res[v][d]/100:.2f}", f"{(res[v][d]-truth[d])/100:.2f}") for d in list(truth)[4:11]])
for v in res: out(f"steps-{v}.csv", ["step", "events"], [s for s in steps[v] if not (v == "before" and "repeats" in s[0])])
print(took, steps, {d: res["now"][d] - truth[d] for d in truth if res["now"][d] != truth[d]})
