(ns book-api.db
  "SQLite persistence for the book collection, via clojure.java.jdbc."
  (:require [clojure.java.jdbc :as jdbc]
            [clojure.string :as str]
            [clojure.walk :as walk]))

(defn db-spec
  "clojure.java.jdbc spec for a SQLite file at db-path."
  [db-path]
  {:classname "org.sqlite.JDBC"
   :subprotocol "sqlite"
   :subname db-path})

(defn- kw-row
  "Keywordize the string column names jdbc returns."
  [row]
  (walk/keywordize-keys row))

(defn init-db!
  "Create the books table if it does not exist yet."
  [db]
  (jdbc/execute! db
                 ["CREATE TABLE IF NOT EXISTS books (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    title TEXT NOT NULL,
                    author TEXT NOT NULL,
                    year INTEGER,
                    isbn TEXT)"])
  nil)

(defn- escape-like
  "Escape LIKE wildcards (%, _, backslash) so user filter input matches
  literally. Backslashes must be escaped first."
  [s]
  (-> s
      (str/replace "\\" "\\\\")
      (str/replace "%" "\\%")
      (str/replace "_" "\\_")))

(defn- like-param
  [filter]
  (str "%" (escape-like filter) "%"))

(defn insert-book!
  "Insert a book map {:title :author :year :isbn}; returns the new id.
  The rowid lookup shares the insert's transaction connection, because
  last_insert_rowid() is per-connection in SQLite."
  [db {:keys [title author year isbn]}]
  (jdbc/with-db-transaction [tx db]
    (let [counts (jdbc/execute! tx
                                ["INSERT INTO books (title, author, year, isbn)
                                  VALUES (?, ?, ?, ?)"
                                 title author year isbn])
          _ (when-not (some pos? (flatten [counts]))
              (throw (ex-info "book insert failed" {})))
          rows (jdbc/query tx ["SELECT last_insert_rowid() AS id"])]
      (:id (first rows)))))

(defn list-books
  "All books ordered by id; when author-filter is present, keep only books
  whose author contains it (case-insensitive substring, wildcards literal)."
  ([db] (list-books db nil))
  ([db author-filter]
   (if (str/blank? author-filter)
     (map kw-row
          (jdbc/query db ["SELECT id, title, author, year, isbn FROM books ORDER BY id"]))
     (map kw-row
          (jdbc/query db
                      [(format "SELECT id, title, author, year, isbn FROM books
                                WHERE author LIKE ? ESCAPE '%s'
                                ORDER BY id" "\\")
                       (like-param author-filter)])))))

(defn get-book
  "Fetch one book by id, or nil when absent."
  [db id]
  (let [rows (jdbc/query db ["SELECT id, title, author, year, isbn FROM books WHERE id = ?" id])]
    (when (seq rows)
      (kw-row (first rows)))))

(defn update-book!
  "Full replacement of a book's fields. Returns true when a row was updated."
  [db id {:keys [title author year isbn]}]
  (let [counts (jdbc/execute! db
                              ["UPDATE books
                                SET title = ?, author = ?, year = ?, isbn = ?
                                WHERE id = ?"
                               title author year isbn id])]
    (boolean (some pos? (flatten [counts])))))

(defn delete-book!
  "Delete the book with the given id. Returns true when a row was deleted."
  [db id]
  (let [counts (jdbc/execute! db ["DELETE FROM books WHERE id = ?" id])]
    (boolean (some pos? (flatten [counts])))))