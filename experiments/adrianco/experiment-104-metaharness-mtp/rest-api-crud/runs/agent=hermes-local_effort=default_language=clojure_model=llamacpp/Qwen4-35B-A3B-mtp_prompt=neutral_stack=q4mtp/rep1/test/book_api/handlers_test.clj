(ns book-api.handlers-test
  "Integration tests: drive the full Ring app (routes + middleware) with
  ring-mock requests against a fresh temp SQLite database per test."
  (:require [book-api.core :refer [app]]
            [book-api.db :as db]
            [cheshire.core :as json]
            [clojure.string :as str]
            [clojure.test :refer [deftest is testing]]
            [ring.mock.request :as mock]))

;; ---------- helpers ----------

(defn- fresh-app
  "A full app bound to a brand-new temp SQLite file."
  []
  (let [^java.io.File f (java.io.File/createTempFile "book-api-test" ".db")]
    (.deleteOnExit f)
    (let [db (db/db-spec (.getAbsolutePath f))]
      (db/init-db! db)
      (app db))))

(defn- parse-body
  "Parse a JSON response body; keys are keywordized, so expectations use
  keyword keys."
  [body]
  (json/parse-string (str body) true))

(defn- error-of [response]
  (:error (parse-body (:body response))))

(defn- request-json
  "Mock request carrying a JSON body."
  ([method uri payload]
   (request-json method uri payload "application/json"))
  ([method uri payload content-type]
   (-> (mock/request method uri)
       (mock/header "content-type" content-type)
       (mock/body (json/generate-string payload)))))

(defn- post-raw [handler uri raw-body]
  (handler (-> (mock/request :post uri)
               (mock/header "content-type" "application/json")
               (mock/body raw-body))))

(defn- get-json [handler uri]
  (handler (mock/request :get uri)))

(defn- post-json [handler uri payload]
  (handler (request-json :post uri payload)))

(defn- put-json [handler uri payload]
  (handler (request-json :put uri payload)))

(defn- delete-json [handler uri]
  (handler (mock/request :delete uri)))

;; ---------- tests ----------

(deftest health-check
  (let [h (fresh-app)]
    (testing "GET /health returns 200 with a JSON status"
      (let [res (get-json h "/health")]
        (is (= 200 (:status res)))
        (is (= "application/json" (get-in res [:headers "Content-Type"])))
        (is (= {:status "ok"} (parse-body (:body res))))))))

(deftest create-and-retrieve-a-book
  (let [h (fresh-app)]
    (testing "POST /books creates a book and returns 201 + Location"
      (let [res (post-json h "/books"
                           {:title "The Hobbit"
                            :author "J.R.R. Tolkien"
                            :year 1937
                            :isbn "978-0261103283"})]
        (is (= 201 (:status res)))
        (is (= "/books/1" (get-in res [:headers "Location"])))
        (let [book (parse-body (:body res))]
          (is (= 1 (:id book)))
          (is (= "The Hobbit" (:title book)))
          (is (= "J.R.R. Tolkien" (:author book)))
          (is (= 1937 (:year book)))
          (is (= "978-0261103283" (:isbn book))))))
    (testing "GET /books/1 returns the stored book"
      (let [res (get-json h "/books/1")]
        (is (= 200 (:status res)))
        (is (= {:id 1
                :title "The Hobbit"
                :author "J.R.R. Tolkien"
                :year 1937
                :isbn "978-0261103283"}
               (parse-body (:body res))))))
    (testing "ids increment across books; an absent year stays null"
      (let [res (post-json h "/books" {:title "1984" :author "George Orwell"})]
        (is (= 201 (:status res)))
        (is (= "/books/2" (get-in res [:headers "Location"])))
        (is (nil? (:year (parse-body (:body res)))))))))

