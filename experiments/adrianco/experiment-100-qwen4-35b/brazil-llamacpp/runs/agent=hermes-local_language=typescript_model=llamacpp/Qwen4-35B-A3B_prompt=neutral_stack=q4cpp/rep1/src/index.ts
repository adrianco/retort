#!/usr/bin/env node
/**
 * Entry point: starts the Brazilian Soccer MCP server over stdio.
 *
 * The data directory is resolved by loadDataStore():
 *   1. $SOCCER_DATA_DIR if set
 *   2. ./data/kaggle relative to the current working directory
 *   3. the repo's data/kaggle directory (bundled fallback)
 */

import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { createServer } from './server.js';
import { loadDataStore } from './store.js';

const started = Date.now();
const store = loadDataStore(process.env.SOCCER_DATA_DIR);
const server = createServer(store);
const transport = new StdioServerTransport();

await server.connect(transport);

// stderr is the only safe channel for logs in a stdio MCP server (stdout is
// the protocol channel).
console.error(
  `brazilian-soccer MCP server ready: ${store.matches.length} matches, ` +
    `${store.players.length} players loaded in ${Date.now() - started}ms`,
);
