# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.m | Entry point: load datasets (argv/env/default), serve MCP over stdio | `main()` |
| src/BSMCPServer.m | MCP JSON-RPC transport; dispatch by method | `responseForLine:`, `replyForMessage:` |
| src/BSToolRegistry.m | Tool definitions, argument validation, answer formatting | `toolDefinitions`, `callToolNamed:arguments:` |
| src/BSDataStore.m | Load/normalize 6 CSVs into BSMatch/BSPlayer; query + aggregate | `storeWithDataDirectory:error:`, `matchesMatchingFilter:`, `recordForTeam:`, `standingsForCompetition:season:`, `statisticsForFilter:`, `playersMatchingFilter:` |
| src/BSCSVParser.m | Single-pass UTF-16 CSV state machine | `parseString:`, `recordsFromFileAtPath:error:` |
| src/BSTeamNames.m | Team-name normalization / canonical keys | `keyForName:`, `displayNameForRaw:`, `normalizedText:` |
| src/BSModels.m | BSMatch / BSPlayer value objects | `BSMatch`, `BSPlayer` |
| tests/TestHarness.m | Minimal no-XCTest harness (register, assert, report) | `BSRegisterTest`, `BSRunRegisteredTests`, `BSCheck`/`BSCheckEqual` |
| tests/TestMain.m | Test entry point; registers all suites | `main()` |
| tests/CSVParserTests.m | CSV parser scenarios | 6 tests |
| tests/TeamNameTests.m | Team-name normalization scenarios | 9 tests |
| tests/DataStoreTests.m | Data-store query/aggregate scenarios + full-Kaggle smoke | 16 tests |
| tests/ServerTests.m | MCP JSON-RPC + tool-call scenarios | 18 tests |
