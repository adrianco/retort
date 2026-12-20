import http.client
import json
import socket
import subprocess
import tempfile
import unittest


class Books(unittest.TestCase):
    book = dict(title="Dune", author="Frank Herbert", year=1965, isbn="001")

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = folder.name + "/books.db"
        self.assertEqual(self.request("GET", "/health"), {"status": "ok"})

    def request(self, method, path, data=None, status=200):
        client, server = socket.socketpair()
        with client, server, subprocess.Popen(
            ["./books", "--socket-stdin", self.path], stdin=server
        ) as process:
            server.close()
            client.settimeout(3)
            conn = http.client.HTTPConnection("localhost")
            conn.sock = client
            body = json.dumps(data) if isinstance(data, dict) else data
            conn.request(method, path, body, {"Content-Type": "application/json"})
            response = conn.getresponse()
            self.assertEqual(response.getheader("Content-Type"), "application/json")
            result = json.loads(response.read())
            self.assertEqual(response.status, status, result)
            conn.close()
            self.assertEqual(process.wait(timeout=3), 0)
            return result

    def test_lifecycle(self):
        created = self.request("POST", "/books", self.book, 201)
        self.assertEqual(created, dict(self.book, id=1))
        self.assertEqual(self.request("GET", "/books/1"), created)
        changed = dict(created, title="Dune Messiah", year=1969)
        self.assertEqual(self.request("PUT", "/books/1", changed), changed)
        self.assertEqual(self.request("DELETE", "/books/1"), changed)
        self.request("GET", "/books/1", status=404)
        self.assertEqual(self.request("GET", "/books"), [])

    def test_filter_and_restart(self):
        first = self.request("POST", "/books", self.book, 201)
        second = self.request("POST", "/books", dict(title="A", author="B"), 201)
        self.assertEqual(self.request("GET", "/books"), [first, second])
        self.assertEqual(self.request("GET", "/books?author=Frank%20Herbert"), [first])
        self.assertEqual(self.request("GET", "/books?author=unknown"), [])

    def test_invalid(self):
        for data in ("{", {}, {"title": "X"}, {"author": "Y"},
                     dict(self.book, title=" "), dict(self.book, year=True)):
            self.request("POST", "/books", data, 400)
        self.assertEqual(self.request("GET", "/books"), [])

    def test_missing(self):
        self.request("PUT", "/books/9", self.book, 404)
        self.request("DELETE", "/books/9", status=404)
        self.request("POST", "/books/9", self.book, 405)
