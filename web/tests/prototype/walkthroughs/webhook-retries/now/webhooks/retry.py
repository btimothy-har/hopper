"""When a message that was not taken is sent again."""
import random

TRIES = 9
FIRST = 5
LONGEST = 600


def next_try(tries, chance=random.random):
    """Seconds until the next one, or None when it is given up."""
    if tries >= TRIES:
        return None
    wait = min(FIRST * 2 ** (tries - 1), LONGEST)
    # Between half of it and all of it, so that messages which failed together do not come back together.
    return wait * (0.5 + chance() / 2)
