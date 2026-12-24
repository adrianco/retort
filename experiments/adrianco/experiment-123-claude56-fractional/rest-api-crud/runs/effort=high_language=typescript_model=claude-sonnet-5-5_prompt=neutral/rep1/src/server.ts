import { createApp } from "./app.js";
import { BookStore } from "./db.js";

const port = Number(process.env.PORT ?? 3000);
const store = new BookStore(process.env.DB_PATH ?? "books.db");
const server = createApp(store).listen(port, () => {
  console.log(`Book API listening on http://localhost:${port}`);
});

const shutdown = () => {
  server.close(() => {
    store.close();
    process.exit(0);
  });
};
process.on("SIGINT", shutdown);
process.on("SIGTERM", shutdown);
