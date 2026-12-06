import Config

# Tests run against an ephemeral in-memory database and do not start
# the HTTP server (the e2e test starts its own server on a free port).
config :book_api,
  db_path: ":memory:",
  start_server: false