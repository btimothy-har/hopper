"""When a message that was not taken is sent again."""
TRIES = 5
WAIT = 5


def next_try(tries):
    """Seconds until the next one, or None when it is given up."""
    return WAIT if tries < TRIES else None
