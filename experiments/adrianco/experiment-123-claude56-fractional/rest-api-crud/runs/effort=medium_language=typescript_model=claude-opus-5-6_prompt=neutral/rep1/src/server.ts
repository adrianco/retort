import { createApp } from "./app.js";
import { BookStore } from "./store.js";

const port = Number(process.env.PORT ?? 3000);
const store = new BookStore(process.env.DB_PATH ?? "books.db");

const server = createApp(store).listen(port, (err?: Error) => {
  if (err) {
    console.error(`Failed to start: ${err.message}`);
    process.exit(1);
  }
  console.log(`Book API listening on http://localhost:${port}`);
});

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.once(signal, () => {
    server.close(() => {
      store.close();
      process.exit(0);
    });
  });
}
