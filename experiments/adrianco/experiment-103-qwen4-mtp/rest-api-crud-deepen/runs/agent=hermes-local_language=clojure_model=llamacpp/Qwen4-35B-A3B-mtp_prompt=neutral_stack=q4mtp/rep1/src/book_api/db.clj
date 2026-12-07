(ns book-api.db
  "SQLite persistence for the book collection, via clojure.java.jdbc."
  (:require [clojure.java.jdbc :as jdbc]
            [clojure.string :as str]))

(def ^:private create-books-table
  "CREATE TABLE IF NOT EXISTS books (
     id     INTEGER PRIMARY KEY AUTOINCREMENT,
     title  TEXT NOT NULL,
     author TEXT NOT NULL,
     year   INTEGER,
     isbn   TEXT
   )")

(defn make-db
  "Return a clojure.java.jdbc spec for the SQLite database file at `path`
   (String or java.nio.file.Path). The file is created by SQLite on first use."
  [path]
  {:classname   "org.sqlite.JDBC"
   :subprotocol "sqlite"
   :subname     (str path)})

(defn init-db!
  "Create the books table if needed. Safe to call repeatedly."
  [db]
  (jdbc/db-do-commands db create-books-table)
  db)

(defn- row->book [{:keys [id title author year isbn]}]
  {:id id :title title :author author :year year :isbn isbn})

(defn- like-substring-pattern
  "Build a LIKE pattern for literal, case-insensitive substring matching of s.
   SQLite LIKE is case-insensitive for ASCII by default; LIKE wildcards in the
   user input are escaped and the query uses ESCAPE '\\'."
  [s]
  (str "%" (-> s
               (str/replace "\\" "\\\\")
               (str/replace "%" "\\%")
               (str/replace "_" "\\_"))
       "%"))

(defn create-book!
  "Insert a book map (:title :author required; :year :isbn optional) and
   return the stored book including its generated :id.

   The insert and the last_insert_rowid() lookup share one transaction
   connection, because last_insert_rowid() is per-connection in SQLite."
  [db {:keys [title author year isbn]}]
  (jdbc/with-db-transaction [tx db]
    (jdbc/insert! tx :books {:title title :author author :year year :isbn isbn})
    (let [id  (-> (jdbc/query tx ["SELECT last_insert_rowid() AS id"])
                  first
                  :id)
          row (first (jdbc/query tx ["SELECT * FROM books WHERE id = ?" id]))]
      (when row (row->book row)))))

(defn list-books
  "Return all books ordered by id. When `author` is a non-blank string, keep
   only books whose author contains it (case-insensitive substring match)."
  ([db] (list-books db nil))
  ([db author]
   (let [rows (if (and (string? author) (not (str/blank? author)))
                (jdbc/query db ["SELECT * FROM books WHERE author LIKE ? ESCAPE '\\' ORDER BY id"
                                (like-substring-pattern author)])
                (jdbc/query db ["SELECT * FROM books ORDER BY id"]))]
     (map row->book rows))))

(defn get-book
  "Return the book with id `id` (integer), or nil when absent."
  [db id]
  (when-let [row (first (jdbc/query db ["SELECT * FROM books WHERE id = ?" id]))]
    (row->book row)))

(defn update-book!
  "Replace the book `id` with the fields of `book` (full replacement: fields
   whose value is nil are stored as NULL). Returns the updated book, or nil
   when no row with that id exists."
  [db id book]
  (let [counts (jdbc/update! db :books book ["id = ?" id])]
    (when (boolean (some pos? (flatten [counts])))
      (get-book db id))))

(defn delete-book!
  "Delete the book `id`. Returns true when a row was deleted, false otherwise."
  [db id]
  (let [counts (jdbc/delete! db :books ["id = ?" id])]
    (boolean (some pos? (flatten [counts])))))