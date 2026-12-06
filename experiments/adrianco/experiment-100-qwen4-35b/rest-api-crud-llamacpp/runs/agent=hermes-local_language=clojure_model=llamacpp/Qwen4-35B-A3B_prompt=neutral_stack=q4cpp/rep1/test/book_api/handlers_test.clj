(ns book-api.handlers-test
  "Integration tests for the book API HTTP layer.

  Each test runs against a fresh temporary SQLite database, and
  requests are built with ring-mock and passed through the real
  middleware stack (book-api.handlers/app)."
  (:require [book-api.db :as db]
            [book-api.handlers :as handlers]
            [cheshire.core :as json]
            [clojure.string :as str]
            [clojure.test :refer [deftest is testing use-fixtures]]
            [ring.mock.request :as mock])
  (:import [java.nio.file Files]
           [java.nio.file.attribute FileAttribute]))

(defn- temp-db []
  (Files/createTempFile "book-api-test" ".db" (make-array FileAttribute 0)))

(defn- with-fresh-db [f]
  (let [path (temp-db)]
    (db/init! (.toString path))
    (try (f)
         (finally (Files/deleteIfExists path)))))

(use-fixtures :each with-fresh-db)

(defn- json-request
  "Builds a ring-mock request with a JSON content type. The :body
  option is JSON-encoded when it is a map; strings are sent verbatim."
  [method uri & {:keys [body]}]
  (let [req (-> (mock/request method uri)
                (mock/header "Content-Type" "application/json"))]
    (cond
      (nil? body) req
      (string? body) (mock/body req body)
      :else (mock/body req (json/generate-string body)))))

(defn- decode
  "Decodes a JSON response body into keyword-keyed data."
  [body]
  (json/parse-string body true))

(defn- error-message
  [response]
  (get (decode (:body response)) :error))

(defn- create-book!
  "Helper: POSTs a book and returns the decoded response."
  [book]
  (decode (:body (handlers/app (json-request :post "/books" :body book)))))

(deftest health-check-responds-ok
  (let [response (handlers/app (json-request :get "/health"))]
    (is (= 200 (:status response)))
    (is (= "application/json; charset=utf-8"
           (get-in response [:headers "Content-Type"])))
    (is (= {:status "ok"} (decode (:body response)))))
  (testing "a request without a content-type header also works"
    (let [response (handlers/app (mock/request :get "/health"))]
      (is (= 200 (:status response)))
      (is (= {:status "ok"} (decode (:body response)))))))

(deftest create-book-returns-201-and-persists
  (let [response (handlers/app
                  (json-request :post "/books"
                                :body {:title "The Hobbit"
                                       :author "J. R. R. Tolkien"
                                       :year 1937
                                       :isbn "978-0261103283"}))]
    (is (= 201 (:status response)))
    (let [book (decode (:body response))]
      (testing "the response contains the stored record"
        (is (integer? (:id book)))
        (is (= "The Hobbit" (:title book)))
        (is (= "J. R. R. Tolkien" (:author book)))
        (is (= 1937 (:year book)))
        (is (= "978-0261103283" (:isbn book))))
      (testing "the Location header points at the new resource"
        (is (= (str "/books/" (:id book))
               (get-in response [:headers "Location"]))))
      (testing "the book can be fetched again by id"
        (let [fetched (handlers/app (json-request :get (str "/books/" (:id book))))]
          (is (= 200 (:status fetched)))
          (is (= book (decode (:body fetched)))))))))

(deftest create-book-rejects-invalid-input
  (testing "title is required"
    (let [response (handlers/app (json-request :post "/books" :body {:author "Someone"}))]
      (is (= 400 (:status response)))
      (is (str/includes? (error-message response) "title"))))
  (testing "author is required"
    (let [response (handlers/app (json-request :post "/books" :body {:title "Some Book"}))]
      (is (= 400 (:status response)))
      (is (str/includes? (error-message response) "author"))))
  (testing "blank titles are rejected"
    (let [response (handlers/app (json-request :post "/books" :body {:title "   " :author "Someone"}))]
      (is (= 400 (:status response)))))
  (testing "a non-integer year is rejected"
    (let [response (handlers/app (json-request :post "/books"
                                               :body {:title "Some Book" :author "Someone" :year "lots"}))]
      (is (= 400 (:status response)))
      (is (str/includes? (error-message response) "year"))))
  (testing "a missing body is rejected"
    (let [response (handlers/app (json-request :post "/books"))]
      (is (= 400 (:status response)))))
  (testing "malformed JSON is rejected with 400, not a crash"
    (let [response (handlers/app (json-request :post "/books" :body "{not json"))]
      (is (= 400 (:status response)))))
  (testing "a JSON body that is not an object is rejected"
    (let [response (handlers/app (json-request :post "/books" :body "[1,2,3]"))]
      (is (= 400 (:status response)))))
  (testing "a string year is coerced to an integer"
    (let [book (create-book! {:title "Sorted Album" :author "Bruce Springsteen" :year "1984"})]
      (is (= 1984 (:year book))))))

