(ns book-api.db
  (:require [clojure.java.jdbc :as jdbc]))

(defn init-db! [db-spec]
  "Create the books table if it does not exist."
  (jdbc/db-do-commands db-spec
    "CREATE TABLE IF NOT EXISTS books (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      title TEXT NOT NULL,
      author TEXT NOT NULL,
      year INTEGER,
      isbn TEXT UNIQUE
    )"))

(defn add-book! [db-spec {:keys [title author year isbn]}]
  "Insert a book and return the inserted map with an auto-generated id."
  (let [result (jdbc/insert! db-spec :books
                  {:title title
                   :author author
                   :year year
                   :isbn isbn})]
    ;; SQLite insert! returns: [{:last_insert_rowid() N}]
    (let [m (first result)
          id (first (vals m))]
      {:id id :title title :author author :year year :isbn isbn})))

(defn all-books [db-spec]
  "Return all books."
  (jdbc/query db-spec ["SELECT * FROM books"]))

(defn all-books-by-author [db-spec author]
  "Return books filtered by author."
  (jdbc/query db-spec
    ["SELECT * FROM books WHERE author = ?" author]))

(defn find-book-by-id [db-spec id]
  "Return a single book by its id, or nil."
  (first (jdbc/query db-spec
         ["SELECT * FROM books WHERE id = ?" id])))

(defn update-book! [db-spec id updates]
  "Update the book with the given id. Only supplied keys are updated."
  (jdbc/update! db-spec :books updates ["id = ?" id]))

(defn delete-book! [db-spec id]
  "Delete the book with the given id."
  (jdbc/delete! db-spec :books ["id = ?" id]))
