(ns books.db
  "SQLite persistence for books. Every function takes a datasource."
  (:require [next.jdbc :as jdbc]
            [next.jdbc.result-set :as rs]))

(def ^:private opts {:builder-fn rs/as-unqualified-lower-maps})

(defn datasource
  "Creates a datasource backed by the SQLite file at `db-path`."
  [db-path]
  (jdbc/get-datasource {:jdbcUrl (str "jdbc:sqlite:" db-path)}))

(def ^:private schema
  "CREATE TABLE IF NOT EXISTS books (
     id     INTEGER PRIMARY KEY AUTOINCREMENT,
     title  TEXT NOT NULL,
     author TEXT NOT NULL,
     year   INTEGER,
     isbn   TEXT)")

(defn init!
  "Creates the books table if it does not exist."
  [ds]
  (jdbc/execute! ds [schema])
  nil)

(defn ping
  "Runs a trivial query; throws if the database is unreachable."
  [ds]
  (jdbc/execute-one! ds ["SELECT 1"] opts))

(defn create-book!
  [ds {:keys [title author year isbn]}]
  (jdbc/execute-one! ds
                     ["INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?) RETURNING *"
                      title author year isbn]
                     opts))

(defn find-book
  [ds id]
  (jdbc/execute-one! ds ["SELECT * FROM books WHERE id = ?" id] opts))

(defn list-books
  "Returns all books ordered by id. When `author` is non-nil, only books whose
  author matches case-insensitively are returned."
  [ds author]
  (if (some? author)
    (jdbc/execute! ds ["SELECT * FROM books WHERE lower(author) = lower(?) ORDER BY id" author] opts)
    (jdbc/execute! ds ["SELECT * FROM books ORDER BY id"] opts)))

(defn update-book!
  "Replaces the fields of book `id`. Returns the updated row, or nil if no such book."
  [ds id {:keys [title author year isbn]}]
  (jdbc/execute-one! ds
                     ["UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ? RETURNING *"
                      title author year isbn id]
                     opts))

(defn delete-book!
  "Deletes book `id`. Returns true if a row was deleted."
  [ds id]
  (some? (jdbc/execute-one! ds ["DELETE FROM books WHERE id = ? RETURNING id" id] opts)))
