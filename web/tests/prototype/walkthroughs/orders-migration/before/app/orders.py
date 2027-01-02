def orders_of(db, email):
    return db.execute(
        "select id, placed_at, cents from orders where email = ? order by placed_at desc",
        (email,),
    ).fetchall()


def place(db, email, name, cents, now):
    db.execute(
        "insert into orders (email, name, cents, placed_at) values (?, ?, ?, ?)",
        (email, name, cents, now),
    )
