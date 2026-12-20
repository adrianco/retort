import json
import tempfile
from io import BytesIO
import unittest
from urllib.parse import urlsplit
from wsgiref.util import setup_testing_defaults

from app import create_app


class BookTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.app = create_app(folder.name + "/test.db")
        self.book = dict(title="Dune", author="Frank Herbert", year=1965, isbn="0441172717")

    def request(self, method, path, expected, data=None):
        env = {}
        setup_testing_defaults(env)
        url = urlsplit(path)
        body = json.dumps(data).encode() if data is not None else b""
        env.update(REQUEST_METHOD=method, PATH_INFO=url.path, QUERY_STRING=url.query,
                   CONTENT_TYPE="application/json", CONTENT_LENGTH=str(len(body)))
        env["wsgi.input"] = BytesIO(body)

        def start_response(status, headers):
            self.assertEqual(int(status.split()[0]), expected)
            self.assertEqual(dict(headers)["Content-Type"], "application/json")

        return json.loads(b"".join(self.app(env, start_response)))

    def test_health(self):
        self.assertEqual(self.request("GET", "/health", 200), {"status": "ok"})

    def test_lifecycle(self):
        created = self.request("POST", "/books", 201, self.book)
        self.assertEqual(created, dict(self.book, id=1))
        self.assertEqual(self.request("GET", "/books/1", 200), created)
        updated = dict(title="Emma", author="Jane Austen")
        self.request("PUT", "/books/1", 200, updated)
        self.assertEqual(self.request("GET", "/books/1", 200),
                         dict(updated, id=1, year=None, isbn=None))
        self.request("DELETE", "/books/1", 200)
        self.request("GET", "/books/1", 404)
        self.request("PUT", "/books/1", 404, updated)
        self.request("DELETE", "/books/1", 404)

    def test_filter(self):
        first = self.request("POST", "/books", 201, self.book)
        second = self.request("POST", "/books", 201, dict(title="Emma", author="Jane Austen"))
        self.assertEqual(self.request("GET", "/books", 200), [first, second])
        self.assertEqual(self.request("GET", "/books?author=Frank+Herbert", 200), [first])
        self.assertEqual(self.request("GET", "/books?author=Frank", 200), [])

    def test_invalid_input(self):
        for data in ([], {"author": "A"}, {"title": "T"}, dict(self.book, author=" "),
                     dict(self.book, year=True), dict(self.book, isbn=123)):
            self.assertIn("error", self.request("POST", "/books", 400, data))
        self.assertEqual(self.request("GET", "/books", 200), [])
        self.request("PATCH", "/books", 405)
