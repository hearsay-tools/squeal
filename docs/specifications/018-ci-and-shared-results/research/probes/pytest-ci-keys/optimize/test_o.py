def test_bad():
    assert 1 == 2

def test_warn():
    import warnings
    warnings.warn("old", DeprecationWarning)
