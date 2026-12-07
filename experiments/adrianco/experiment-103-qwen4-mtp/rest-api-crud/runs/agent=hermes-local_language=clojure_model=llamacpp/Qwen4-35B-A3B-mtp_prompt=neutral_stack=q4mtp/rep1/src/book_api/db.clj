(ns book-api.db
  "SQLite storage layer for the book collection API.

  All functions take a clojure.java.jdbc database spec (see `db-spec`)
  as their first argument. Book maps use keyword keys on input
  (:title :author :year :isbn) and string keys on output so they can be
  serialised to JSON directly."
  (:require [clojure.java.jdbc :as jdbc]
            [clojure.string :as str]))

(defn db-spec
  "SQLite connection spec for the file at db-path."
  [db-path]
  {:classname "org.sqlite.JDBC"
   :subprotocol "sqlite"
   :subname db-path})

(defn init-db!
  "Create the books table if it does not already exist."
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
  "Escape LIKE wildcard characters so that user-supplied filter text
   matches literally. The backslash itself must be escaped first."
  [s]
  (-> s
      (str/replace "\\" "\\\\")
      (str/replace "%" "\\%")
      (str/replace "_" "\\_")))

(defn- row->book
  "Normalise a JDBC result row into a book map with string keys."
  [{:keys [id title author year isbn]}]
  {"id"     (some-> id long)
   "title"  title
   "author" author
   "year"   (some-> year long)
   "isbn"   isbn})

(defn insert-book!
  "Insert a book map ({:title :author :year :isbn}) and return its new id.

  `last_insert_rowid()` is connection-scoped in SQLite, so the INSERT and
  the id lookup must share a single connection — hence the transaction."
  [db {:keys [title author year isbn]}]
  (jdbc/with-db-transaction [tx db]
    (let [counts (jdbc/execute! tx
                                ["INSERT INTO books (title, author, year, isbn)
                                  VALUES (?, ?, ?, ?)"
                                 title author year isbn])]
      (when-not (some pos? (flatten [counts]))
        (throw (ex-info "Book insert failed" {:title title :author author})))
      (let [rows (jdbc/query tx ["SELECT last_insert_rowid() AS id"])]
        (some-> rows first :id long)))))

(defn list-books
  "All books ordered by id. When `author` is a non-blank string, only
   books whose author contains it (case-insensitive substring match,
   with LIKE wildcards escaped) are returned."
  ([db] (list-books db nil))
  ([db author]
   (let [sql (if (and author (not (str/blank? author)))
               ["SELECT * FROM books WHERE author LIKE ? ESCAPE '\\' ORDER BY id"
                (str "%" (escape-like author) "%")]
               ["SELECT * FROM books ORDER BY id"])]
     (map row->book (jdbc/query db sql)))))

(defn get-book
  "Return the book with the given numeric id, or nil."
  [db id]
  (some-> (jdbc/query db ["SELECT * FROM books WHERE id = ?" id])
          first
          row->book))

(defn update-book!
  "Fully replace the book with the given id (title, author, year, isbn).
   Returns the number of rows updated (0 when the id does not exist)."
  [db id {:keys [title author year isbn]}]
  (let [counts (jdbc/execute! db
                              ["UPDATE books
                                   SET title = ?, author = ?, year = ?, isbn = ?
                                 WHERE id = ?"
                               title author year isbn id])]
    (reduce + 0 (flatten [counts]))))

(defn delete-book!
  "Delete the book with the given id.
   Returns the number of rows deleted (0 when the id does not exist)."
  [db id]
  (let [counts (jdbc/execute! db ["DELETE FROM books WHERE id = ?" id])]
    (reduce + 0 (flatten [counts]))))