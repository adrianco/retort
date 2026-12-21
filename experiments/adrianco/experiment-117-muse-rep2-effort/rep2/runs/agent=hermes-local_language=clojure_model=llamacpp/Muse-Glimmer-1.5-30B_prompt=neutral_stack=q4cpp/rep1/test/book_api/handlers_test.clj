(ns book-api.handlers-test
  (:require [clojure.test :refer [deftest is testing use-fixtures]]
            [cheshire.core :as json]
            [ring.mock.request :as mock]
            [book-api.handlers :as handlers]))

(defn- fresh-handler []
  (let [f (java.io.File/createTempFile "books-test-" ".db")]
    (.delete f)
    (handlers/app (.getAbsolutePath f))))

(defn- parse-body [resp]
  (when (and (:body resp) (not (clojure.string/blank? (str (:body resp)))))
    (json/parse-string (str (:body resp)) true)))

(defn- json-request [method uri body]
  (-> (mock/request method uri)
      (mock/content-type "application/json")
      (mock/body (json/generate-string body))))

(use-fixtures :each (fn [f] (f)))

(deftest health-test
  (let [resp ((fresh-handler) (mock/request :get "/health"))]
    (is (= 200 (:status resp)))
    (is (= "ok" (get (parse-body resp) :status)))))

(deftest create-and-get-test
  (let [h (fresh-handler)
        resp (h (json-request :post "/books" {:title "Dune" :author "Frank Herbert" :year 1965 :isbn "9780441172719"}))]
    (is (= 201 (:status resp)))
    (is (clojure.string/includes? (get-in resp [:headers "Location"]) "/books/"))
    (let [book (parse-body resp)
          id (:id book)]
      (is (= "Dune" (:title book)))
      (is (= "Frank Herbert" (:author book)))
      (is (= 1965 (:year book)))
      (testing "get by id"
        (let [got (parse-body (h (mock/request :get (str "/books/" id))))]
          (is (= id (:id got)) (= "Dune" (:title got))))))))

(deftest validation-test
  (let [h (fresh-handler)]
    (is (= 400 (:status (h (json-request :post "/books" {:author "No Title"})))))
    (is (= 400 (:status (h (json-request :post "/books" {:title "No Author"})))))
    (is (= 400 (:status (h (json-request :post "/books" {:title "  " :author "X"})))))
    (is (= 400 (:status (h (json-request :post "/books" {:title "T" :author "A" :year "nineteen"})))))
    (testing "malformed JSON"
      (let [resp (h (-> (mock/request :post "/books")
                        (mock/content-type "application/json")
                        (mock/body "{not json}")))]
        (is (= 400 (:status resp)))))))

(deftest list-and-filter-test
  (let [h (fresh-handler)]
    (h (json-request :post "/books" {:title "Dune" :author "Frank Herbert" :year 1965}))
    (h (json-request :post "/books" {:title "Neuromancer" :author "William Gibson" :year 1984}))
    (is (= 2 (count (parse-body (h (mock/request :get "/books"))))))
    (let [filtered (parse-body (h (mock/request :get "/books?author=frank")))]
      (is (= 1 (count filtered)))
      (is (= "Dune" (:title (first filtered)))))))

(deftest update-and-delete-test
  (let [h (fresh-handler)
        id (:id (parse-body (h (json-request :post "/books" {:title "Old" :author "Author" :year 2000}))))]
    (testing "update"
      (let [resp (h (json-request :put (str "/books/" id) {:title "New" :author "Author" :year 2001 :isbn "123"}))]
        (is (= 200 (:status resp)))
        (is (= "New" (:title (parse-body resp))))))
    (testing "update missing -> 404"
      (is (= 404 (:status (h (json-request :put "/books/9999" {:title "X" :author "Y"}))))))
    (testing "delete then get -> 404"
      (is (= 204 (:status (h (mock/request :delete (str "/books/" id))))))
      (is (= 404 (:status (h (mock/request :get (str "/books/" id))))))
      (is (= 404 (:status (h (mock/request :delete (str "/books/" id)))))))))

(deftest not-found-test
  (let [h (fresh-handler)]
    (is (= 404 (:status (h (mock/request :get "/books/42")))))
    (is (= 404 (:status (h (mock/request :get "/nope")))))))
