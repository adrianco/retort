import { createApp } from './app';
import { BookStore } from './store';

const port = Number.parseInt(process.env.PORT ?? '3000', 10);
const dbPath = process.env.DB_PATH ?? 'books.db';

if (!Number.isInteger(port) || port <= 0) {
  console.error(`invalid PORT: ${process.env.PORT}`);
  process.exit(1);
}

const store = new BookStore(dbPath);
const app = createApp(store);

const server = app.listen(port, () => {
  console.log(
    `Book collection API listening on http://localhost:${port} (sqlite: ${dbPath})`,
  );
});

function shutdown(signal: string): void {
  console.log(`\n${signal} received, shutting down...`);
  server.close(() => {
    store.close();
    process.exit(0);
  });
  // Force exit if open connections refuse to drain.
  setTimeout(() => process.exit(1), 5000).unref();
}

process.on('SIGINT', () => shutdown('SIGINT'));
process.on('SIGTERM', () => shutdown('SIGTERM'));
