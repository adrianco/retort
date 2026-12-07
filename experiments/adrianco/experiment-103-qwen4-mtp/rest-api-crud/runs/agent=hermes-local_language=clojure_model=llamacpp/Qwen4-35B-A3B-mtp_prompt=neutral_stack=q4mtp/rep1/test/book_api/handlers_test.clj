(ns book-api.handlers-test
  "Integration tests exercising the full ring app (routes + middleware +
  SQLite) with ring-mock requests against a fresh temp database per test."
  (:require [book-api.core :as core]
            [book-api.db :as db]
            [cheshire.core :as json]
            [clojure.string :as str]
            [clojure.test :refer [deftest is testing use-fixtures]]
            [ring.mock.request :as mock])
  (:import [java.io File]))

(def ^:dynamic *app* nil)

(defn- app-request
  "Send a ring-mock request through the freshly-built app."
  [request]
  (*app* request))

(defn- parse-body
  "Parse a JSON response body into keyword-keyed data (nil when empty)."
  [response]
  (let [b (:body response)]
    (when (and b (seq (str/trim (str b))))
      (json/parse-string (str b) true))))

(defn- json-request
  "POST/PUT request with a JSON body."
  [method uri data]
  (-> (mock/request method uri)
      (mock/content-type "application/json")
      (mock/body (json/generate-string data))))

(defn- create-book!
  "POST a book and return its id (asserts the request succeeded)."
  ([title author] (create-book! title author nil nil))
  ([title author year isbn]
   (let [r (app-request (json-request :post "/books"
                                      {:title title :author author
                                       :year year :isbn isbn}))]
     (is (= 201 (:status r)) (str "create failed: " (:body r)))
     (some-> r parse-body :id))))

(defn with-fresh-db [f]
  (let [file (File/createTempFile "books-test" ".db")]
    (try
      (let [spec (db/db-spec (.getAbsolutePath file))]
        (db/init-db! spec)
        (binding [*app* (core/app spec)]
          (f)))
      (finally
        (.delete file)))))

(use-fixtures :each with-fresh-db)

(deftest health-check
  (testing "GET /health returns 200 with a JSON ok payload"
    (let [r (app-request (mock/request :get "/health"))]
      (is (= 200 (:status r)))
      (is (some-> (get-in r [:headers "Content-Type"]) (clojure.string/includes? "application/json")))
      (is (= {:status "ok"} (parse-body r))))))

(deftest create-book
  (testing "POST /books creates a book and returns 201 + Location"
    (let [r (app-request (json-request :post "/books"
                                       {:title "The Hobbit"
                                        :author "J.R.R. Tolkien"
                                        :year 1937
                                        :isbn "978-0261103283"}))]
      (is (= 201 (:status r)))
      (is (= "/books/1" (get-in r [:headers "Location"])))
      (is (= {:id 1 :title "The Hobbit" :author "J.R.R. Tolkien"
              :year 1937 :isbn "978-0261103283"}
             (parse-body r)))
      (testing "the book is retrievable by id"
        (let [g (app-request (mock/request :get "/books/1"))]
          (is (= 200 (:status g)))
          (is (= "The Hobbit" (get-in (parse-body g) [:title]))))))))

