#!/usr/bin/env python3
"""Integration tests: start the real server on a free port with a temp
SQLite DB and exercise every endpoint over HTTP. Run: python3 tests/test_api.py
"""
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BINARY = os.path.join(ROOT, "book-api")


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


class ApiTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.port = free_port()
        cls.tmp = tempfile.TemporaryDirectory()
        cls.db = os.path.join(cls.tmp.name, "test.db")
        env = dict(os.environ, PORT=str(cls.port), DB_PATH=cls.db)
        cls.proc = subprocess.Popen([BINARY], env=env,
                                    stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        cls.base = f"http://127.0.0.1:{cls.port}"
        deadline = time.time() + 10
        while time.time() < deadline:
            try:
                if cls.request("GET", "/health")[0] == 200:
                    return
            except Exception:
                pass
            time.sleep(0.1)
        raise RuntimeError("server did not start")

    @classmethod
    def tearDownClass(cls):
        cls.proc.terminate()
        cls.proc.wait(timeout=5)
        cls.tmp.cleanup()

    @staticmethod
    def request(method, path, body=None, raw_body=None):
        data = raw_body.encode() if raw_body is not None else (
            json.dumps(body).encode() if body is not None else None)
        req = urllib.request.Request(ApiTest.base + path, data=data, method=method,
                                     headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=5) as resp:
                text = resp.read().decode()
                return resp.status, json.loads(text) if text else None
        except urllib.error.HTTPError as e:
            text = e.read().decode()
            return e.code, json.loads(text) if text else None

    def test_health(self):
        status, body = self.request("GET", "/health")
        self.assertEqual(status, 200)
        self.assertEqual(body, {"status": "ok"})

    def test_create_and_get(self):
        status, body = self.request("POST", "/books", {
            "title": "Dune", "author": "Frank Herbert",
            "year": 1965, "isbn": "9780441172719"})
        self.assertEqual(status, 201, body)
        self.assertEqual(body["title"], "Dune")
        self.assertEqual(body["author"], "Frank Herbert")
        self.assertEqual(body["year"], 1965)
        self.assertEqual(body["isbn"], "9780441172719")
        self.assertIn("id", body)
        status, got = self.request("GET", f"/books/{body['id']}")
        self.assertEqual(status, 200)
        self.assertEqual(got, body)

    def test_create_defaults_year_isbn_null(self):
        status, body = self.request("POST", "/books", {"title": "T", "author": "A"})
        self.assertEqual(status, 201, body)
        self.assertIsNone(body["year"])
        self.assertIsNone(body["isbn"])

    def test_create_validation(self):
        for payload in ({"author": "A"}, {"title": "T"}, {}, {"title": "", "author": "A"},
                        {"title": "T", "author": "  "}, {"title": "T", "author": "A", "year": "1965"}):
            status, body = self.request("POST", "/books", payload)
            self.assertEqual(status, 400, payload)
            self.assertIn("error", body)
        status, _ = self.request("POST", "/books", raw_body="{not json")
        self.assertEqual(status, 400)

    def test_list_and_author_filter(self):
        self.request("POST", "/books", {"title": "Dune Messiah", "author": "Frank Herbert"})
        self.request("POST", "/books", {"title": "The Hobbit", "author": "J.R.R. Tolkien"})
        status, all_books = self.request("GET", "/books")
        self.assertEqual(status, 200)
        self.assertIsInstance(all_books, list)
        self.assertGreaterEqual(len(all_books), 2)
        status, filtered = self.request("GET", "/books?author=Frank%20Herbert")
        self.assertEqual(status, 200)
        self.assertTrue(filtered)
        self.assertTrue(all("Frank Herbert" in b["author"] for b in filtered))
        status, partial = self.request("GET", "/books?author=tolkien")
        self.assertTrue(all("tolkien" in b["author"].lower() for b in partial))
        status, none = self.request("GET", "/books?author=Nobody")
        self.assertEqual(none, [])

    def test_get_missing_404(self):
        status, _ = self.request("GET", "/books/999999")
        self.assertEqual(status, 404)
        status, _ = self.request("GET", "/books/not-a-number")
        self.assertEqual(status, 404)

    def test_update(self):
        _, created = self.request("POST", "/books", {
            "title": "Old", "author": "Old Author", "year": 1990, "isbn": "1"})
        status, updated = self.request("PUT", f"/books/{created['id']}", {
            "title": "New", "author": "New Author", "year": 2001, "isbn": "2"})
        self.assertEqual(status, 200, updated)
        self.assertEqual((updated["title"], updated["author"], updated["year"], updated["isbn"]),
                         ("New", "New Author", 2001, "2"))
        # Partial update preserves omitted fields
        status, partial = self.request("PUT", f"/books/{created['id']}", {"title": "Renamed"})
        self.assertEqual(status, 200)
        self.assertEqual(partial["author"], "New Author")
        self.assertEqual(partial["year"], 2001)
        status, _ = self.request("PUT", "/books/999999", {"title": "X", "author": "Y"})
        self.assertEqual(status, 404)
        status, _ = self.request("PUT", f"/books/{created['id']}", {"title": ""})
        self.assertEqual(status, 400)

    def test_delete(self):
        _, created = self.request("POST", "/books", {"title": "Gone", "author": "A"})
        status, _ = self.request("DELETE", f"/books/{created['id']}")
        self.assertEqual(status, 204)
        status, _ = self.request("GET", f"/books/{created['id']}")
        self.assertEqual(status, 404)
        status, _ = self.request("DELETE", f"/books/{created['id']}")
        self.assertEqual(status, 404)

    def test_persistence(self):
        """Data survives a restart against the same DB file."""
        _, created = self.request("POST", "/books", {"title": "Persist", "author": "Me"})
        self.proc.terminate()
        self.proc.wait(timeout=5)
        env = dict(os.environ, PORT=str(self.port), DB_PATH=self.db)
        self.proc = subprocess.Popen([BINARY], env=env,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            deadline = time.time() + 10
            while time.time() < deadline:
                try:
                    if self.request("GET", "/health")[0] == 200:
                        break
                except Exception:
                    time.sleep(0.1)
            status, got = self.request("GET", f"/books/{created['id']}")
            self.assertEqual(status, 200)
            self.assertEqual(got["title"], "Persist")
        finally:
            pass  # tearDownClass terminates the restarted process

    def test_unknown_route(self):
        status, _ = self.request("GET", "/nope")
        self.assertEqual(status, 404)


if __name__ == "__main__":
    if not os.path.exists(BINARY):
        print(f"binary not found: {BINARY} (run 'make' first)", file=sys.stderr)
        sys.exit(1)
    unittest.main(verbosity=2)
