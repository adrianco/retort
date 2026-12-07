(ns book-api.handlers-test
  "Integration tests: drive the full Ring app (routes, middleware,
   SQLite) through ring-mock requests and assert on status codes,
   headers and JSON bodies."
  (:require [book-api.fixtures :refer [*app* with-temp-db]]
            [cheshire.core :as json]
            [clojure.string :as str]
            [clojure.test :refer [deftest is testing use-fixtures]]
            [ring.mock.request :as mock]))

(use-fixtures :each with-temp-db)

(defn- json-req
  "Request with a JSON body and matching Content-Type header."
  ([method uri] (mock/request method uri))
  ([method uri body]
   (-> (mock/request method uri)
       (mock/header "content-type" "application/json")
       (mock/body (json/generate-string body)))))

(defn- json-body
  [response]
  (when-let [body (:body response)]
    (json/parse-string body keyword)))

(defn- post-book!
  "POST a book map and return the parsed response body."
  [book]
  (json-body (*app* (json-req :post "/books" book))))

(defn- content-type-of
  [response]
  (str (get-in response [:headers "Content-Type"])))

(deftest health-check
  (testing "GET /health returns 200 JSON ok"
    (let [res (*app* (mock/request :get "/health"))]
      (is (= 200 (:status res)))
      (is (str/includes? (content-type-of res) "application/json"))
      (is (= {:status "ok"} (json-body res))))))

(deftest create-book
  (testing "POST /books returns 201, Location and the stored book"
    (let [res (*app* (json-req :post "/books"
                               {:title "Structure and Interpretation of Computer Programs"
                                :author "Abelson and Sussman"
                                :year 1985
                                :isbn "978-0262510871"}))]
      (is (= 201 (:status res)))
      (is (str/includes? (content-type-of res) "application/json"))
      (let [book (json-body res)]
        (is (integer? (:id book)))
        (is (= (str "/books/" (:id book)) (get-in res [:headers "Location"])))
        (is (= "Structure and Interpretation of Computer Programs" (:title book)))
        (is (= "Abelson and Sussman" (:author book)))
        (is (= 1985 (:year book)))
        (is (= "978-0262510871" (:isbn book))))))
  (testing "ids increase across creates"
    (let [a (post-book! {:title "A" :author "Author One"})
          b (post-book! {:title "B" :author "Author Two"})]
      (is (= (+ 1 (:id a)) (:id b)))))
  (testing "optional year/isbn may be omitted (stored null)"
    (let [book (post-book! {:title "Only Requisites" :author "Someone"})]
      (is (nil? (:year book)))
      (is (nil? (:isbn book))))))

(deftest create-book-validation
  (testing "missing title -> 400 with JSON error"
    (let [res (*app* (json-req :post "/books" {:author "Nobody"}))]
      (is (= 400 (:status res)))
      (is (str/includes? (content-type-of res) "application/json"))
      (is (string? (:error (json-body res))))))
  (testing "missing author -> 400"
    (let [res (*app* (json-req :post "/books" {:title "Titleless"}))]
      (is (= 400 (:status res)))
      (is (string? (:error (json-body res))))))
  (testing "blank title -> 400"
    (let [res (*app* (json-req :post "/books" {:title "   " :author "X"}))]
      (is (= 400 (:status res)))))
  (testing "blank author -> 400"
    (let [res (*app* (json-req :post "/books" {:title "X" :author ""}))]
      (is (= 400 (:status res)))))
  (testing "non-integer year -> 400"
    (let [res (*app* (json-req :post "/books"
                               {:title "X" :author "Y" :year "nineteen"}))]
      (is (= 400 (:status res)))
      (is (str/includes? (:error (json-body res)) "year"))))
  (testing "malformed JSON body -> 400"
    (let [res (*app* (-> (mock/request :post "/books")
                         (mock/header "content-type" "application/json")
                         (mock/body "{not valid json")))]
      (is (= 400 (:status res)))
      (is (string? (:error (json-body res))))))
  (testing "JSON array body -> 400"
    (let [res (*app* (-> (mock/request :post "/books")
                         (mock/header "content-type" "application/json")
                         (mock/body "[1,2,3]")))]
      (is (= 400 (:status res)))))
  (testing "nothing was stored by rejected requests"
    (is (empty? (:books (json-body (*app* (mock/request :get "/books"))))))))

