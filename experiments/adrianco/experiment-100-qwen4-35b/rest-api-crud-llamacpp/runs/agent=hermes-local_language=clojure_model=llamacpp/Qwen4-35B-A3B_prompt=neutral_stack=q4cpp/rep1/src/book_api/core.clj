(ns book-api.core
  "Entry point: initialises the SQLite database and starts the Jetty
  HTTP server."
  (:gen-class)
  (:require [book-api.db :as db]
            [book-api.handlers :as handlers]
            [ring.adapter.jetty :as jetty]))

(defn -main
  "Starts the API.

  Configuration (first match wins):
    - port:     first command-line argument, or $PORT, or 3000
    - database: $BOOKS_DB (a SQLite file path), or books.db in the
                current working directory

  Example: PORT=8080 BOOKS_DB=/tmp/books.db clj -M -m book-api.core"
  [& args]
  (let [port (Integer/parseInt (or (first args)
                                   (System/getenv "PORT")
                                   "3000"))
        db-path (or (System/getenv "BOOKS_DB") "books.db")]
    (db/init! db-path)
    (println (str "book-api listening on http://0.0.0.0:" port
                  " (sqlite database: " db-path ")"))
    (flush)
    (jetty/run-jetty #'handlers/app {:port port :join? true})))
