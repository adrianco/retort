/**
 * Server entry point: opens the SQLite database, wires the Express app to an
 * HTTP listener, and starts accepting requests.
 *
 * Configuration (env vars):
 *   PORT    - port to listen on (default 3000)
 *   DB_PATH - path to the SQLite file (default "books.db" in the current
 *             working directory; use ":memory:" for an ephemeral database)
 */
import { BookStore } from './store';
import { createApp } from './app';

function resolvePort(): number {
  const raw = process.env.PORT;
  if (raw === undefined || raw.trim() === '') {
    return 3000;
  }
  const parsed = Number(raw);
  if (!Number.isInteger(parsed) || parsed < 0 || parsed > 65535) {
    // Fall back to the default rather than crashing on a bad value.
    return 3000;
  }
  return parsed;
}

function resolveDbPath(): string {
  const raw = process.env.DB_PATH;
  if (raw === undefined || raw.trim() === '') {
    return 'books.db';
  }
  return raw;
}

function main(): void {
  const port = resolvePort();
  const dbPath = resolveDbPath();

  let store: BookStore;
  try {
    store = new BookStore(dbPath);
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    console.error(`Failed to initialize database at "${dbPath}": ${message}`);
    process.exit(1);
  }

  const app = createApp(store);
  const server = app.listen(port, () => {
    // Listen on all interfaces by default; Node reports the actual bound port.
    const address = server.address();
    const actualPort = typeof address === 'object' && address !== null ? address.port : port;
    console.log(`Book API listening on port ${actualPort} (db: ${dbPath})`);
  });

  server.on('error', (err) => {
    const message = err instanceof Error ? err.message : String(err);
    console.error(`Server error: ${message}`);
    process.exit(1);
  });

  const shutdown = (signal: string): void => {
    console.log(`Received ${signal}, shutting down...`);
    server.close((err) => {
      if (err) {
        console.error(`Error while closing server: ${err.message}`);
      }
      store.close();
      process.exit(err ? 1 : 0);
    });
    // If connections refuse to drain in time, force-exit so we don't hang.
    setTimeout(() => {
      console.error('Forced exit after shutdown timeout');
      process.exit(1);
    }, 10_000).unref();
  };

  process.on('SIGINT', () => shutdown('SIGINT'));
  process.on('SIGTERM', () => shutdown('SIGTERM'));
}

main();