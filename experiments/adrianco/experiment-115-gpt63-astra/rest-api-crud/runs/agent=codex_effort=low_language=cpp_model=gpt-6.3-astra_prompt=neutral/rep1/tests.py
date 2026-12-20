import http.client
import json
import subprocess
import sys
import tempfile
import unittest

binary = sys.argv.pop()
book = dict(title="Home", author="A & B", year=2020, isbn="001")

class API(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.db = directory.name + "/test.db"
        self.start()

    def start(self):
        p = subprocess.Popen([binary, "0", self.db], stdout=subprocess.PIPE)
        self.addCleanup(p.stdout.close)
        self.addCleanup(p.wait)
        self.addCleanup(p.terminate)
        self.process = p
        self.port = int(p.stdout.readline())

    def call(self, method, path, status=200, data=None):
        c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=4)
        c.request(method, path, json.dumps(data) if data is not None else None,
                  {"Content-Type": "application/json"})
        response = c.getresponse()
        payload = json.load(response)
        c.close()
        self.assertEqual(response.status, status, payload)
        return payload

    def test_health(self):
        self.assertEqual(self.call("GET", "/health"), {"status":"ok"})

    def test_collection(self):
        first = self.call("POST", "/books", 201, book)
        self.assertEqual(first, dict(book, id=1))
        second = self.call("POST", "/books", 201, dict(book, author="C"))
        self.assertEqual(self.call("GET", "/books"), [first, second])
        self.assertEqual(self.call("GET", "/books?author=A+%26+B"), [first])

    def test_changes(self):
        self.call("POST", "/books", 201, book)
        changed = dict(book, title="Away")
        self.call("PUT", "/books/1", 200, changed)
        self.process.terminate()
        self.process.wait()
        self.start()
        self.assertEqual(self.call("GET", "/books/1"), dict(changed, id=1))
        self.call("DELETE", "/books/1")
        self.call("GET", "/books/1", 404)
        self.call("PUT", "/books/1", 404, book)
        self.call("DELETE", "/books/1", 404)

    def test_validation(self):
        for bad in [{}, {"title":"X"}, {"author":"Z"}, dict(book,title="  "),
                    dict(book,author=1), dict(book,year="x")]:
            self.call("POST", "/books", 400, bad)
        self.assertEqual(self.call("GET", "/books"), [])
        self.call("GET", "/books/1x", 400)

unittest.main()
