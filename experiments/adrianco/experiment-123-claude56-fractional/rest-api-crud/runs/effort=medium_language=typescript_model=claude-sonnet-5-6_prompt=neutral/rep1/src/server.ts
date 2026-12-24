import { createApp } from "./app.js";
import { createStore } from "./db.js";

const port = Number(process.env.PORT ?? 3000);
const store = createStore(process.env.DB_PATH ?? "books.db");

const server = createApp(store).listen(port, (error) => {
  if (error) throw error;
  console.log(`Listening on http://localhost:${port}`);
});

for (const signal of ["SIGINT", "SIGTERM"]) {
  process.once(signal, () => {
    server.close(() => store.close());
  });
}
