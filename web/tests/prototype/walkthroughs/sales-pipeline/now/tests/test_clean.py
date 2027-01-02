from pipeline.clean import clean


def sale(id, arrived_at="2027-01-04T10:00", cents=500):
    return {"id": id, "cents": cents, "arrived_at": arrived_at}


def test_a_refund_is_no_sale():
    assert clean([sale("a", cents=-500)]) == []


def test_a_sale_that_was_sent_twice_counts_once():
    assert len(clean([sale("a"), sale("a", "2027-01-04T10:01"), sale("b")])) == 2
