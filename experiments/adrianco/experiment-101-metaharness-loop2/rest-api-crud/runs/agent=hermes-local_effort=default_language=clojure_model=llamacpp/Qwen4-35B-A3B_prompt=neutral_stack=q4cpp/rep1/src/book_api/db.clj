(ns book-api.db
  "SQLite persistence for the book collection.

   Every function takes an explicit db spec so callers (and tests) can
   point the API at any SQLite file. The spec is a plain map understood by
   clojure.java.jdbc / sqlite-jdbc."
  (:require [clojure.java.jdbc :as jdbc]
            [clojure.string :as str]))

(defn sqlite-spec
  "SQLite connection spec for a database file (java.nio.file.Path or String
   path). The Path object should be kept as-is; converting a bare String
   with Paths/get can pick the wrong overload."
  [db-file]
  {:classname   "org.sqlite.JDBC"
   :subprotocol "sqlite"
   :subname     (str db-file)})

(defn default-db-spec
  "Spec for the BOOKS_DB environment variable (default: books.db)."
  []
  (sqlite-spec (or (System/getenv "BOOKS_DB") "books.db")))

(defn init-db!
  "Creates the books table if it does not exist yet."
  [db]
  (jdbc/execute! db ["CREATE TABLE IF NOT EXISTS books (
                      id     INTEGER PRIMARY KEY AUTOINCREMENT,
                      title  TEXT NOT NULL,
                      author TEXT NOT NULL,
                      year   INTEGER,
                      isbn   TEXT)"])
  db)

(defn- normalize-row
  "java.jdbc result rows may use string or keyword keys; normalize to one
   book map with keyword keys."
  [row]
  (let [g (fn [k] (if (contains? row k) (get row k) (get row (name k))))]
    {:id     (g :id)
     :title  (g :title)
     :author (g :author)
     :year   (g :year)
     :isbn   (g :isbn)}))

(defn- like-escape
  "Escape %, _ and \\ so user input is matched literally by SQLite LIKE."
  [s]
  (str/replace s #"[\\%_]" (fn [m] (str "\\" m))))

(defn fetch-books
  "All books ordered by id, optionally filtered to authors whose name
   contains `author` as a case-insensitive substring. A nil/blank filter
   returns everything."
  ([db] (fetch-books db nil))
  ([db author]
   (let [rows (if (and author (not (str/blank? author)))
                (jdbc/query db ["SELECT id, title, author, year, isbn FROM books
                                 WHERE author LIKE ? ESCAPE '\\'
                                 ORDER BY id"
                                (str "%" (like-escape author) "%")])
                (jdbc/query db ["SELECT id, title, author, year, isbn FROM books
                                 ORDER BY id"]))]
     (map normalize-row rows))))

(defn fetch-book
  "The book with the given numeric id, or nil."
  [db id]
  (when-let [row (first (jdbc/query db ["SELECT id, title, author, year, isbn
                                        FROM books WHERE id = ?" id]))]
    (normalize-row row)))

(defn insert-book!
  "Insert a book and return it with its generated id.

   The insert and the last_insert_rowid() lookup must share one
   connection: rowids are per-connection in SQLite, hence the explicit
   transaction."
  [db {:keys [title author year isbn]}]
  (jdbc/with-db-transaction [tx db]
    (jdbc/execute! tx ["INSERT INTO books (title, author, year, isbn)
                       VALUES (?, ?, ?, ?)"
                       title author year isbn])
    (let [rows (jdbc/query tx ["SELECT last_insert_rowid() AS id"])]
      (fetch-book tx (long (first (vals (first rows))))))))

(defn update-book!
  "Full replacement of a book's fields (omitted fields become NULL).
   Returns the updated book, or nil when no row with that id exists."
  [db id {:keys [title author year isbn]}]
  (let [counts (jdbc/execute! db ["UPDATE books
                                  SET title = ?, author = ?, year = ?, isbn = ?
                                  WHERE id = ?"
                                  title author year isbn id])]
    (when (some pos? (flatten [counts]))
      (fetch-book db id))))

(defn delete-book!
  "Delete a book by id. Returns true when a row was removed."
  [db id]
  (let [counts (jdbc/execute! db ["DELETE FROM books WHERE id = ?" id])]
    (boolean (some pos? (flatten [counts])))))
