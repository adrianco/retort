"""Validation of book payloads sent by clients."""

MIN_YEAR = 0
MAX_YEAR = 9999


class ValidationError(ValueError):
    """The payload is not a valid book. ``details`` maps field to problem."""

    def __init__(self, details):
        super().__init__("Validation failed")
        self.details = details


def _is_encodable(text):
    # JSON allows lone surrogates such as "\ud800", which SQLite cannot store.
    try:
        text.encode("utf-8")
    except UnicodeEncodeError:
        return False
    return True


def validate_book(payload):
    """Return a clean ``{title, author, year, isbn}`` dict.

    ``title`` and ``author`` are required non-blank strings. ``year`` and
    ``isbn`` are optional and default to ``None``. Unknown keys (including
    ``id``) are ignored. All field errors are reported together.
    """
    if not isinstance(payload, dict):
        raise ValidationError({"body": "must be a JSON object"})

    book = {}
    errors = {}

    for field in ("title", "author"):
        value = payload.get(field)
        if value is None:
            errors[field] = "is required"
        elif not isinstance(value, str):
            errors[field] = "must be a string"
        elif not value.strip():
            errors[field] = "must not be blank"
        elif not _is_encodable(value):
            errors[field] = "must be valid Unicode text"
        else:
            book[field] = value.strip()

    year = payload.get("year")
    # bool is a subclass of int, so it has to be excluded explicitly.
    if year is not None and (
        isinstance(year, bool)
        or not isinstance(year, int)
        or not MIN_YEAR <= year <= MAX_YEAR
    ):
        errors["year"] = f"must be an integer from {MIN_YEAR} to {MAX_YEAR}"
    book["year"] = year

    isbn = payload.get("isbn")
    if isbn is not None:
        if not isinstance(isbn, str):
            errors["isbn"] = "must be a string"
        elif not _is_encodable(isbn):
            errors["isbn"] = "must be valid Unicode text"
        else:
            isbn = isbn.strip() or None
    book["isbn"] = isbn

    if errors:
        raise ValidationError(errors)
    return book
