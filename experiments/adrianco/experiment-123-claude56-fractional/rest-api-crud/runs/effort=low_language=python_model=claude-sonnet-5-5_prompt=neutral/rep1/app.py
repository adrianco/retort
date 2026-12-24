import os
import sqlite3
from flask import Flask, jsonify, request, g

FIELDS = ("title", "author", "year", "isbn")


def create_app(db_path=None):
    app = Flask(__name__)
    app.config["DB"] = db_path or os.environ.get("BOOKS_DB", "books.db")

    def db():
        if "db" not in g:
            g.db = sqlite3.connect(app.config["DB"])
            g.db.row_factory = sqlite3.Row
        return g.db

    @app.teardown_appcontext
    def close(_):
        d = g.pop("db", None)
        if d:
            d.close()

    with sqlite3.connect(app.config["DB"]) as c:
        c.execute("CREATE TABLE IF NOT EXISTS books (id INTEGER PRIMARY KEY AUTOINCREMENT,"
                  " title TEXT NOT NULL, author TEXT NOT NULL, year INTEGER, isbn TEXT)")

    def validate(data):
        if not isinstance(data, dict):
            return None, "JSON object body required"
        for f in ("title", "author"):
            if not isinstance(data.get(f), str) or not data[f].strip():
                return None, f"{f} is required"
        year = data.get("year")
        if year is not None and (not isinstance(year, int) or isinstance(year, bool)):
            return None, "year must be an integer"
        isbn = data.get("isbn")
        if isbn is not None and not isinstance(isbn, str):
            return None, "isbn must be a string"
        return {"title": data["title"].strip(), "author": data["author"].strip(),
                "year": year, "isbn": isbn}, None

    def err(msg, code):
        return jsonify(error=msg), code

    @app.get("/health")
    def health():
        return jsonify(status="ok")

    @app.post("/books")
    def create():
        b, e = validate(request.get_json(silent=True))
        if e:
            return err(e, 400)
        cur = db().execute("INSERT INTO books (title, author, year, isbn) VALUES (?,?,?,?)",
                           [b[f] for f in FIELDS])
        db().commit()
        return jsonify(id=cur.lastrowid, **b), 201

    @app.get("/books")
    def list_books():
        author = request.args.get("author")
        if author:
            rows = db().execute("SELECT * FROM books WHERE author = ? ORDER BY id", [author])
        else:
            rows = db().execute("SELECT * FROM books ORDER BY id")
        return jsonify([dict(r) for r in rows])

    def fetch(i):
        return db().execute("SELECT * FROM books WHERE id = ?", [i]).fetchone()

    @app.get("/books/<int:i>")
    def get(i):
        r = fetch(i)
        return jsonify(dict(r)) if r else err("not found", 404)

    @app.put("/books/<int:i>")
    def update(i):
        if not fetch(i):
            return err("not found", 404)
        b, e = validate(request.get_json(silent=True))
        if e:
            return err(e, 400)
        db().execute("UPDATE books SET title=?, author=?, year=?, isbn=? WHERE id=?",
                     [b[f] for f in FIELDS] + [i])
        db().commit()
        return jsonify(id=i, **b)

    @app.delete("/books/<int:i>")
    def delete(i):
        if not fetch(i):
            return err("not found", 404)
        db().execute("DELETE FROM books WHERE id = ?", [i])
        db().commit()
        return "", 204

    return app


if __name__ == "__main__":
    create_app().run(port=int(os.environ.get("PORT", 5000)))
