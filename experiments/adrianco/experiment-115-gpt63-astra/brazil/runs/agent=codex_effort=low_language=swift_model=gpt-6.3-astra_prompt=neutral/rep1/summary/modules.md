# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.swift | MCP server: newline-delimited JSON-RPC over stdio, tool specs, request dispatch | `handle(_:)`, `spec(_:_:_:_:)`, `tools`, read loop |
| Graph.swift | CSV loading, team-name normalization, match/player model, query engine | `Graph`, `Graph.query(_:_:)`, `Match`, `Player`, `Record`, `team(_:)`, `fold(_:)`, `csv(_:consume:)` |
| Tests/Test.swift | XCTest integration suite over the real datasets | 7 test functions (`SoccerTests`) |
| Package.swift | SwiftPM manifest: `Soccer` executable + `SoccerTests` target | `package` |
