"""Sends one message to the receiver."""
from .retry import next_try


def send(post, store, message, now):
    answer = post(message.url, message.body, headers={})
    if answer.status < 300:
        store.done(message)
        return
    wait = next_try(message.tries + 1)
    if wait is None:
        store.drop(message)
    else:
        store.again(message, now + wait)
