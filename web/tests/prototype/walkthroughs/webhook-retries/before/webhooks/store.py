"""What is still to be sent."""


class Store:
    def __init__(self, db):
        self.db = db

    def done(self, message):
        self.db.execute("delete from outbox where id = ?", (message.id,))

    def again(self, message, at):
        self.db.execute("update outbox set tries = tries + 1, due_at = ? where id = ?", (at, message.id))

    def drop(self, message):
        self.db.execute("delete from outbox where id = ?", (message.id,))
