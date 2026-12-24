import { createApp } from './app.ts';
import { BookRepository } from './repository.ts';

const port = Number(process.env.PORT || 3000);
if (!Number.isInteger(port) || port < 0 || port > 65535) {
  console.error(`Invalid PORT: ${process.env.PORT}`);
  process.exit(1);
}

const books = new BookRepository(process.env.DATABASE_PATH || 'books.db');

const server = createApp(books).listen(port, (err) => {
  if (err) {
    console.error('Could not start server:', err.message);
    process.exit(1);
  }
  const address = server.address();
  const actualPort = typeof address === 'object' && address ? address.port : port;
  console.log(`Listening on http://localhost:${actualPort}`);
});

// Finish in-flight requests, then close the database.
for (const signal of ['SIGINT', 'SIGTERM'] as const) {
  process.once(signal, () => server.close(() => books.close()));
}
