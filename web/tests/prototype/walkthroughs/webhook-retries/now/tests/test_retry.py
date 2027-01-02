from webhooks.retry import next_try


def test_each_wait_is_twice_the_last():
    assert [next_try(n, lambda: 1.0) for n in range(1, 5)] == [5, 10, 20, 40]


def test_it_is_given_up_after_nine_tries():
    assert next_try(8) is not None
    assert next_try(9) is None
