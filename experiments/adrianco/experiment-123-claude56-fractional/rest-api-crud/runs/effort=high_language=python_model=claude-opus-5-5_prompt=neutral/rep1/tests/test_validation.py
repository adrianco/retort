import pytest

from bookstore.validation import ValidationError, validate_book


def errors_for(payload, existing=None):
    with pytest.raises(ValidationError) as exc:
        validate_book(payload, existing)
    return exc.value.errors


def test_valid_payload_is_cleaned():
    result = validate_book({"title": "  Emma ", "author": "Jane Austen", "year": 1815,
                            "isbn": "0-14-143958-7", "extra": "ignored"})
    assert result == {"title": "Emma", "author": "Jane Austen", "year": 1815,
                      "isbn": "0-14-143958-7"}


def test_year_and_isbn_are_optional():
    assert validate_book({"title": "T", "author": "A"}) == {
        "title": "T", "author": "A", "year": None, "isbn": None}


@pytest.mark.parametrize("payload, field", [
    ({"author": "A"}, "title"),
    ({"title": "T"}, "author"),
    ({"title": "", "author": "A"}, "title"),
    ({"title": "   ", "author": "A"}, "title"),
    ({"title": "T", "author": None}, "author"),
    ({"title": 123, "author": "A"}, "title"),
    ({"title": "T", "author": "x" * 501}, "author"),
])
def test_title_and_author_required(payload, field):
    assert field in errors_for(payload)


def test_missing_both_reports_both():
    assert set(errors_for({})) == {"title", "author"}


@pytest.mark.parametrize("year", ["1999", 19.5, True, 10000, -10000, [1999]])
def test_invalid_year(year):
    assert "year" in errors_for({"title": "T", "author": "A", "year": year})


def test_integral_float_year_accepted():
    assert validate_book({"title": "T", "author": "A", "year": 1999.0})["year"] == 1999


@pytest.mark.parametrize("isbn", ["abc", "12345", 9780441013593, "978-04410135931"])
def test_invalid_isbn(isbn):
    assert "isbn" in errors_for({"title": "T", "author": "A", "isbn": isbn})


@pytest.mark.parametrize("isbn", ["0441013597", "044101359X", "978-0-441-01359-3",
                                  "978 0441013593"])
def test_valid_isbn(isbn):
    assert validate_book({"title": "T", "author": "A", "isbn": isbn})["isbn"] == isbn


@pytest.mark.parametrize("payload", [[], "str", 1, None])
def test_non_object_body(payload):
    assert "body" in errors_for(payload)


def test_update_merges_with_existing():
    existing = {"id": 1, "title": "Old", "author": "A", "year": 2000, "isbn": None}
    assert validate_book({"year": 2001}, existing) == {
        "title": "Old", "author": "A", "year": 2001, "isbn": None}


def test_update_cannot_blank_required_field():
    existing = {"title": "Old", "author": "A", "year": None, "isbn": None}
    assert "title" in errors_for({"title": ""}, existing)


def test_update_can_clear_optional_field():
    existing = {"title": "Old", "author": "A", "year": 2000, "isbn": "0441013597"}
    result = validate_book({"year": None, "isbn": None}, existing)
    assert result["year"] is None and result["isbn"] is None
