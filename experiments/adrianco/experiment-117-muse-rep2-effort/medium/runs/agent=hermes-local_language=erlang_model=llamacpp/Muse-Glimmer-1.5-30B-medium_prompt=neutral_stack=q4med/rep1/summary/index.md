# Summary: erlang · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

- **Shape:** Erlang/OTP REST API on Cowboy with a Mnesia disc-backed store, serialised through a gen_server.
- **Structure:** 5 source modules (app, supervisor, HTTP handler, store, app.src) + 1 test module.
- **Interfaces:** 6 HTTP routes (health + full books CRUD), one Mnesia `book` table.
- **Notable:** Uses a single plain `cowboy_handler` that routes on `{Method, Bindings, Path}` rather than per-resource handlers; auto-increment ids via an ETS counter reconciled against Mnesia on startup; OTP-27+ built-in `json` module (no external JSON dep).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
