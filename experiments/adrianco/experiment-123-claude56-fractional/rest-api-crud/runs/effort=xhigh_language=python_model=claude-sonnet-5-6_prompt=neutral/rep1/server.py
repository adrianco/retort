"""Run the book API: ``python server.py [--host H] [--port P] [--db FILE]``."""

import argparse
import logging
import os
from socketserver import ThreadingMixIn
from wsgiref.simple_server import WSGIRequestHandler, WSGIServer, make_server

from app import create_app


class ThreadingWSGIServer(ThreadingMixIn, WSGIServer):
    daemon_threads = True


class RequestHandler(WSGIRequestHandler):
    timeout = 30  # seconds; stops idle or stalled clients holding a thread


def build_server(host, port, db_path=None):
    """Return a bound, not yet serving, HTTP server. Port 0 picks a free one."""
    return make_server(
        host,
        port,
        create_app(db_path),
        server_class=ThreadingWSGIServer,
        handler_class=RequestHandler,
    )


def main():
    parser = argparse.ArgumentParser(description="Book collection REST API")
    parser.add_argument("--host", default=os.environ.get("HOST", "127.0.0.1"))
    parser.add_argument("--port", type=int, default=os.environ.get("PORT", "8000"))
    parser.add_argument("--db", help="SQLite file (default: $BOOKS_DB or books.db)")
    args = parser.parse_args()

    logging.basicConfig(level=logging.INFO)
    with build_server(args.host, args.port, args.db) as server:
        print(f"Serving on http://{args.host}:{server.server_port}", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            print("Shutting down")


if __name__ == "__main__":
    main()
