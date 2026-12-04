(ns books.api-test
  (:require [books.app :as app]
            [books.db :as db]
            [cheshire.core :as json]
            [clojure.test :refer [deftest is testing use-fixtures]]
            [ring.mock.request :as mock])
  (:import (java.io File)))

(def ^:dynamic *app* nil)

(defn- fresh-app
  "Gives each test its own SQLite file so tests are isolated."
  [f]
  (let [file (File/createTempFile "books-test" ".db")]
    (.deleteOnExit file)
    (let [ds (db/datasource (.getAbsolutePath file))]
      (db/init! ds)
      (binding [*app* (app/make-app ds)]
        (f)))))

(use-fixtures :each fresh-app)

(defn- call [method uri & [body]]
  (let [req (cond-> (mock/request method uri)
              (some? body) (mock/body (json/generate-string body)))
        resp (*app* req)]
    (cond-> resp
      (seq (:body resp)) (update :body json/parse-string true))))

(def ^:private dune {:title "Dune" :author "Frank Herbert" :year 1965 :isbn "9780441013593"})
(def ^:private neuromancer {:title "Neuromancer" :author "William Gibson" :year 1984})

(deftest health-check
  (let [resp (call :get "/health")]
    (is (= 200 (:status resp)))
    (is (= {:status "ok"} (:body resp)))))

(deftest create-get-and-list-books
  (testing "POST creates a book and returns it with an id"
    (let [resp (call :post "/books" dune)]
      (is (= 201 (:status resp)))
      (is (pos-int? (get-in resp [:body :id])))
      (is (= "Dune" (get-in resp [:body :title])))
      (is (= 1965 (get-in resp [:body :year])))))

  (let [id (get-in (call :post "/books" dune) [:body :id])]
    (testing "GET /books/{id} returns the book"
      (let [resp (call :get (str "/books/" id))]
        (is (= 200 (:status resp)))
        (is (= "Frank Herbert" (get-in resp [:body :author])))))

    (testing "GET /books/{id} returns 404 for unknown ids"
      (is (= 404 (:status (call :get "/books/999999")))))

    (testing "GET /books lists all books"
      (call :post "/books" neuromancer)
      (let [resp (call :get "/books")]
        (is (= 200 (:status resp)))
        ;; two Dune posts (one in the first testing block, one in the let) + Neuromancer
        (is (= 3 (count (:body resp))))))

    (testing "GET /books?author= filters case-insensitively"
      (let [resp (call :get "/books?author=william%20gibson")]
        (is (= 200 (:status resp)))
        (is (= ["Neuromancer"] (map :title (:body resp))))))))

(deftest validation-rejects-missing-required-fields
  (testing "missing title"
    (let [resp (call :post "/books" {:author "Someone"})]
      (is (= 400 (:status resp)))
      (is (some #{"title is required"} (get-in resp [:body :details])))))

  (testing "blank author"
    (let [resp (call :post "/books" {:title "T" :author "   "})]
      (is (= 400 (:status resp)))
      (is (some #{"author is required"} (get-in resp [:body :details])))))

  (testing "non-integer year"
    (let [resp (call :post "/books" {:title "T" :author "A" :year "1999"})]
      (is (= 400 (:status resp)))))

  (testing "nothing was stored"
    (is (= [] (:body (call :get "/books"))))))

(deftest update-and-delete-books
  (let [id (get-in (call :post "/books" dune) [:body :id])]
    (testing "PUT replaces the book"
      (let [resp (call :put (str "/books/" id)
                       {:title "Dune Messiah" :author "Frank Herbert" :year 1969})]
        (is (= 200 (:status resp)))
        (is (= "Dune Messiah" (get-in resp [:body :title])))
        (is (nil? (get-in resp [:body :isbn])))))

    (testing "PUT validates input and returns 404 for unknown ids"
      (is (= 400 (:status (call :put (str "/books/" id) {:title ""}))))
      (is (= 404 (:status (call :put "/books/999999" dune)))))

    (testing "DELETE removes the book"
      (is (= 204 (:status (call :delete (str "/books/" id)))))
      (is (= 404 (:status (call :get (str "/books/" id)))))
      (is (= 404 (:status (call :delete (str "/books/" id))))))))

(deftest bad-input-handling
  (testing "non-numeric id yields 400"
    (is (= 400 (:status (call :get "/books/abc")))))

  (testing "malformed JSON body yields 400"
    (let [resp (*app* (-> (mock/request :post "/books")
                          (mock/body "{not json")))]
      (is (= 400 (:status resp)))))

  (testing "unknown routes return 404 JSON"
    (let [resp (call :get "/nope")]
      (is (= 404 (:status resp)))
      (is (= "not found" (get-in resp [:body :error]))))))
