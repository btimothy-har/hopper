"""Runs the migration on made-up orders in SQLite, and measures how long the table is locked."""
import csv, importlib, random, sqlite3, sys, tempfile, time
from pathlib import Path
here = Path(__file__).parent; sys.path.insert(0, str(here / "now")); sys.dont_write_bytecode = True
fill = importlib.import_module("migrations.fill_customers").fill
new = importlib.import_module("app.orders")
def make(path, count):
    rnd = random.Random(3); db = sqlite3.connect(path)
    db.executescript((here / "before/migrations/0001_orders.sql").read_text())
    people = [(f"{a}.{b}{i}@mail.example", f"{a.title()} {b.title()}") for i in range(max(1, count // 320)) for a in ("ada", "ben", "cleo", "dan", "eva", "finn") for b in ("moss", "reed", "stone", "vale", "wood")]
    rows = []
    for i in range(count):
        e, n = rnd.choice(people)
        if rnd.random() < .04: e = e.title()
        if rnd.random() < .01: e = e.upper()
        rows.append((e, n, rnd.randint(300, 9000), f"2026-{1 + i * 12 // count:02}-{rnd.randint(1, 28):02} {rnd.randint(8, 20):02}:{rnd.randint(0, 59):02}"))
    db.executemany("insert into orders (email, name, cents, placed_at) values (?, ?, ?, ?)", rows); db.commit(); return db
tmp = Path(tempfile.mkdtemp())
def out(name, head, rows):
    with open(here / name, "w", newline="") as f: w = csv.writer(f, lineterminator="\n"); w.writerow(head); w.writerows(rows)
locks = []
for count in (50_000, 100_000, 200_000, 400_000):
    got = []
    for batch in (count, 2000):
        db = make(tmp / f"{count}-{batch}.db", count); db.executescript((here / "now/migrations/0002_customers.sql").read_text())
        marks = [time.perf_counter()]; fill(db, batch, lambda: marks.append(time.perf_counter()))
        got.append((max(b - a for a, b in zip(marks, marks[1:])), marks[-1] - marks[0]))
    locks.append((f"{count:,}".replace(",", " "), round(got[0][0] * 1000), round(got[1][0] * 1000), round(got[1][1] * 1000)))
    print(locks[-1])
out("locks.csv", ["orders", "in one go", "2000 at a time"], [l[:3] for l in locks])
plans = {}
spelt = "Ada.Moss3@Mail.Example"
old = sqlite3.connect(tmp / "old.db"); old.close(); old = make(tmp / "old2.db", 400_000)
def timed(f):
    best = min(( (lambda t: (f(), time.perf_counter() - t)[1])(time.perf_counter()) for _ in range(5))); return best * 1000
sql_old = "select id, placed_at, cents from orders where email = ? order by placed_at desc"
sql_new = "select o.id, o.placed_at, o.cents from orders o join customers c on c.id = o.customer_id where c.email = ? order by o.placed_at desc"
for v, d, sql, arg in (("before", old, sql_old, spelt), ("now", db, sql_new, spelt.lower())):
    plan = "\n".join(r[3] for r in d.execute("explain query plan " + sql, (arg,)))
    n = len(d.execute(sql, (arg,)).fetchall()); ms = timed(lambda: d.execute(sql, (arg,)).fetchall())
    (here / f"plan-{v}.txt").write_text(f"> orders of {spelt}\n\n{plan}\n\n{n} orders, {f"{ms:.1f}" if ms > 0.1 else "under 0.1"} ms\n"); print(v, n, ms)
all_ = old.execute("select count(distinct email), count(distinct lower(email)) from orders").fetchone()
cust, empty = db.execute("select (select count(*) from customers), (select count(*) from orders where customer_id is null)").fetchone()
s = lambda d: d.execute("select count(*), sum(cents) from orders").fetchone()
a, b = s(old), s(db)
fmt = lambda x: f"{x:,}".replace(",", " ")
out("counts.csv", ["what", "before", "now"], [("Orders", fmt(a[0]), fmt(b[0])), ("Sum of all orders", fmt(a[1] // 100), fmt(b[1] // 100)), ("Addresses", fmt(all_[0]), fmt(cust)), ("Orders without a customer", "", fmt(empty))])
out("spellings.csv", ["orders.email", "orders", "customer"], [(e, n, c) for e, n, c in db.execute("select o.email, count(*), c.email from orders o join customers c on c.id = o.customer_id where c.email in ('ada.moss3@mail.example','ben.reed7@mail.example') group by 1 order by 3, 2 desc")])
