"""Sends one message to the receiver."""
from .retry import next_try


def send(post, store, message, now):
    # The same for each try, so that a receiver can tell a repeat from a new message.
    answer = post(message.url, message.body, headers={"Message-Id": message.id})
    if answer.status < 300:
        store.done(message)
        return
    wait = next_try(message.tries + 1)
    if wait is None:
        store.park(message, answer.status)
    else:
        store.again(message, now + wait)
