(ns books
  (:require [clojure.data.json :as json]
            [clojure.java.jdbc :as jdbc]
            [clojure.string :as str]
            [compojure.core :refer [routes GET POST PUT DELETE ANY]]
            [ring.adapter.jetty :as jetty]
            [ring.middleware.params :refer [wrap-params]]))

(defn database [path]
  (let [db {:classname "org.sqlite.JDBC" :subprotocol "sqlite" :subname path}]
    (jdbc/execute! db ["CREATE TABLE IF NOT EXISTS books (
      id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL,
      author TEXT NOT NULL, year INTEGER, isbn TEXT)"])
    db))

(defn response [status data]
  {:status status :headers {"Content-Type" "application/json; charset=utf-8"}
   :body (json/write-str data)})

(def missing (response 404 {:error "Not found"}))

(defn book-result [db status query]
  (if-let [book (first (jdbc/query db query))]
    (response status book)
    missing))

(defn required? [value]
  (and (string? value) (not (str/blank? value))))

(defn save-book [db id body]
  (let [data (try (json/read-str (slurp body :encoding "UTF-8")
                                 :extra-data-fn json/on-extra-throw)
                  (catch Exception _ nil))
        [title author year isbn] (map #(get data %) ["title" "author" "year" "isbn"])]
    (cond
      (not (map? data)) (response 400 {:error "Expected a JSON object"})
      (not-every? required? [title author])
      (response 400 {:error "title and author must be nonblank strings"})
      (and (some? year) (not (int? year))) (response 400 {:error "year must be an integer"})
      (and (some? isbn) (not (string? isbn))) (response 400 {:error "isbn must be a string"})
      id (book-result db 200 ["UPDATE books SET title=?, author=?, year=?, isbn=?
                               WHERE id=? RETURNING *" title author year isbn id])
      :else (book-result db 201 ["INSERT INTO books(title, author, year, isbn)
                                  VALUES (?, ?, ?, ?) RETURNING *" title author year isbn]))))

(defn app [db]
  (let [handler
        (wrap-params
         (routes
          (GET "/health" [] (response 200 {:status "ok"}))
          (GET "/books" request
            (let [author (get-in request [:query-params "author"])]
              (response 200 (jdbc/query db (if author
                                             ["SELECT * FROM books WHERE author=? ORDER BY id" author]
                                             ["SELECT * FROM books ORDER BY id"])))))
          (POST "/books" request (save-book db nil (:body request)))
          (GET "/books/:id" [id]
            (book-result db 200 ["SELECT * FROM books WHERE id=?" id]))
          (PUT "/books/:id" [id :as request] (save-book db id (:body request)))
          (DELETE "/books/:id" [id]
            (book-result db 200 ["DELETE FROM books WHERE id=? RETURNING *" id]))
          (ANY "*" [] missing)))]
    (fn [request]
      (try (handler request)
           (catch Exception e
             (.printStackTrace e)
             (response 500 {:error "Internal server error"}))))))

(defn -main [& _]
  (jetty/run-jetty (app (database (or (System/getenv "DB_PATH") "books.db")))
                   {:port (parse-long (or (System/getenv "PORT") "3000"))}))
