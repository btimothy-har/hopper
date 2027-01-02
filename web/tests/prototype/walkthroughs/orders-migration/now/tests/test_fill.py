import sqlite3
from pathlib import Path

from migrations.fill_customers import fill


def test_two_spellings_are_one_customer():
    db = sqlite3.connect(":memory:")
    for file in sorted(Path("migrations").glob("*.sql")):
        db.executescript(file.read_text())
    row = "insert into orders (email, name, cents, placed_at) values (?, ?, 1, '2027-01-01')"
    db.executemany(row, [("Ada@mail.example", "Ada"), ("ada@mail.example", "Ada B.")])
    fill(db, batch=1)
    assert db.execute("select email, name from customers").fetchall() == [("ada@mail.example", "Ada B.")]
