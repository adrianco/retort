# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Command entry point: flag parsing, server lifecycle, graceful shutdown | `main`, `run` |
| api.go | HTTP handler, routing, request decoding/validation, JSON responses | `NewHandler`, `api`, `readBook`, `readID`, `writeJSON` |
| store.go | SQLite persistence layer and the `Book` model | `Store`, `Book`, `OpenStore`, `Create`, `List`, `Get`, `Update`, `Delete`, `Ping`, `ErrNotFound` |
| api_test.go | Integration tests exercising the handler against a real temp SQLite DB | 11 test functions |