(deftest create-book-validation
  (testing "missing title is rejected with 400"
    (let [r (app-request (json-request :post "/books" {:author "Ursula K. Le Guin"}))]
      (is (= 400 (:status r)))
      (is (re-find #"title" (:error (parse-body r))))))
  (testing "missing author is rejected with 400"
    (let [r (app-request (json-request :post "/books" {:title "Solaris"}))]
      (is (= 400 (:status r)))
      (is (re-find #"author" (:error (parse-body r))))))
  (testing "blank title is rejected with 400"
    (let [r (app-request (json-request :post "/books" {:title "   " :author "Stanislaw Lem"}))]
      (is (= 400 (:status r)))))
  (testing "non-integer year is rejected with 400"
    (let [r (app-request (json-request :post "/books"
                                       {:title "Dune" :author "Frank Herbert" :year "nineteen-sixty-five"}))]
      (is (= 400 (:status r)))
      (is (re-find #"year" (:error (parse-body r))))))
  (testing "non-object JSON body is rejected with 400"
    (let [r (app-request (json-request :post "/books" [1 2 3]))]
      (is (= 400 (:status r)))))
  (testing "malformed JSON is rejected with 400"
    (let [r (app-request (-> (mock/request :post "/books")
                             (mock/content-type "application/json")
                             (mock/body "{not valid json")))]
      (is (= 400 (:status r)))
      (is (some-> (parse-body r) :error string?))))
  (testing "rejected books are not stored"
    (is (= [] (parse-body (app-request (mock/request :get "/books")))))))

(deftest list-books-and-author-filter
  (create-book! "The Hobbit" "J.R.R. Tolkien" 1937 "978-0261103283")
  (create-book! "The Lord of the Rings" "J.R.R. Tolkien" 1954 nil)
  (create-book! "Neuromancer" "William Gibson" 1984 nil)
  (testing "GET /books lists all books ordered by id"
    (let [r (app-request (mock/request :get "/books"))]
      (is (= 200 (:status r)))
      (is (= ["The Hobbit" "The Lord of the Rings" "Neuromancer"]
             (map :title (parse-body r))))))
  (testing "?author= filters case-insensitively by substring"
    (let [r (app-request (mock/request :get "/books?author=tolkien"))]
      (is (= 200 (:status r)))
      (is (= ["The Hobbit" "The Lord of the Rings"]
             (map :title (parse-body r))))))
  (testing "?author= with no matches returns an empty list"
    (let [r (app-request (mock/request :get "/books?author=nobody"))]
      (is (= 200 (:status r)))
      (is (= [] (parse-body r)))))
  (testing "LIKE wildcards in the filter are matched literally"
    (let [r (app-request (mock/request :get "/books?author=%25"))]
      (is (= 200 (:status r)))
      (is (= [] (parse-body r))))))

(deftest get-book-by-id
  (let [id (create-book! "Solaris" "Stanislaw Lem" 1961 nil)]
    (testing "known id returns the book"
      (let [r (app-request (mock/request :get (str "/books/" id)))]
        (is (= 200 (:status r)))
        (is (= {:id id :title "Solaris" :author "Stanislaw Lem"
                :year 1961 :isbn nil}
               (parse-body r)))))
    (testing "unknown id returns a JSON 404"
      (let [r (app-request (mock/request :get "/books/9999"))]
        (is (= 404 (:status r)))
        (is (= "Book not found" (:error (parse-body r))))))
    (testing "non-numeric id returns a JSON 400"
      (let [r (app-request (mock/request :get "/books/abc"))]
        (is (= 400 (:status r)))
        (is (string? (:error (parse-body r))))))))

(deftest update-book
  (let [id (create-book! "The Left Hand of Darkness" "Ursula K. Le Guin" 1969 "978-0441478125")]
    (testing "PUT replaces the book (omitted fields become null)"
      (let [r (app-request (json-request :put (str "/books/" id)
                                         {:title "The Dispossessed"
                                          :author "Ursula K. Le Guin"}))]
        (is (= 200 (:status r)))
        (is (= {:id id :title "The Dispossessed" :author "Ursula K. Le Guin"
                :year nil :isbn nil}
               (parse-body r)))))
    (testing "updated book is reflected in GET"
      (let [g (app-request (mock/request :get (str "/books/" id)))]
        (is (= "The Dispossessed" (get-in (parse-body g) [:title])))))
    (testing "PUT with an invalid body returns 400 and leaves the book unchanged"
      (let [r (app-request (json-request :put (str "/books/" id) {:title ""}))]
        (is (= 400 (:status r)))
        (is (= "The Dispossessed"
               (get-in (parse-body (app-request (mock/request :get (str "/books/" id))))
                       [:title])))))
    (testing "PUT to an unknown id returns 404"
      (let [r (app-request (json-request :put "/books/9999"
                                         {:title "X" :author "Y"}))]
        (is (= 404 (:status r)))))
    (testing "PUT with a non-numeric id returns 400"
      (let [r (app-request (json-request :put "/books/abc" {:title "X" :author "Y"}))]
        (is (= 400 (:status r)))))))

(deftest delete-book
  (let [id (create-book! "Foundation" "Isaac Asimov" 1951 nil)]
    (testing "DELETE returns 204 and removes the book"
      (let [r (app-request (mock/request :delete (str "/books/" id)))]
        (is (= 204 (:status r)))
        (is (= 404 (:status (app-request (mock/request :get (str "/books/" id))))))))
    (testing "deleting again returns 404"
      (let [r (app-request (mock/request :delete (str "/books/" id)))]
        (is (= 404 (:status r)))
        (is (= "Book not found" (:error (parse-body r))))))
    (testing "DELETE with a non-numeric id returns 400"
      (let [r (app-request (mock/request :delete "/books/xyz"))]
        (is (= 400 (:status r)))))))

(deftest unknown-routes-return-json-404
  (testing "unmatched paths get a JSON 404"
    (let [r (app-request (mock/request :get "/nope"))]
      (is (= 404 (:status r)))
      (is (= "Not found" (:error (parse-body r))))))
  (testing "unmatched methods on known paths get a JSON 404"
    (let [r (app-request (mock/request :patch "/books/1"))]
      (is (= 404 (:status r))))))