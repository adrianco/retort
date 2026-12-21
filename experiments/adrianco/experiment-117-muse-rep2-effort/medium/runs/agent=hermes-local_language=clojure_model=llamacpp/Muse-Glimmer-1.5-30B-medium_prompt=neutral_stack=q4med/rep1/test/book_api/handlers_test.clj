(ns book-api.handlers-test
  (:require [clojure.test :refer [deftest is testing use-fixtures]]
            [cheshire.core :as json]
            [ring.mock.request :as mock]
            [book-api.core :as core]
            [book-api.db :as db]))

(def ^:dynamic *app* nil)

(defn with-fresh-app [f]
  (let [file (java.io.File/createTempFile "books-test-" ".db")
        spec (db/init! (db/make-spec (.getAbsolutePath file)))]
    (try
      (binding [*app* (core/app spec)] (f))
      (finally (.delete file)))))

(use-fixtures :each with-fresh-app)

(defn call [method uri & [opts]]
  (let [req (reduce (fn [r [k v]] (mock/header r k v))
                    (mock/header (mock/request method uri) "Content-Type" "application/json")
                    (get opts :headers {}))
        req (if-let [b (:body opts)]
              (mock/body req b)
              req)]
    (*app* req)))

(defn body-json [resp] (json/parse-string (:body resp) true))
(defn json-body [m] (json/generate-string m))

(deftest health-returns-ok
  (let [resp (call :get "/health")]
    (is (= 200 (:status resp)))
    (is (= {:status "ok"} (body-json resp)))))

(deftest create-and-get-book
  (let [resp (call :post "/books" {:body (json-body {:title "Dune" :author "Frank Herbert" :year 1965 :isbn "9780441172719"})})]
    (is (= 201 (:status resp)))
    (is (= "/books/1" (get-in resp [:headers "Location"])))
    (let [created (body-json resp)]
      (is (= 1 (:id created)))
      (is (= "Dune" (:title created)))
      (is (= "Frank Herbert" (:author created)))
      (is (= 1965 (:year created))))
    (let [fetched (call :get "/books/1")]
      (is (= 200 (:status fetched)))
      (is (= "Dune" (:title (body-json fetched)))))))

(deftest validation-requires-title-and-author
  (testing "missing title"
    (let [resp (call :post "/books" {:body (json-body {:author "Someone"})})]
      (is (= 400 (:status resp)))
      (is (some? (:error (body-json resp))))))
  (testing "blank author"
    (let [resp (call :post "/books" {:body (json-body {:title "T" :author "  "})})]
      (is (= 400 (:status resp)))))
  (testing "non-integer year"
    (let [resp (call :post "/books" {:body (json-body {:title "T" :author "A" :year "nineteen"})})]
      (is (= 400 (:status resp)))))
  (testing "malformed JSON"
    (let [resp (call :post "/books" {:body "{not json"})]
      (is (= 400 (:status resp)))))
  (testing "no body"
    (let [resp (call :post "/books")]
      (is (= 400 (:status resp))))))

(deftest list-and-author-filter
  (call :post "/books" {:body (json-body {:title "Dune" :author "Frank Herbert"})})
  (call :post "/books" {:body (json-body {:title "Emma" :author "Jane Austen"})})
  (call :post "/books" {:body (json-body {:title "Dune Messiah" :author "Frank Herbert"})})
  (is (= 3 (count (body-json (call :get "/books")))))
  (let [filtered (body-json (call :get "/books?author=Herbert"))]
    (is (= 2 (count filtered)))
    (is (every? #(= "Frank Herbert" (:author %)) filtered)))
  (is (= 0 (count (body-json (call :get "/books?author=Nobody"))))))

(deftest update-book
  (call :post "/books" {:body (json-body {:title "Old" :author "A" :year 2000})})
  (let [resp (call :put "/books/1" {:body (json-body {:title "New" :author "B" :year 2001 :isbn "X"})})]
    (is (= 200 (:status resp)))
    (is (= "New" (:title (body-json resp))))
    (is (= 2001 (:year (body-json resp)))))
  (is (= 404 (:status (call :put "/books/999" {:body (json-body {:title "T" :author "A"})}))))
  (testing "update with invalid body"
    (is (= 400 (:status (call :put "/books/1" {:body (json-body {:author "B"})}))))))

(deftest delete-book-and-404s
  (call :post "/books" {:body (json-body {:title "T" :author "A"})})
  (let [resp (call :delete "/books/1")]
    (is (= 204 (:status resp)))
    (is (clojure.string/blank? (str (:body resp)))))
  (is (= 404 (:status (call :get "/books/1"))))
  (is (= 404 (:status (call :delete "/books/1"))))
  (is (= 404 (:status (call :get "/books/999"))))
  (is (= 404 (:status (call :get "/nope")))))
