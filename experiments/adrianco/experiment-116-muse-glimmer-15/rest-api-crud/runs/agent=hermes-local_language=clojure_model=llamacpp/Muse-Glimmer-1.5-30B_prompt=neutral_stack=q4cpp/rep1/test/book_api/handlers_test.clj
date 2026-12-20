(ns book-api.handlers-test
  (:require [clojure.test :refer [deftest is testing use-fixtures]]
            [cheshire.core :as json]
            [ring.mock.request :as mock]
            [book-api.core :as core]
            [book-api.db :as db]))

(defn- fresh-handler []
  (let [f (java.io.File/createTempFile "books-test" ".db")]
    (.delete f)
    (core/make-handler (db/init-db! (db/db-spec (.getAbsolutePath f))))))

(def ^:dynamic *handler* nil)
(defn handler-fixture [f]
  (binding [*handler* (fresh-handler)] (f)))

(use-fixtures :each handler-fixture)

(defn- parse [resp] (json/parse-string (:body resp) true))
(defn- req [method uri & [body]]
  (let [r (mock/request method uri)]
    (if body
      (mock/content-type (mock/body r (json/generate-string body)) "application/json")
      r)))

(deftest health-test
  (let [resp (*handler* (mock/request :get "/health"))]
    (is (= 200 (:status resp)))
    (is (= {:status "ok"} (parse resp)))))

(deftest create-and-get-test
  (let [resp (*handler* (req :post "/books" {:title "Dune" :author "Frank Herbert" :year 1965 :isbn "9780441172719"}))]
    (is (= 201 (:status resp)))
    (is (= "/books/1" (get-in resp [:headers "Location"])))
    (let [book (parse resp)]
      (is (= "Dune" (:title book))) (is (= "Frank Herbert" (:author book)))
      (is (= 1965 (:year book))) (is (= 1 (:id book))))
    (let [got (*handler* (mock/request :get "/books/1"))]
      (is (= 200 (:status got))) (is (= "Dune" (:title (parse got)))))))

(deftest list-and-author-filter-test
  (*handler* (req :post "/books" {:title "Dune" :author "Frank Herbert" :year 1965}))
  (*handler* (req :post "/books" {:title "Neuromancer" :author "William Gibson" :year 1984}))
  (let [all (parse (*handler* (mock/request :get "/books")))]
    (is (= 2 (count all))))
  (let [filtered (parse (*handler* (mock/request :get "/books?author=gibson")))]
    (is (= 1 (count filtered))) (is (= "Neuromancer" (:title (first filtered))))))

(deftest validation-test
  (is (= 400 (:status (*handler* (req :post "/books" {:author "X"})))))
  (is (= 400 (:status (*handler* (req :post "/books" {:title "T"})))))
  (is (= 400 (:status (*handler* (req :post "/books" {:title "  " :author "A"})))))
  (is (= 400 (:status (*handler* (req :post "/books" {:title "T" :author "A" :year "nineteen"})))))
  (let [resp (*handler* (mock/content-type (mock/body (mock/request :post "/books") "{bad json") "application/json"))]
    (is (= 400 (:status resp)))))

(deftest update-and-delete-test
  (*handler* (req :post "/books" {:title "Old" :author "A" :year 2000 :isbn "111"}))
  (let [resp (*handler* (req :put "/books/1" {:title "New" :author "B" :year 2001 :isbn "222"}))]
    (is (= 200 (:status resp))) (is (= "New" (:title (parse resp)))))
  (is (= 400 (:status (*handler* (req :put "/books/1" {:author "B"})))))
  (is (= 404 (:status (*handler* (req :put "/books/99" {:title "X" :author "Y"})))))
  (let [resp (*handler* (mock/request :delete "/books/1"))]
    (is (= 204 (:status resp))) (is (clojure.string/blank? (:body resp))))
  (is (= 404 (:status (*handler* (mock/request :get "/books/1")))))
  (is (= 404 (:status (*handler* (mock/request :delete "/books/1"))))))

(deftest not-found-test
  (is (= 404 (:status (*handler* (mock/request :get "/books/42")))))
  (is (= 404 (:status (*handler* (mock/request :get "/nope")))))
  (is (contains? (parse (*handler* (mock/request :get "/books/42"))) :error)))
