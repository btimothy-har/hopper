def customer_of(db, email, name):
    """The customer with this address, who is made when there is none."""
    db.execute("insert or ignore into customers (email, name) values (?, ?)", (email.lower(), name))
    return db.execute("select id from customers where email = ?", (email.lower(),)).fetchone()[0]


def orders_of(db, email):
    return db.execute(
        "select o.id, o.placed_at, o.cents from orders o join customers c on c.id = o.customer_id"
        " where c.email = ? order by o.placed_at desc",
        (email.lower(),),
    ).fetchall()


def place(db, email, name, cents, now):
    # Until the old columns go, both are written. The version before this one can still read every order.
    db.execute(
        "insert into orders (email, name, customer_id, cents, placed_at) values (?, ?, ?, ?, ?)",
        (email, name, customer_of(db, email, name), cents, now),
    )
