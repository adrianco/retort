#!/usr/bin/env python3
"""Integration tests for the C Book API. Starts the server on an ephemeral
port with a temporary SQLite DB and exercises every endpoint over HTTP."""
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

BASE = None
failures = []


def req(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    r = urllib.request.Request(BASE + path, data=data, method=method,
                               headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=5) as resp:
            raw = resp.read()
            return resp.status, (json.loads(raw) if raw else None)
    except urllib.error.HTTPError as e:
        raw = e.read()
        try:
            return e.code, json.loads(raw) if raw else None
        except json.JSONDecodeError:
            return e.code, None


def check(name, cond, detail=""):
    print(("PASS" if cond else "FAIL"), name, detail if not cond else "")
    if not cond:
        failures.append(name)


def main():
    global BASE
    with tempfile.TemporaryDirectory() as td:
        db = os.path.join(td, "test.db")
        port = 18081
        env = {**os.environ, "PORT": str(port), "BOOKS_DB": db}
        proc = subprocess.Popen(["./book_api"], env=env,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        BASE = f"http://127.0.0.1:{port}"
        try:
            for _ in range(50):  # wait for server
                try:
                    s, _ = req("GET", "/health")
                    if s == 200:
                        break
                except Exception:
                    time.sleep(0.1)
            else:
                raise RuntimeError("server did not start")

            # health
            s, b = req("GET", "/health")
            check("GET /health 200 ok", s == 200 and b == {"status": "ok"}, f"{s} {b}")

            # empty list
            s, b = req("GET", "/books")
            check("GET /books empty", s == 200 and b == [], f"{s} {b}")

            # create
            s, b = req("POST", "/books", {"title": "Dune", "author": "Frank Herbert",
                                          "year": 1965, "isbn": "9780441172719"})
            check("POST /books 201", s == 201 and b and b["id"] == 1 and b["title"] == "Dune"
                  and b["year"] == 1965 and b["isbn"] == "9780441172719", f"{s} {b}")
            book1 = b

            s, b = req("POST", "/books", {"title": "Dune Messiah", "author": "Frank Herbert", "year": 1969})
            check("POST without isbn 201", s == 201 and b and b["isbn"] is None, f"{s} {b}")

            # validation
            s, _ = req("POST", "/books", {"author": "No Title"})
            check("POST missing title 400", s == 400, f"{s}")
            s, _ = req("POST", "/books", {"title": "No Author"})
            check("POST missing author 400", s == 400, f"{s}")
            s, _ = req("POST", "/books", {"title": "", "author": "X"})
            check("POST empty title 400", s == 400, f"{s}")
            s, _ = req("POST", "/books", {"title": "T", "author": "A", "year": "nineteen"})
            check("POST bad year type 400", s == 400, f"{s}")

            # list + author filter
            s, b = req("GET", "/books")
            check("GET /books lists 2", s == 200 and len(b) == 2, f"{s} {b}")
            s, b = req("GET", "/books?author=Frank%20Herbert")
            check("GET /books?author filter", s == 200 and len(b) == 2, f"{s} {b}")
            s, b = req("GET", "/books?author=Nobody")
            check("GET /books?author no match", s == 200 and b == [], f"{s} {b}")

            # get one
            s, b = req("GET", f"/books/{book1['id']}")
            check("GET /books/{id}", s == 200 and b["title"] == "Dune", f"{s} {b}")
            s, _ = req("GET", "/books/9999")
            check("GET missing book 404", s == 404, f"{s}")

            # update
            s, b = req("PUT", f"/books/{book1['id']}",
                       {"title": "Dune (Revised)", "author": "Frank Herbert", "year": 1965})
            check("PUT /books/{id} 200", s == 200 and b["title"] == "Dune (Revised)"
                  and b["isbn"] is None, f"{s} {b}")
            s, _ = req("PUT", "/books/9999", {"title": "T", "author": "A"})
            check("PUT missing book 404", s == 404, f"{s}")
            s, _ = req("PUT", f"/books/{book1['id']}", {"title": "Only Title"})
            check("PUT missing author 400", s == 400, f"{s}")

            # persistence: value survived update
            s, b = req("GET", f"/books/{book1['id']}")
            check("GET after PUT", s == 200 and b["title"] == "Dune (Revised)", f"{s} {b}")

            # delete
            s, _ = req("DELETE", f"/books/{book1['id']}")
            check("DELETE /books/{id} 204", s == 204, f"{s}")
            s, _ = req("GET", f"/books/{book1['id']}")
            check("GET deleted 404", s == 404, f"{s}")
            s, _ = req("DELETE", f"/books/{book1['id']}")
            check("DELETE again 404", s == 404, f"{s}")

            # unknown route
            s, _ = req("GET", "/nope")
            check("unknown route 404", s == 404, f"{s}")
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()

    if failures:
        print(f"\n{len(failures)} failure(s): {failures}")
        sys.exit(1)
    print("\nAll tests passed")


if __name__ == "__main__":
    main()
