"""Input validation for book payloads."""

from __future__ import annotations

import re
from typing import Any

FIELDS = ("title", "author", "year", "isbn")
MAX_TEXT_LENGTH = 500
MIN_YEAR, MAX_YEAR = -9999, 9999
_ISBN_SEPARATORS = re.compile(r"[\s-]")
_ISBN10 = re.compile(r"^\d{9}[\dXx]$")
_ISBN13 = re.compile(r"^\d{13}$")


class ValidationError(Exception):
    """Raised when a payload is invalid; ``errors`` maps field -> message."""

    def __init__(self, errors: dict[str, str]) -> None:
        super().__init__("Validation failed")
        self.errors = errors


def _validate_required_text(value: Any, field: str, errors: dict[str, str]) -> str | None:
    if value is None:
        errors[field] = f"{field} is required"
        return None
    if not isinstance(value, str):
        errors[field] = f"{field} must be a string"
        return None
    value = value.strip()
    if not value:
        errors[field] = f"{field} must not be empty"
        return None
    if len(value) > MAX_TEXT_LENGTH:
        errors[field] = f"{field} must be at most {MAX_TEXT_LENGTH} characters"
        return None
    return value


def _validate_year(value: Any, errors: dict[str, str]) -> int | None:
    if value is None:
        return None
    # bool is a subclass of int; reject it explicitly. Accept integral floats like 1999.0.
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        errors["year"] = "year must be an integer"
        return None
    if isinstance(value, float):
        if not value.is_integer():
            errors["year"] = "year must be an integer"
            return None
        value = int(value)
    if not MIN_YEAR <= value <= MAX_YEAR:
        errors["year"] = f"year must be between {MIN_YEAR} and {MAX_YEAR}"
        return None
    return value


def _validate_isbn(value: Any, errors: dict[str, str]) -> str | None:
    if value is None:
        return None
    if not isinstance(value, str):
        errors["isbn"] = "isbn must be a string"
        return None
    value = value.strip()
    if not value:
        return None
    digits = _ISBN_SEPARATORS.sub("", value)
    if not (_ISBN10.match(digits) or _ISBN13.match(digits)):
        errors["isbn"] = "isbn must contain 10 or 13 digits (hyphens and spaces allowed)"
        return None
    return value


def validate_book(payload: Any, existing: dict[str, Any] | None = None) -> dict[str, Any]:
    """Validate a book payload and return the cleaned record.

    When ``existing`` is given (updates), fields missing from ``payload`` keep
    their current values; fields present in ``payload`` replace them. The
    merged result must still satisfy every rule (title/author required).
    Unknown fields are ignored.
    """
    if not isinstance(payload, dict):
        raise ValidationError({"body": "request body must be a JSON object"})

    merged = {f: (existing or {}).get(f) for f in FIELDS}
    merged.update({f: payload[f] for f in FIELDS if f in payload})

    errors: dict[str, str] = {}
    cleaned = {
        "title": _validate_required_text(merged["title"], "title", errors),
        "author": _validate_required_text(merged["author"], "author", errors),
        "year": _validate_year(merged["year"], errors),
        "isbn": _validate_isbn(merged["isbn"], errors),
    }
    if errors:
        raise ValidationError(errors)
    return cleaned
