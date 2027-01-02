from pipeline.clean import clean


def test_a_refund_is_no_sale():
    assert clean([{"id": "a", "cents": -500, "arrived_at": "2027-01-04T10:00"}]) == []
