import http.client
import json
import os
import socket
import subprocess
import tempfile
import unittest

BOOK = dict(title="Kindred", author="Octavia Butler", year=1979, isbn="0123456789")


class Books(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.db = os.path.join(directory.name, "test.db")
        self.start()

    def start(self):
        client, peer = socket.socketpair()
        client.settimeout(3)
        self.conn = http.client.HTTPConnection("localhost")
        self.conn.sock = client
        with peer:
            fd = peer.fileno()
            server = subprocess.Popen(["./books_test"], pass_fds=(fd,),
                                      env=dict(os.environ, TEST_FD=str(fd), DB_PATH=self.db))
        self.server = server
        self.addCleanup(server.wait, 5)
        self.addCleanup(server.terminate)
        self.addCleanup(self.conn.close)
        self.assertEqual(self.call("GET", "/health"), {"status": "ok"})

    def call(self, method, path, data=None, status=200):
        conn = self.conn
        body = json.dumps(data) if isinstance(data, dict) else data
        conn.request(method, path, body, {"Content-Type": "application/json"})
        response = conn.getresponse()
        raw = response.read()
        self.assertEqual(response.status, status, raw)
        self.assertEqual(response.getheader("Content-Type"), "application/json")
        return json.loads(raw)

    def test_lifecycle(self):
        book = self.call("POST", "/books", BOOK, 201)
        path = f"/books/{book['id']}"
        self.assertEqual(book, dict(BOOK, id=book["id"]))
        self.assertEqual(self.call("GET", path), book)
        book["title"] = "Revised"
        self.assertEqual(self.call("PUT", path, book), book)
        self.assertEqual(self.call("GET", path), book)
        self.assertEqual(self.call("DELETE", path), book)
        for method in ("GET", "PUT", "DELETE"):
            self.call(method, path, BOOK if method == "PUT" else None, 404)

    def test_filter(self):
        first = self.call("POST", "/books", BOOK, 201)
        second = self.call("POST", "/books", dict(title="Other", author="A"), 201)
        self.assertIsNone(second["year"])
        self.assertEqual(self.call("GET", "/books"), [first, second])
        self.assertEqual(self.call("GET", "/books?author=Octavia%20Butler"), [first])
        self.assertEqual(self.call("GET", "/books?author=Missing"), [])

    def test_validation(self):
        for bad in ("{", "[]", {}, dict(title="A"), dict(author="B"),
                    dict(BOOK, title=" "), dict(BOOK, author=2), dict(BOOK, year="abc")):
            self.call("POST", "/books", bad, 400)
        self.call("POST", "/books", "x" * 65537, 413)
        self.assertEqual(self.call("GET", "/books"), [])

    def test_restart(self):
        book = self.call("POST", "/books", BOOK, 201)
        self.server.terminate()
        self.server.wait(5)
        self.start()
        self.assertEqual(self.call("GET", "/books"), [book])
