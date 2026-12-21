import { createApp } from "./app";
import { SqliteBookStore } from "./store";

const port = Number(process.env.PORT ?? 3000);
const dbPath = process.env.DB_PATH ?? "books.db";

const store = new SqliteBookStore(dbPath);
const app = createApp(store);

app.listen(port, () => {
  console.log(`Book API listening on http://localhost:${port} (database: ${dbPath})`);
});
