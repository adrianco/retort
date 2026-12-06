(ns book-api.db
  "SQLite-backed storage for the book collection.

  The active JDBC spec is held in an atom so that tests (and the REPL)
  can point the application at a scratch database file without touching
  the production database."
  (:require [clojure.java.jdbc :as jdbc]
            [clojure.string :as str]))

(def ^:private db-spec (atom nil))

(def ^:private schema-ddl
  "CREATE TABLE IF NOT EXISTS books (
     id     INTEGER PRIMARY KEY AUTOINCREMENT,
     title  TEXT NOT NULL,
     author TEXT NOT NULL,
     year   INTEGER,
     isbn   TEXT
   )")

(defn init!
  "Opens (and creates the schema for) the SQLite database at db-path.
  db-path is normally a file path; pass \":memory:\" for an ephemeral
  database. Safe to call repeatedly (CREATE TABLE IF NOT EXISTS)."
  [db-path]
  (let [spec {:classname "org.sqlite.JDBC"
              :subprotocol "sqlite"
              :subname (str db-path)}]
    (reset! db-spec spec)
    (jdbc/db-do-commands spec schema-ddl)
    spec))

(defn- escape-like
  "Escapes LIKE wildcards in user input so that a filter string is
  matched literally (the SQL uses ESCAPE '\\')."
  [s]
  (-> s
      (str/replace "\\" "\\\\")
      (str/replace "%" "\\%")
      (str/replace "_" "\\_")))

(def ^:private select-columns
  "SELECT id, title, author, year, isbn FROM books")

(defn all-books
  "Returns every book, ordered by id."
  []
  (jdbc/query @db-spec [(str select-columns " ORDER BY id")]))

(defn books-by-author
  "Returns books whose author contains `author` as a substring,
  matched case-insensitively (SQLite's LIKE is case-insensitive for
  ASCII by default), ordered by id."
  [author]
  (jdbc/query @db-spec
              [(str select-columns
                    " WHERE author LIKE ? ESCAPE '\\' ORDER BY id")
               (str "%" (escape-like author) "%")]))

(defn get-book
  "Returns the book with the given id as a map, or nil when no such
  book exists."
  [id]
  (first (jdbc/query @db-spec
                     [(str select-columns " WHERE id = ?") id])))

(defn create-book!
  "Inserts a {:title :author :year :isbn} map and returns the stored
  record including its generated id. The insert and the id lookup run
  in one transaction so that last_insert_rowid() refers to the same
  connection that performed the insert."
  [{:keys [title author year isbn]}]
  (jdbc/with-db-transaction [tx @db-spec]
    (jdbc/insert! tx :books {:title title :author author :year year :isbn isbn})
    (let [{id :last_insert_rowid}
          (first (jdbc/query tx ["SELECT last_insert_rowid() AS last_insert_rowid"]))]
      (first (jdbc/query tx [(str select-columns " WHERE id = ?") id])))))

(defn update-book!
  "Replaces the mutable fields of the book with the given id and
  returns the updated record, or nil when no such book exists."
  [id {:keys [title author year isbn]}]
  (when (get-book id)
    (jdbc/execute! @db-spec
                   ["UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?"
                    title author year isbn id])
    (get-book id)))

(defn delete-book!
  "Deletes the book with the given id. Returns true when a row was
  removed, false when no such book exists."
  [id]
  (let [counts (jdbc/execute! @db-spec ["DELETE FROM books WHERE id = ?" id])]
    (boolean (some pos? (flatten [counts])))))
