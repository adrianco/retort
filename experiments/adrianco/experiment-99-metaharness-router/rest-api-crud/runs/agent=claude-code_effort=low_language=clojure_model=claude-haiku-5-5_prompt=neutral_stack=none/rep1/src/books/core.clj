(ns books.core
  "Entry point. Environment variables:
  BOOKS_DB  path to the SQLite file (default: books.db)
  PORT      HTTP port (default: 3000)"
  (:require [books.app :as app]
            [books.db :as db]
            [ring.adapter.jetty :as jetty]))

(defn -main [& _args]
  (let [db-path (or (System/getenv "BOOKS_DB") "books.db")
        port    (Long/parseLong (or (System/getenv "PORT") "3000"))
        ds      (db/datasource db-path)]
    (db/init! ds)
    (println (str "Books API listening on http://localhost:" port " (db: " db-path ")"))
    (jetty/run-jetty (app/make-app ds) {:port port :join? true})))
