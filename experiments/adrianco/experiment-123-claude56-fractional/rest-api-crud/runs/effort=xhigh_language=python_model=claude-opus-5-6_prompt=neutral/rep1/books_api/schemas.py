"""Request and response models."""

from typing import Annotated

from pydantic import BaseModel, Field, StringConstraints

RequiredText = Annotated[
    str, StringConstraints(strip_whitespace=True, min_length=1, max_length=500)
]
Year = Annotated[int, Field(strict=True, ge=1, le=9999)]
Isbn = Annotated[
    str, StringConstraints(strip_whitespace=True, min_length=1, max_length=32)
]


class BookIn(BaseModel):
    """The client-supplied fields of a book, for both create and update."""

    title: RequiredText
    author: RequiredText
    year: Year | None = None
    isbn: Isbn | None = None


class Book(BaseModel):
    id: int
    title: str
    author: str
    year: int | None
    isbn: str | None
