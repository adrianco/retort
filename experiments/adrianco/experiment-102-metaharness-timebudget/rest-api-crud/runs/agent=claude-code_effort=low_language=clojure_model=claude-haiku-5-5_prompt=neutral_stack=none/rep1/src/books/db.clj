(ns books.db
  "SQLite persistence for the book collection."
  (:require [next.jdbc :as jdbc]
            [next.jdbc.result-set :as rs]))

(def ^:private schema
  "CREATE TABLE IF NOT EXISTS books (
     id     INTEGER PRIMARY KEY AUTOINCREMENT,
     title  TEXT NOT NULL,
     author TEXT NOT NULL,
     year   INTEGER,
     isbn   TEXT)")

(defn datasource
  "Opens a datasource for the SQLite file at `path` and ensures the schema exists."
  [path]
  (let [ds (jdbc/get-datasource {:dbtype "sqlite" :dbname path})]
    (jdbc/execute! ds [schema])
    ds))

(def ^:private opts {:builder-fn rs/as-unqualified-maps})

(defn- ->book [row]
  (when row
    (update row :year #(some-> % int))))

(defn insert!
  "Inserts a book map {:title :author :year :isbn} and returns it with its :id."
  [ds {:keys [title author year isbn]}]
  (let [row (jdbc/execute-one! ds
              ["INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?) RETURNING *"
               title author year isbn]
              opts)]
    (->book row)))

(defn find-by-id [ds id]
  (->book (jdbc/execute-one! ds ["SELECT * FROM books WHERE id = ?" id] opts)))

(defn find-all
  "Returns all books, optionally filtered by exact author match."
  ([ds] (find-all ds nil))
  ([ds author]
   (let [rows (if author
                (jdbc/execute! ds ["SELECT * FROM books WHERE author = ? ORDER BY id" author] opts)
                (jdbc/execute! ds ["SELECT * FROM books ORDER BY id"] opts))]
     (mapv ->book rows))))

(defn update!
  "Replaces the book with `id` using the given fields. Returns the updated book or nil."
  [ds id {:keys [title author year isbn]}]
  (->book (jdbc/execute-one! ds
            ["UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ? RETURNING *"
             title author year isbn id]
            opts)))

(defn delete!
  "Deletes the book with `id`. Returns true if a row was removed."
  [ds id]
  (pos? (:next.jdbc/update-count
         (jdbc/execute-one! ds ["DELETE FROM books WHERE id = ?" id]))))

(defn ping
  "Returns true if the database answers a trivial query."
  [ds]
  (try
    (jdbc/execute-one! ds ["SELECT 1"])
    true
    (catch Exception _ false)))
