#!/usr/bin/env python3
"""Integration tests for the Book API (C + SQLite).

Starts the compiled server on an ephemeral port with a temporary
database, then exercises every endpoint over real HTTP.
"""
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

BIN = sys.argv[1] if len(sys.argv) > 1 else "./book-api"
BASE = "http://127.0.0.1:18099"


def req(method, path, body=None, raw_body=None):
    data = None
    headers = {}
    if raw_body is not None:
        data = raw_body.encode()
        headers["Content-Type"] = "application/json"
    elif body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    r = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(r, timeout=5) as resp:
            text = resp.read().decode()
            return resp.status, json.loads(text) if text else None
    except urllib.error.HTTPError as e:
        text = e.read().decode()
        return e.code, json.loads(text) if text else None


def wait_healthy(proc):
    for _ in range(50):
        if proc.poll() is not None:
            raise RuntimeError(f"server exited early: {proc.returncode}")
        try:
            status, body = req("GET", "/health")
            if status == 200 and body.get("status") == "ok":
                return
        except Exception:
            pass
        time.sleep(0.1)
    raise RuntimeError("server did not become healthy")


def main():
    tmpdir = tempfile.mkdtemp(prefix="book-api-test-")
    env = dict(os.environ, PORT="18099", DB_PATH=os.path.join(tmpdir, "test.db"))
    proc = subprocess.Popen([BIN], env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    passed = 0
    try:
        wait_healthy(proc)
        # 1. Health
        status, body = req("GET", "/health")
        assert status == 200 and body == {"status": "ok"}, (status, body)
        print("ok - health"); passed += 1

        # 2. Create
        status, dune = req("POST", "/books", {
            "title": "Dune", "author": "Frank Herbert",
            "year": 1965, "isbn": "9780441172719"})
        assert status == 201, (status, dune)
        assert dune["title"] == "Dune" and dune["author"] == "Frank Herbert"
        assert dune["year"] == 1965 and dune["isbn"] == "9780441172719"
        assert isinstance(dune["id"], int)
        print("ok - create"); passed += 1

        # 3. Create minimal (year/isbn optional) + list / filter
        status, hobbit = req("POST", "/books", {"title": "The Hobbit", "author": "J.R.R. Tolkien"})
        assert status == 201 and hobbit["year"] is None, (status, hobbit)
        status, other = req("POST", "/books", {"title": "Dune Messiah", "author": "Frank Herbert", "year": 1969})
        assert status == 201, (status, other)
        status, all_books = req("GET", "/books")
        assert status == 200 and len(all_books) == 3, (status, all_books)
        status, filtered = req("GET", "/books?author=Frank%20Herbert")
        assert status == 200 and len(filtered) == 2, (status, filtered)
        assert all(b["author"] == "Frank Herbert" for b in filtered)
        status, none = req("GET", "/books?author=Nobody")
        assert status == 200 and none == [], (status, none)
        print("ok - list and author filter"); passed += 1

        # 4. Get single / missing
        status, got = req("GET", f"/books/{dune['id']}")
        assert status == 200 and got["title"] == "Dune", (status, got)
        status, _ = req("GET", "/books/999999")
        assert status == 404, status
        print("ok - get by id"); passed += 1

        # 5. Update
        status, updated = req("PUT", f"/books/{dune['id']}", {
            "title": "Dune", "author": "Frank Herbert", "year": 1965,
            "isbn": "978-0-441-17271-9"})
        assert status == 200 and updated["isbn"] == "978-0-441-17271-9", (status, updated)
        status, _ = req("PUT", "/books/999999", {"title": "X", "author": "Y"})
        assert status == 404, status
        print("ok - update"); passed += 1

        # 6. Validation
        for bad in ({}, {"title": "Only Title"}, {"author": "Only Author"},
                    {"title": "", "author": "A"}, {"title": "T", "author": "A", "year": "nineteen"},
                    {"title": "T", "author": "A", "year": 1965.5}):
            status, body = req("POST", "/books", bad)
            assert status == 400, (bad, status, body)
        status, _ = req("POST", "/books", raw_body="{not json")
        assert status == 400, status
        print("ok - validation"); passed += 1

        # 7. Delete
        status, _ = req("DELETE", f"/books/{hobbit['id']}")
        assert status == 204, status
        status, _ = req("GET", f"/books/{hobbit['id']}")
        assert status == 404, status
        status, _ = req("DELETE", f"/books/{hobbit['id']}")
        assert status == 404, status
        print("ok - delete"); passed += 1

        # 8. Unknown route / method
        status, _ = req("GET", "/nope")
        assert status == 404, status
        status, _ = req("PATCH", "/books")
        assert status == 405, status
        print("ok - unknown route/method"); passed += 1
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
    print(f"{passed} tests passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
