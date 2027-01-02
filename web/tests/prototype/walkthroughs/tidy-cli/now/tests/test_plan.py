import os

from tidy.plan import plan


def test_two_pictures_of_one_minute_keep_both(tmp_path):
    for name in ("a.jpg", "b.jpg"):
        (tmp_path / name).write_text(name)
        os.utime(tmp_path / name, (0, 0))
    first, second = [to.name for _, to in plan(tmp_path)]
    assert first != second
