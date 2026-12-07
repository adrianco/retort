(ns books.api-test
  (:require [clojure.test :refer [deftest is testing use-fixtures]]
            [books.db :as db]
            [books.handler :as handler]
            [cheshire.core :as json]
            [ring.mock.request :as mock]))

(def ^:dynamic *app* nil)

(defn- with-app [f]
  (let [file (java.io.File/createTempFile "books-test" ".db")]
    (try
      (binding [*app* (handler/app (db/datasource (.getAbsolutePath file)))]
        (f))
      (finally (.delete file)))))

(use-fixtures :each with-app)

(defn- call [method uri & [body]]
  (let [req (cond-> (mock/request method uri)
              body (-> (mock/content-type "application/json")
                       (mock/body (json/generate-string body))))
        resp (*app* req)]
    (update resp :body #(when (and % (not= "" %)) (json/parse-string %)))))

(def sample {"title" "Dune" "author" "Frank Herbert" "year" 1965 "isbn" "9780441013593"})

(deftest health-test
  (let [r (call :get "/health")]
    (is (= 200 (:status r)))
    (is (= {"status" "ok"} (:body r)))))

(deftest crud-lifecycle-test
  (testing "create"
    (let [r (call :post "/books" sample)
          id (get-in r [:body "id"])]
      (is (= 201 (:status r)))
      (is (= "Dune" (get-in r [:body "title"])))
      (testing "get by id"
        (let [g (call :get (str "/books/" id))]
          (is (= 200 (:status g)))
          (is (= "Frank Herbert" (get-in g [:body "author"])))))
      (testing "update"
        (let [u (call :put (str "/books/" id)
                      {"title" "Dune Messiah" "author" "Frank Herbert" "year" 1969})]
          (is (= 200 (:status u)))
          (is (= "Dune Messiah" (get-in u [:body "title"])))
          (is (nil? (get-in u [:body "isbn"])))))
      (testing "delete"
        (is (= 204 (:status (call :delete (str "/books/" id)))))
        (is (= 404 (:status (call :get (str "/books/" id)))))))))

(deftest list-and-author-filter-test
  (call :post "/books" sample)
  (call :post "/books" {"title" "Emma" "author" "Jane Austen"})
  (is (= 2 (count (:body (call :get "/books")))))
  (let [r (call :get "/books?author=Jane%20Austen")]
    (is (= 200 (:status r)))
    (is (= ["Emma"] (map #(get % "title") (:body r))))))

(deftest validation-test
  (testing "missing title and author are rejected"
    (let [r (call :post "/books" {"year" 2000})]
      (is (= 400 (:status r)))
      (is (contains? (get-in r [:body "details"]) "title"))
      (is (contains? (get-in r [:body "details"]) "author"))))
  (testing "blank title rejected"
    (is (= 400 (:status (call :post "/books" {"title" "  " "author" "A"})))))
  (testing "bad year rejected"
    (is (= 400 (:status (call :post "/books" {"title" "T" "author" "A" "year" "abc"})))))
  (testing "malformed JSON rejected"
    (let [r (*app* (-> (mock/request :post "/books")
                       (mock/content-type "application/json")
                       (mock/body "{not json")))]
      (is (= 400 (:status r))))))

(deftest not-found-test
  (is (= 404 (:status (call :get "/books/999"))))
  (is (= 404 (:status (call :get "/books/abc"))))
  (is (= 404 (:status (call :put "/books/999" sample))))
  (is (= 404 (:status (call :delete "/books/999"))))
  (is (= 404 (:status (call :get "/nope")))))
