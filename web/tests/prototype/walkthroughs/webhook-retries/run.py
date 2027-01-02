"""300 messages, and a receiver that is away for 60 seconds and then takes 25 a second. Time is played, not waited for."""
import csv, heapq, importlib, random, sqlite3, sys
from collections import Counter
from pathlib import Path
from types import SimpleNamespace as NS
here = Path(__file__).parent; sys.dont_write_bytecode = True
res = {}; log = {}; end = {}
for v in ("before", "now"):
    for m in [m for m in sys.modules if m.startswith("webhooks")]: del sys.modules[m]
    sys.path.insert(0, str(here / v)); random.seed(4)
    send = importlib.import_module("webhooks.send").send; Store = importlib.import_module("webhooks.store").Store
    db = sqlite3.connect(":memory:"); db.executescript((here / v / "schema.sql").read_text())
    r = random.Random(1)
    db.executemany("insert into outbox (id, url, body, due_at) values (?, 'https://hooks.example/in', '{}', ?)", [(f"m{i}", r.random() * 10) for i in range(300)])
    store = Store(db); calls = Counter(); taken = Counter(); got = 0; lines = []; last = 0
    def post(url, body, headers):
        global got
        s = int(t); calls[s] += 1
        ok = t >= 60 and taken[s] < 25
        if ok: taken[s] += 1; got += 1
        status = 200 if ok else 503 if t < 60 else 429
        if cur == "m7": lines.append(f"{int(t)//60:02}:{int(t)%60:02}  POST /in  m7  try {tries + 1}  {status}")
        return NS(status=status)
    while True:
        row = db.execute("select id, url, body, tries, due_at from outbox where due_at is not null order by due_at limit 1").fetchone()
        if not row: break
        cur, url, body, tries, t = row
        send(post, store, NS(id=cur, url=url, body=body, tries=tries), t); last = t
    parked = db.execute("select count(*) from outbox").fetchone()[0]
    res[v] = calls; end[v] = (got, 300 - got - parked, parked, max(calls.values()), sum(calls.values()), round(last)); log[v] = lines
    sys.path.pop(0)
def out(name, head, rows):
    with open(here / name, "w", newline="") as f: w = csv.writer(f, lineterminator="\n"); w.writerow(head); w.writerows(rows)
out("requests.csv", ["second", "before", "now"], [(f"{s}–{s+4}", sum(res["before"][k] for k in range(s, s + 5)), sum(res["now"][k] for k in range(s, s + 5))) for s in range(0, 150, 5)])
names = ["Taken by the receiver", "Thrown away", "Kept to look at", "Most requests in one second", "Requests in all", "Seconds until the last one"]
out("end.csv", ["what", "before", "now"], list(zip(names, end["before"], end["now"])))
for v in log: (here / f"log-{v}.txt").write_text("\n".join(log[v]) + ("\n                            thrown away\n" if v == "before" else "\n"))
print(end); print(log)
