(ns book-api.db
  (:require [clojure.java.jdbc :as jdbc]))

(defn make-spec [path]
  {:classname "org.sqlite.JDBC"
   :subprotocol "sqlite"
   :subname path})

(defn init! [spec]
  (jdbc/execute! spec
                 ["CREATE TABLE IF NOT EXISTS books (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, author TEXT NOT NULL, year INTEGER, isbn TEXT)"])
  spec)

(defn insert-book! [spec {:keys [title author year isbn]}]
  (jdbc/with-db-transaction [tx spec]
    (jdbc/insert! tx :books {:title title :author author :year year :isbn isbn})
    (let [id (:id (first (jdbc/query tx ["SELECT last_insert_rowid() AS id"]))) ]
      (first (jdbc/query tx ["SELECT id, title, author, year, isbn FROM books WHERE id = ?" id])))))

(defn get-by-id [spec id]
  (first (jdbc/query spec
                     ["SELECT id, title, author, year, isbn FROM books WHERE id = ?" id])))

(defn list-books [spec author-filter]
  (if (and author-filter (not (clojure.string/blank? author-filter)))
    ;; SQLite LIKE is case-insensitive for ASCII; escape wildcards for literal substring match.
    (let [pattern (str "%"
                       (reduce (fn [s c]
                                 (if (#{\% \_ \\} c) (str s "\\" c) (str s c)))
                               ""
                               author-filter)
                       "%")]
      (jdbc/query spec
                  ["SELECT id, title, author, year, isbn FROM books WHERE author LIKE ? ESCAPE '\\' ORDER BY id" pattern]))
    (jdbc/query spec
                ["SELECT id, title, author, year, isbn FROM books ORDER BY id"])))

(defn update-book! [spec id {:keys [title author year isbn]}]
  (let [counts (jdbc/update! spec :books {:title title :author author :year year :isbn isbn}
                             ["id = ?" id])]
    (boolean (some pos? (flatten [counts])))))

(defn delete-book! [spec id]
  (let [counts (jdbc/delete! spec :books ["id = ?" id])]
    (boolean (some pos? (flatten [counts])))))
