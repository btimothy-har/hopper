"""Gives every old order its customer, in small steps, while the shop stays open."""
BATCH = 2000


def fill(db, batch=BATCH, each=lambda: None):
    last = db.execute("select coalesce(max(id), 0) from orders").fetchone()[0]
    for start in range(0, last, batch):
        part = (start, start + batch)
        with db:
            # The newest order decides how the name is written.
            db.execute(
                "insert into customers (email, name)"
                " select lower(email), name from orders where id > ? and id <= ? order by id"
                " on conflict (email) do update set name = excluded.name",
                part,
            )
            db.execute(
                "update orders set customer_id = (select id from customers where email = lower(orders.email))"
                " where id > ? and id <= ? and customer_id is null",
                part,
            )
        each()
