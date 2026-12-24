from bookstore.db import BookRepository


def test_crud_roundtrip():
    repo = BookRepository(":memory:")
    book = repo.create({"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": None})
    assert book["id"] == 1 and book["created_at"] == book["updated_at"]
    assert repo.get(1) == book

    updated = repo.update(1, {"title": "Dune Messiah", "author": "Frank Herbert",
                              "year": 1969, "isbn": None})
    assert updated["title"] == "Dune Messiah" and updated["year"] == 1969

    assert repo.delete(1) is True
    assert repo.get(1) is None
    assert repo.delete(1) is False
    assert repo.update(1, {"title": "x", "author": "y"}) is None


def test_author_filter_is_case_insensitive_exact_match():
    repo = BookRepository(":memory:")
    for title, author in [("A", "Ursula K. Le Guin"), ("B", "ursula k. le guin"),
                          ("C", "Ursula"), ("D", "Émile Zola")]:
        repo.create({"title": title, "author": author})
    assert [b["title"] for b in repo.list(author="URSULA K. LE GUIN")] == ["A", "B"]
    assert [b["title"] for b in repo.list(author="émile zola")] == ["D"]
    assert len(repo.list()) == 4


def test_persists_to_file(tmp_path):
    path = str(tmp_path / "books.db")
    repo = BookRepository(path)
    repo.create({"title": "Kept", "author": "Someone"})
    repo.close()
    assert [b["title"] for b in BookRepository(path).list()] == ["Kept"]


def test_ping():
    repo = BookRepository(":memory:")
    assert repo.ping() is True
    repo.close()
    assert repo.ping() is False
