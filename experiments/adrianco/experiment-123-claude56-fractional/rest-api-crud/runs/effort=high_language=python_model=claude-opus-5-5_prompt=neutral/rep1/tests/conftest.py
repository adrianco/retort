import http.client
import json
import threading

import pytest

from bookstore.server import make_server


class Client:
    """Tiny JSON HTTP client against a running test server."""

    def __init__(self, host: str, port: int) -> None:
        self.host, self.port = host, port

    def request(self, method, path, body=None, raw=None, headers=None):
        conn = http.client.HTTPConnection(self.host, self.port, timeout=5)
        try:
            hdrs = dict(headers or {})
            data = raw
            if body is not None:
                data = json.dumps(body).encode()
                hdrs.setdefault("Content-Type", "application/json")
            conn.request(method, path, body=data, headers=hdrs)
            resp = conn.getresponse()
            text = resp.read()
            payload = json.loads(text) if text else None
            return resp.status, payload, dict(resp.getheaders())
        finally:
            conn.close()

    def get(self, path, **kw):
        return self.request("GET", path, **kw)

    def post(self, path, body=None, **kw):
        return self.request("POST", path, body=body, **kw)

    def put(self, path, body=None, **kw):
        return self.request("PUT", path, body=body, **kw)

    def delete(self, path, **kw):
        return self.request("DELETE", path, **kw)


@pytest.fixture
def server(tmp_path):
    srv = make_server("127.0.0.1", 0, str(tmp_path / "test.db"))
    thread = threading.Thread(target=srv.serve_forever, kwargs={"poll_interval": 0.02}, daemon=True)
    thread.start()
    try:
        yield srv
    finally:
        srv.shutdown()
        srv.server_close()
        srv.repo.close()
        thread.join(timeout=5)


@pytest.fixture
def client(server):
    host, port = server.server_address[:2]
    return Client(host, port)


@pytest.fixture
def make_book(client):
    def _make(**overrides):
        body = {"title": "Dune", "author": "Frank Herbert", "year": 1965,
                "isbn": "978-0441013593", **overrides}
        status, payload, _ = client.post("/books", body)
        assert status == 201, payload
        return payload
    return _make
