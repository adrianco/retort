(ns book-api.db
  (:require [clojure.java.jdbc :as jdbc]
            [clojure.string :as str]))

(defn db-spec [path]
  {:classname   "org.sqlite.JDBC"
   :subprotocol "sqlite"
   :subname     path})

(defn init-db! [spec]
  (jdbc/execute! spec ["CREATE TABLE IF NOT EXISTS books
                        (id INTEGER PRIMARY KEY AUTOINCREMENT,
                         title TEXT NOT NULL,
                         author TEXT NOT NULL,
                         year INTEGER,
                         isbn TEXT)"]))

(defn create-book! [spec {:keys [title author year isbn]}]
  (jdbc/with-db-transaction [tx spec]
    (jdbc/execute! tx ["INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)"
                       title author year isbn])
    (first (jdbc/query tx ["SELECT * FROM books WHERE id = last_insert_rowid()"]))))

(defn- escape-like [s]
  (-> s (str/replace "\\" "\\\\") (str/replace "%" "\\%") (str/replace "_" "\\_")))

(defn find-books [spec author]
  (if (and author (not (str/blank? author)))
    (jdbc/query spec ["SELECT * FROM books WHERE author LIKE ? ESCAPE '\\' ORDER BY id"
                      (str "%" (escape-like author) "%")])
    (jdbc/query spec ["SELECT * FROM books ORDER BY id"])))

(defn find-book [spec id]
  (first (jdbc/query spec ["SELECT * FROM books WHERE id = ?" id])))

(defn update-book! [spec id {:keys [title author year isbn]}]
  (jdbc/execute! spec ["UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?"
                       title author year isbn id]))

(defn delete-book! [spec id]
  (jdbc/execute! spec ["DELETE FROM books WHERE id = ?" id]))
