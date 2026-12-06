(ns book-api.core-test
  (:require [clojure.test :refer :all]
            [ring.mock.request :refer [request]]
            [book-api.core :as core]
            [book-api.db :as db]
            [cheshire.core :as json]))

;; --- Helpers ----------------------------------------------------------------

(defn- make-test-app []
  (let [tmpfile (java.io.File. (System/getProperty "java.io.tmpdir")
                               (str "test-books-" (System/currentTimeMillis) "-" (rand-int 100000) ".db"))
        db-spec {:subprotocol "sqlite"
                 :subname     (.getAbsolutePath tmpfile)}]
    (db/init-db! db-spec)
    {:app (core/make-app db-spec)
     :db-spec db-spec
     :tmpfile tmpfile}))

(defn- cleanup-test-app [{:keys [tmpfile]}]
  (when (.exists tmpfile)
    (.delete tmpfile)))

(defn- json-request [method uri body]
  (-> (request method uri)
      (assoc :body (json/generate-string body))
      (assoc-in [:headers "Content-Type"] "application/json")))

(defn- get-request [uri]
  (request :get uri))

(defn- delete-request [uri]
  (request :delete uri))

(defn- parse-body [resp]
  (let [body (:body resp)]
    (if (string? body)
      (json/parse-string body true)
      body)))

;; --- Fixtures ---------------------------------------------------------------

(defonce test-state (atom nil))

(use-fixtures :once
  (fn [f]
    (reset! test-state (make-test-app))
    (f)
    (cleanup-test-app @test-state)))

(use-fixtures :each
  (fn [f]
    (let [{:keys [db-spec]} @test-state]
      (try
        (clojure.java.jdbc/db-do-commands db-spec "DELETE FROM books")
        (catch Exception _)))
    (f)))

(defn app []
  (:app @test-state))

;; --- Tests ------------------------------------------------------------------

(deftest health-check
  (let [resp ((app) (get-request "/health"))]
    (is (= 200 (:status resp)))
    (is (= "ok" (:status (parse-body resp))))))

(deftest create-book
  (let [resp ((app) (json-request :post "/books"
            {"title" "The Clojure Guide"
             "author" "John Smith"
             "year" 2024
             "isbn" "978-0-000000-00-0"}))]
    (is (= 201 (:status resp)))
    (let [book (parse-body resp)]
      (is (= "The Clojure Guide" (:title book)))
      (is (= "John Smith" (:author book)))
      (is (= 2024 (:year book)))
      (is (= "978-0-000000-00-0" (:isbn book)))
      (is (some? (:id book)))
      (is (number? (:id book))))))

(deftest create-book-validation
  (let [resp ((app) (json-request :post "/books"
            {"author" "Jane Doe"
             "year" 2023}))]
    (is (= 400 (:status resp)))
    (is (some? (:error (parse-body resp)))))
  (let [resp ((app) (json-request :post "/books"
            {"title" "Some Book"
             "year" 2023}))]
    (is (= 400 (:status resp)))
    (is (some? (:error (parse-body resp))))))

(deftest list-books
  (let [{:keys [db-spec]} @test-state]
    (db/add-book! db-spec {:title "Book A" :author "Alice" :year 2020 :isbn "isbn-a"})
    (db/add-book! db-spec {:title "Book B" :author "Alice" :year 2021 :isbn "isbn-b"})
    (db/add-book! db-spec {:title "Book C" :author "Bob" :year 2022 :isbn "isbn-c"}))
  (let [resp ((app) (get-request "/books"))]
    (is (= 200 (:status resp)))
    (is (= 3 (count (parse-body resp)))))
  ;; Filter by author - use URL query string
  (let [resp ((app) (get-request "/books?author=Alice"))]
    (is (= 200 (:status resp)))
    (is (= 2 (count (parse-body resp))))
    (is (every? #(= "Alice" (:author %)) (parse-body resp)))))

(deftest get-single-book
  (let [{:keys [db-spec]} @test-state
        book (db/add-book! db-spec {:title "Unique Book" :author "Eve" :year 2023})]
    (let [resp ((app) (get-request (str "/books/" (:id book))))]
      (is (= 200 (:status resp)))
      (is (= "Unique Book" (:title (parse-body resp)))))
    (let [resp ((app) (get-request "/books/9999"))]
      (is (= 404 (:status resp))))))

(deftest update-book
  (let [{:keys [db-spec]} @test-state
        book (db/add-book! db-spec {:title "Old Title" :author "Author" :year 2020})]
    (let [resp ((app) (json-request :put (str "/books/" (:id book))
              {"title" "New Title"}))]
      (is (= 200 (:status resp)))
      (is (= "New Title" (:title (parse-body resp))))
      (is (= "Author" (:author (parse-body resp)))))))

(deftest delete-book
  (let [{:keys [db-spec]} @test-state
        book (db/add-book! db-spec {:title "To Delete" :author "Author" :year 2020})]
    (let [resp ((app) (delete-request (str "/books/" (:id book))))]
      (is (= 204 (:status resp))))
    (let [resp ((app) (get-request (str "/books/" (:id book))))]
      (is (= 404 (:status resp))))))

(deftest delete-nonexistent-book
  (let [resp ((app) (delete-request "/books/9999"))]
    (is (= 404 (:status resp)))))