(deftest list-books-returns-all
  (testing "GET /books returns every book"
    (post-book! {:title "Emma" :author "Jane Austen" :year 1815})
    (post-book! {:title "Oliver Twist" :author "Charles Dickens" :year 1838})
    (let [res (*app* (mock/request :get "/books"))]
      (is (= 200 (:status res)))
      (is (str/includes? (content-type-of res) "application/json"))
      (let [books (:books (json-body res))]
        (is (= 2 (count books)))
        (is (= #{"Emma" "Oliver Twist"} (set (map :title books))))))))

(deftest list-books-empty-collection
  (testing "empty collection -> empty list, not nil"
    (let [res (*app* (mock/request :get "/books"))]
      (is (= 200 (:status res)))
      (is (= [] (:books (json-body res)))))))

(deftest list-books-author-filter
  (testing "?author= filters case-insensitively by substring"
    (post-book! {:title "Pride and Prejudice" :author "Jane Austen"})
    (post-book! {:title "Great Expectations" :author "Charles Dickens"})
    (let [res (*app* (mock/request :get "/books?author=AUSTEN"))]
      (is (= 200 (:status res)))
      (let [books (:books (json-body res))]
        (is (= 1 (count books)))
        (is (= "Jane Austen" (:author (first books))))
        (is (= "Pride and Prejudice" (:title (first books))))))
    (let [res (*app* (mock/request :get "/books?author=dickens"))]
      (is (= 1 (count (:books (json-body res))))))
    (let [res (*app* (mock/request :get "/books?author=zzz"))]
      (is (= [] (:books (json-body res)))))))

(deftest list-books-wildcard-escape
  (testing "?author= treats LIKE wildcards literally"
    (post-book! {:title "Discounts" :author "50% Off Store"})
    (post-book! {:title "Plain" :author "Regular Author"})
    (let [res (*app* (mock/request :get "/books?author=%25"))]
      (is (= 1 (count (:books (json-body res)))))
      (is (= "50% Off Store" (:author (first (:books (json-body res)))))))))

(deftest get-book
  (let [created (post-book! {:title "Dune" :author "Frank Herbert"
                             :year 1965 :isbn "978-0441013593"})]
    (testing "existing id -> 200 with the book"
      (let [res (*app* (mock/request :get (str "/books/" (:id created))))]
        (is (= 200 (:status res)))
        (is (= created (json-body res)))))
    (testing "unknown id -> 404 JSON error"
      (let [res (*app* (mock/request :get "/books/999999"))]
        (is (= 404 (:status res)))
        (is (str/includes? (content-type-of res) "application/json"))
        (is (string? (:error (json-body res))))))
    (testing "non-numeric id -> 400"
      (let [res (*app* (mock/request :get "/books/not-a-number"))]
        (is (= 400 (:status res)))
        (is (string? (:error (json-body res))))))))

(deftest update-book
  (let [created (post-book! {:title "Dune" :author "Frank Herbert"
                             :year 1965 :isbn "978-0441013593"})]
    (testing "PUT replaces the book and persists"
      (let [res (*app* (json-req :put (str "/books/" (:id created))
                                 {:title "Dune Messiah"
                                  :author "Frank Herbert"
                                  :year 1969
                                  :isbn "978-0441013585"}))]
        (is (= 200 (:status res)))
        (is (= "Dune Messiah" (:title (json-body res))))
        (is (= 1969 (:year (json-body res))))
        (is (= "Dune Messiah"
               (:title (json-body (*app*
                                    (mock/request :get
                                                  (str "/books/" (:id created))))))))))
    (testing "PUT is a full replacement: omitted fields become null"
      (let [res (*app* (json-req :put (str "/books/" (:id created))
                                 {:title "Only Title" :author "Herbert"}))]
        (is (= 200 (:status res)))
        (is (nil? (:year (json-body res))))
        (is (nil? (:isbn (json-body res))))))
    (testing "PUT with invalid payload -> 400, book unchanged"
      (let [res (*app* (json-req :put (str "/books/" (:id created))
                                 {:title "" :author "Herbert"}))]
        (is (= 400 (:status res)))
        (is (= "Only Title"
               (:title (json-body (*app*
                                    (mock/request :get
                                                  (str "/books/" (:id created))))))))))
    (testing "PUT unknown id -> 404"
      (let [res (*app* (json-req :put "/books/999999"
                                 {:title "X" :author "Y"}))]
        (is (= 404 (:status res)))
        (is (string? (:error (json-body res))))))
    (testing "PUT non-numeric id -> 400"
      (let [res (*app* (json-req :put "/books/abc" {:title "X" :author "Y"}))]
        (is (= 400 (:status res)))))))

(deftest delete-book
  (let [created (post-book! {:title "The Handmaid's Tale" :author "Atwood"})]
    (testing "DELETE removes the book and returns 204 with no body"
      (let [res (*app* (mock/request :delete (str "/books/" (:id created))))]
        (is (= 204 (:status res)))
        (is (str/blank? (str (:body res))))))
    (testing "the book is gone"
      (is (= 404 (:status (*app* (mock/request :get
                                               (str "/books/" (:id created)))))))
      (is (= [] (:books (json-body (*app* (mock/request :get "/books")))))))
    (testing "deleting again -> 404"
      (let [res (*app* (mock/request :delete (str "/books/" (:id created))))]
        (is (= 404 (:status res)))
        (is (string? (:error (json-body res))))))
    (testing "DELETE unknown id -> 404"
      (is (= 404 (:status (*app* (mock/request :delete "/books/999999")))))
    (testing "DELETE non-numeric id -> 400"
      (is (= 400 (:status (*app* (mock/request :delete "/books/xyz")))))))))

(deftest unknown-routes-return-json-404
  (testing "GET /nope -> 404 JSON"
    (let [res (*app* (mock/request :get "/nope"))]
      (is (= 404 (:status res)))
      (is (str/includes? (content-type-of res) "application/json"))
      (is (string? (:error (json-body res))))))
  (testing "POST /books/1/extra -> 404 JSON"
    (let [res (*app* (json-req :post "/books/1/extra" {:title "x"}))]
      (is (= 404 (:status res)))
      (is (string? (:error (json-body res)))))))
