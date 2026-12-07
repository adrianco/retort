(ns books.core
  "Entry point: starts the Jetty server. Configure with DB_PATH and PORT env vars."
  (:require [books.db :as db]
            [books.handler :as handler]
            [ring.adapter.jetty :as jetty])
  (:gen-class))

(defn start
  "Starts the server and returns the Jetty instance."
  [{:keys [db-path port] :or {db-path "books.db" port 3000}}]
  (let [ds (db/datasource db-path)]
    (jetty/run-jetty (handler/app ds) {:port port :join? false})))

(defn -main [& _]
  (let [port (Long/parseLong (or (System/getenv "PORT") "3000"))
        db-path (or (System/getenv "DB_PATH") "books.db")]
    (start {:db-path db-path :port port})
    (println (str "Book API listening on port " port))))
