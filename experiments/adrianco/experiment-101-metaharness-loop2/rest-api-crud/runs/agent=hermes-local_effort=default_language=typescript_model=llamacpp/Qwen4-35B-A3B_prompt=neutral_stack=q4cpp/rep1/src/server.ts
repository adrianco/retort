import { createApp } from './app.js';
import { SqliteBookStore } from './store.js';

const port = Number(process.env['PORT'] ?? 3000);
const dbPath = process.env['DB_PATH'] ?? 'books.db';

if (!Number.isInteger(port) || port <= 0 || port > 65535) {
  console.error(`Invalid PORT: ${process.env['PORT']}`);
  process.exit(1);
}

const store = new SqliteBookStore(dbPath);
const app = createApp(store);

const server = app.listen(port, () => {
  console.log(`Book API listening on http://localhost:${port}`);
  console.log(`SQLite database: ${dbPath}`);
});

let shuttingDown = false;
function shutdown(signal: string): void {
  if (shuttingDown) return;
  shuttingDown = true;
  console.log(`${signal} received, shutting down...`);
  server.close((err) => {
    store.close();
    if (err) {
      console.error('Error during shutdown:', err);
      process.exit(1);
    }
    process.exit(0);
  });
  // Force-exit if connections refuse to drain.
  setTimeout(() => process.exit(1), 5000).unref();
}

process.on('SIGINT', () => shutdown('SIGINT'));
process.on('SIGTERM', () => shutdown('SIGTERM'));
