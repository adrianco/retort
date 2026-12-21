(ns book-api.core
  (:require [ring.adapter.jetty :refer [run-jetty]]
            [book-api.handlers :as handlers])
  (:gen-class))

(defn -main [& _args]
  (let [port (Integer/parseInt (or (System/getenv "PORT") "3000"))
        db-path (or (System/getenv "BOOKS_DB") "books.db")]
    (println (str "Starting Book API on port " port " (db: " db-path ")"))
    (run-jetty (handlers/app db-path) {:port port :join? true})))