(deftest list-books-supports-author-filter
  (doseq [book [{:title "Carrie" :author "Stephen King"}
                {:title "It" :author "Stephen King"}
                {:title "Misery" :author "Stephen King"}
                {:title "The Shining" :author "Other Author"}]]
    (create-book! book))
  (testing "without a filter all books are returned"
    (let [response (handlers/app (json-request :get "/books"))]
      (is (= 200 (:status response)))
      (is (= 4 (count (decode (:body response)))))))
  (testing "the author filter matches case-insensitively"
    (let [response (handlers/app (json-request :get "/books?author=stephen%20king"))]
      (is (= 200 (:status response)))
      (let [books (decode (:body response))]
        (is (= 3 (count books)))
        (is (every? #(str/includes? (str/lower-case (:author %)) "stephen king") books)))))
  (testing "an author filter with no matches returns an empty list"
    (let [response (handlers/app (json-request :get "/books?author=nobody"))]
      (is (= 200 (:status response)))
      (is (= [] (decode (:body response)))))))

(deftest get-book-by-id
  (let [id (:id (create-book! {:title "Dune" :author "Frank Herbert" :year 1965}))]
    (testing "an existing id returns the book"
      (let [response (handlers/app (json-request :get (str "/books/" id)))]
        (is (= 200 (:status response)))
        (is (= "Dune" (:title (decode (:body response)))))))
    (testing "an unknown id returns 404"
      (let [response (handlers/app (json-request :get "/books/999999"))]
        (is (= 404 (:status response)))
        (is (some? (error-message response)))))
    (testing "a non-numeric id returns 400"
      (let [response (handlers/app (json-request :get "/books/not-a-number"))]
        (is (= 400 (:status response)))))))

(deftest update-book
  (let [id (:id (create-book! {:title "Old Title" :author "Author One" :year 2000}))]
    (testing "a valid PUT replaces the record"
      (let [response (handlers/app (json-request :put (str "/books/" id)
                                                 :body {:title "New Title"
                                                        :author "Author One"
                                                        :year 2001
                                                        :isbn "978-1234567897"}))]
        (is (= 200 (:status response)))
        (let [updated (decode (:body response))]
          (is (= id (:id updated)))
          (is (= "New Title" (:title updated)))
          (is (= 2001 (:year updated)))
          (is (= "978-1234567897" (:isbn updated))))))
    (testing "the change is persisted"
      (let [fetched (handlers/app (json-request :get (str "/books/" id)))]
        (is (= 200 (:status fetched)))
        (is (= "New Title" (:title (decode (:body fetched)))))))
    (testing "an update to an unknown book returns 404"
      (let [response (handlers/app (json-request :put "/books/999999"
                                                 :body {:title "T" :author "A"}))]
        (is (= 404 (:status response)))))
    (testing "an update missing required fields returns 400"
      (let [response (handlers/app (json-request :put (str "/books/" id)
                                                 :body {:author "Only Author"}))]
        (is (= 400 (:status response)))
        (is (str/includes? (error-message response) "title"))))))

(deftest delete-book
  (let [id (:id (create-book! {:title "Doomed Book" :author "Gone Author"}))]
    (testing "deleting an existing book returns 204"
      (let [response (handlers/app (json-request :delete (str "/books/" id)))]
        (is (= 204 (:status response)))))
    (testing "the book is gone afterwards"
      (is (= 404 (:status (handlers/app (json-request :get (str "/books/" id)))))))
    (testing "deleting it again returns 404"
      (let [response (handlers/app (json-request :delete (str "/books/" id)))]
        (is (= 404 (:status response)))))))

(deftest unknown-routes-return-json-404
  (let [response (handlers/app (json-request :get "/no/such/endpoint"))]
    (is (= 404 (:status response)))
    (is (some? (error-message response)))))
