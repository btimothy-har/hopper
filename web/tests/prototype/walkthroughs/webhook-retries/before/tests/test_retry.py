from webhooks.retry import next_try


def test_it_is_given_up_after_five_tries():
    assert next_try(4) == 5
    assert next_try(5) is None