(deftest create-validation
  (let [h (fresh-app)]
    (testing "missing title is rejected"
      (let [res (post-json h "/books" {:author "Someone"})]
        (is (= 400 (:status res)))
        (is (re-find #"title" (error-of res)))))
    (testing "missing author is rejected"
      (let [res (post-json h "/books" {:title "Some Book"})]
        (is (= 400 (:status res)))
        (is (re-find #"author" (error-of res)))))
    (testing "blank title is rejected"
      (is (= 400 (:status (post-json h "/books" {:title "   " :author "A"})))))
    (testing "non-integer year is rejected"
      (let [res (post-json h "/books" {:title "T" :author "A"
                                       :year "nineteen-eighty-four"})]
        (is (= 400 (:status res)))
        (is (re-find #"year" (error-of res)))))
    (testing "malformed JSON is rejected"
      (let [res (post-raw h "/books" "{not json")]
        (is (= 400 (:status res)))
        (is (string? (error-of res)))))
    (testing "a JSON array body is rejected"
      (let [res (h (request-json :post "/books" [1 2 3]))]
        (is (= 400 (:status res)))
        (is (re-find #"JSON object" (error-of res)))))
    (testing "an empty body is rejected"
      (let [res (h (-> (mock/request :post "/books")
                       (mock/header "content-type" "application/json")))]
        (is (= 400 (:status res)))))))

(deftest list-and-author-filter
  (let [h (fresh-app)]
    (doseq [[title author] [["Book One" "Alice Anderson"]
                            ["Book Two" "Bob Barker"]
                            ["Another One" "alice younger"]]]
      (post-json h "/books" {:title title :author author}))
    (testing "GET /books lists everything"
      (let [res (get-json h "/books")]
        (is (= 200 (:status res)))
        (is (= 3 (count (parse-body (:body res)))))))
    (testing "?author= filters by case-insensitive substring"
      (let [res (get-json h "/books?author=alice")
            books (parse-body (:body res))]
        (is (= 200 (:status res)))
        (is (= 2 (count books)))
        (is (= #{"Book One" "Another One"} (set (map :title books))))))
    (testing "?author= with no matches returns an empty list"
      (is (= [] (parse-body (:body (get-json h "/books?author=nobody"))))))
    (testing "wildcards in the filter are literal, not LIKE metacharacters"
      (post-json h "/books" {:title "Solid State" :author "100% Gadget"})
      ;; unescaped, "%" would match every author; escaped, only the literal
      (is (= 1 (count (parse-body (:body (get-json h "/books?author=100%25"))))))
      (is (= 4 (count (parse-body (:body (get-json h "/books")))))))))

(deftest get-missing-and-malformed-id
  (let [h (fresh-app)]
    (testing "GET /books/999 is a JSON 404"
      (let [res (get-json h "/books/999")]
        (is (= 404 (:status res)))
        (is (string? (error-of res)))))
    (testing "GET /books/abc is a 400"
      (let [res (get-json h "/books/abc")]
        (is (= 400 (:status res)))
        (is (re-find #"integer" (error-of res)))))))

(deftest update-book
  (let [h (fresh-app)]
    (post-json h "/books" {:title "Old Title" :author "Original Author"
                           :year 2000 :isbn "OLD-ISBN"})
    (testing "PUT replaces the book; omitted fields become null"
      (let [res (put-json h "/books/1" {:title "New Title" :author "New Author"})]
        (is (= 200 (:status res)))
        (let [book (parse-body (:body res))]
          (is (= 1 (:id book)))
          (is (= "New Title" (:title book)))
          (is (= "New Author" (:author book)))
          (is (nil? (:year book)))
          (is (nil? (:isbn book))))))
    (testing "the replacement is persisted"
      (is (= "New Title"
             (:title (parse-body (:body (get-json h "/books/1")))))))
    (testing "PUT to a missing book is a 404"
      (is (= 404 (:status (put-json h "/books/999" {:title "T" :author "A"})))))
    (testing "PUT still validates title/author"
      (is (= 400 (:status (put-json h "/books/1" {:author "Only Author"})))))))

(deftest delete-book
  (let [h (fresh-app)]
    (post-json h "/books" {:title "Doomed" :author "Nobody"})
    (testing "DELETE returns 204 with an empty body"
      (let [res (delete-json h "/books/1")]
        (is (= 204 (:status res)))
        (is (str/blank? (str (:body res))))))
    (testing "the book is gone afterwards"
      (is (= 404 (:status (get-json h "/books/1"))))
      (is (= 404 (:status (delete-json h "/books/1")))))
    (testing "DELETE of a never-existing book is a 404"
      (is (= 404 (:status (delete-json h "/books/42")))))))

(deftest unknown-routes-are-json-404s
  (let [h (fresh-app)]
    (testing "GET /nope"
      (let [res (get-json h "/nope")]
        (is (= 404 (:status res)))
        (is (string? (error-of res)))))
    (testing "POST to an unknown path"
      (is (= 404 (:status (post-json h "/nope" {:a 1})))))))

(deftest form-encoded-body-is-accepted
  (let [h (fresh-app)]
    (testing "a urlencoded POST works like JSON"
      (let [res (h (-> (mock/request :post "/books")
                       (mock/header "content-type" "application/x-www-form-urlencoded")
                       (mock/body "title=Farnham's+Freehold&author=Robert+A.+Howard")))]
        (is (= 201 (:status res)))
        (is (= "Farnham's Freehold" (:title (parse-body (:body res)))))))))