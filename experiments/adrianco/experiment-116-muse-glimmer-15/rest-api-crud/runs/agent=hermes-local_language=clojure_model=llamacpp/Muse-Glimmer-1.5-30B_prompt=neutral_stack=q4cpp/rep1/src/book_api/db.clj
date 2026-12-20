(ns book-api.db
  (:require [clojure.java.jdbc :as jdbc]))

(defn db-spec [path]
  {:subprotocol "sqlite" :subname path :classname "org.sqlite.JDBC"})

(defn init-db! [spec]
  (jdbc/execute! spec
    ["CREATE TABLE IF NOT EXISTS books (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        author TEXT NOT NULL,
        year INTEGER,
        isbn TEXT)"])
  spec)

(defn create-book! [spec {:keys [title author year isbn]}]
  (jdbc/with-db-transaction [tx spec]
    (jdbc/insert! tx :books {:title title :author author :year year :isbn isbn})
    (let [rowid (:id (first (jdbc/query tx ["SELECT last_insert_rowid() AS id"])))]
      {:id rowid :title title :author author :year year :isbn isbn})))

(defn escape-like [s]
  (-> s (clojure.string/replace "\\" "\\\\") (clojure.string/replace "%" "\\%") (clojure.string/replace "_" "\\_")))

(defn all-books [spec author-filter]
  (if (and author-filter (not (clojure.string/blank? author-filter)))
    (jdbc/query spec ["SELECT id, title, author, year, isbn FROM books WHERE author LIKE ? ESCAPE '\\' ORDER BY id" (str "%" (escape-like author-filter) "%")])
    (jdbc/query spec ["SELECT id, title, author, year, isbn FROM books ORDER BY id"])))

(defn get-book [spec id]
  (first (jdbc/query spec ["SELECT id, title, author, year, isbn FROM books WHERE id = ?" id])))

(defn update-book! [spec id {:keys [title author year isbn]}]
  (let [n (jdbc/update! spec :books {:title title :author author :year year :isbn isbn} ["id = ?" id])]
    (when (some pos? (flatten [n])) (get-book spec id))))

(defn delete-book! [spec id]
  (some pos? (flatten [(jdbc/delete! spec :books ["id = ?" id])])))
