(ns book-api.handlers-test
  "Integration tests: drive the full Ring app (middleware + routes + handlers)
   with ring-mock requests against a fresh temporary SQLite database per test."
  (:require [book-api.core :as core]
            [book-api.db :as db]
            [cheshire.core :as json]
            [clojure.java.io :as io]
            [clojure.string :as str]
            [clojure.test :as t]
            [ring.mock.request :as mock]))

(defn- fresh-db-path []
  (let [f (java.io.File/createTempFile "book-api-test" ".db")]
    (.deleteOnExit f)
    (.getAbsolutePath f)))

(defmacro with-test-db
  "Run body with a fresh temporary SQLite database; binds db-sym to the jdbc
   spec and handler-sym to the full Ring app over it."
  [[db-sym handler-sym] & body]
  `(let [path# (fresh-db-path)]
     (try
       (let [db# (db/make-db path#)]
         (db/init-db! db#)
         (let [~db-sym db#
               ~handler-sym (core/app-handler db#)]
           ~@body))
       (finally
         (io/delete-file path# true)))))

(defn- parse-body
  "Decode a JSON response body (keyword keys)."
  [response]
  (json/parse-string (:body response) true))

(defn- json-request
  "ring-mock request carrying a JSON body."
  [method uri body-str]
  (-> (mock/request method uri)
      (mock/header "content-type" "application/json")
      (mock/body body-str)))

(defn- post-book
  "POST a book (Clojure map) to /books and return the response."
  [handler book]
  (handler (json-request :post "/books" (json/generate-string book))))

(t/deftest health-endpoint-returns-ok
  (with-test-db [_db handler]
    (let [response (handler (mock/request :get "/health"))]
      (t/is (= 200 (:status response)))
      (t/is (re-find #"application/json" (get-in response [:headers "Content-Type"])))
      (t/is (= {:status "ok"} (parse-body response))))))

(t/deftest post-creates-book-and-get-fetches-it
  (with-test-db [_db handler]
    (let [created (post-book handler {:title "The Hobbit"
                                      :author "J. R. R. Tolkien"
                                      :year 1937
                                      :isbn "978-0261102217"})]
      (t/is (= 201 (:status created)))
      (t/is (= "/books/1" (get-in created [:headers "Location"])))
      (let [body (parse-body created)]
        (t/is (= 1 (:id body)))
        (t/is (= "The Hobbit" (:title body)))
        (t/is (= "J. R. R. Tolkien" (:author body)))
        (t/is (= 1937 (:year body)))
        (t/is (= "978-0261102217" (:isbn body))))

      (let [fetched (handler (mock/request :get "/books/1"))]
        (t/is (= 200 (:status fetched)))
        (t/is (= (parse-body created) (parse-body fetched))))

      ;; ids increment across creates
      (let [second (post-book handler {:title "Frankenstein" :author "Mary Shelley"})]
        (t/is (= 201 (:status second)))
        (t/is (= 2 (:id (parse-body second))))))))

(t/deftest post-validates-input
  (with-test-db [_db handler]
    (let [missing-title (post-book handler {:author "Nobody"})]
      (t/is (= 400 (:status missing-title)))
      (t/is (= "title is required" (:error (parse-body missing-title)))))

    (let [missing-author (post-book handler {:title "Some Book"})]
      (t/is (= 400 (:status missing-author)))
      (t/is (= "author is required" (:error (parse-body missing-author)))))

    (let [blank-title (post-book handler {:title "   " :author "Nobody"})]
      (t/is (= 400 (:status blank-title)))
      (t/is (= "title is required" (:error (parse-body blank-title)))))

    (let [bad-year (post-book handler {:title "T" :author "A" :year "1999"})]
      (t/is (= 400 (:status bad-year)))
      (t/is (= "year must be an integer" (:error (parse-body bad-year)))))

    (let [malformed (handler (json-request :post "/books" "{not json"))]
      (t/is (= 400 (:status malformed)))
      (t/is (= "body must be a JSON object" (:error (parse-body malformed)))))

    (let [non-object (handler (json-request :post "/books" "[1,2,3]"))]
      (t/is (= 400 (:status non-object)))
      (t/is (= "body must be a JSON object" (:error (parse-body non-object)))))

    (let [empty (handler (json-request :post "/books" ""))]
      (t/is (= 400 (:status empty)))
      (t/is (= "request body is required" (:error (parse-body empty)))))

    ;; optional fields may be omitted entirely
    (let [minimal (post-book handler {:title "Mini" :author "Minna"})]
      (t/is (= 201 (:status minimal)))
      (let [body (parse-body minimal)]
        (t/is (nil? (:year body)))
        (t/is (nil? (:isbn body)))))))

(t/deftest get-lists-and-filters-by-author
  (with-test-db [_db handler]
    (doseq [book [{:title "The Hobbit" :author "J. R. R. Tolkien" :year 1937}
                  {:title "Nineteen Eighty-Four" :author "George Orwell" :year 1949}
                  {:title "A Wizard of Earthsea" :author "Ursula K. Le Guin" :year 1968}]]
      (post-book handler book))

    (let [all (handler (mock/request :get "/books"))]
      (t/is (= 200 (:status all)))
      (t/is (= 3 (count (parse-body all)))))

    ;; filter is a case-insensitive substring match
    (let [filtered (handler (mock/request :get "/books?author=tolkien"))]
      (t/is (= 200 (:status filtered)))
      (t/is (= 1 (count (parse-body filtered))))
      (t/is (= "J. R. R. Tolkien" (:author (first (parse-body filtered))))))

    (let [partial (handler (mock/request :get "/books?author=orwell"))]
      (t/is (= 1 (count (parse-body partial))))
      (t/is (= "George Orwell" (:author (first (parse-body partial))))))

    (let [none (handler (mock/request :get "/books?author=nobody"))]
      (t/is (= 200 (:status none)))
      (t/is (= 0 (count (parse-body none)))))))

(t/deftest author-filter-escapes-like-wildcards
  (with-test-db [_db handler]
    (post-book handler {:title "One" :author "aXa"})
    (post-book handler {:title "Two" :author "a_a"})
    ;; "_" is a LIKE wildcard; it must be matched literally
    (let [filtered (handler (mock/request :get "/books?author=a_a"))]
      (t/is (= 1 (count (parse-body filtered))))
      (t/is (= "a_a" (:author (first (parse-body filtered))))))))

(t/deftest get-book-by-id
  (with-test-db [_db handler]
    (post-book handler {:title "The Hobbit" :author "J. R. R. Tolkien"})

    (let [found (handler (mock/request :get "/books/1"))]
      (t/is (= 200 (:status found)))
      (t/is (= "The Hobbit" (:title (parse-body found)))))

    (let [missing (handler (mock/request :get "/books/999"))]
      (t/is (= 404 (:status missing)))
      (t/is (= "book not found" (:error (parse-body missing)))))

    (let [bad-id (handler (mock/request :get "/books/abc"))]
      (t/is (= 400 (:status bad-id)))
      (t/is (= "invalid book id" (:error (parse-body bad-id)))))

    (let [zero (handler (mock/request :get "/books/0"))]
      (t/is (= 400 (:status zero))))))

(t/deftest put-replaces-book
  (with-test-db [_db handler]
    (post-book handler {:title "Old Title" :author "Old Author"
                        :year 2000 :isbn "XXX"})

    ;; PUT is a full replacement: omitted optional fields become null
    (let [updated (handler (json-request :put "/books/1"
                                         (json/generate-string
                                          {:title "New Title"
                                           :author "New Author"})))]
      (t/is (= 200 (:status updated)))
      (let [body (parse-body updated)]
        (t/is (= "New Title" (:title body)))
        (t/is (= "New Author" (:author body)))
        (t/is (nil? (:year body)))
        (t/is (nil? (:isbn body))))
      (let [reread (handler (mock/request :get "/books/1"))]
        (t/is (= "New Title" (:title (parse-body reread))))))

    (let [missing (handler (json-request :put "/books/999"
                                         (json/generate-string {:title "T" :author "A"})))]
      (t/is (= 404 (:status missing)))
      (t/is (= "book not found" (:error (parse-body missing)))))

    (let [invalid (handler (json-request :put "/books/1"
                                         (json/generate-string {:author "Only Author"})))]
      (t/is (= 400 (:status invalid))))

    (let [bad-id (handler (json-request :put "/books/nope"
                                        (json/generate-string {:title "T" :author "A"})))]
      (t/is (= 400 (:status bad-id))))))

(t/deftest delete-removes-book
  (with-test-db [_db handler]
    (post-book handler {:title "Doomed" :author "Nobody"})
    (post-book handler {:title "Survivor" :author "Someone"})

    (let [deleted (handler (mock/request :delete "/books/1"))]
      (t/is (= 204 (:status deleted)))
      ;; Compojure normalizes response maps, so an empty 204 body arrives as
      ;; "" rather than nil; either way there must be no meaningful content.
      (t/is (str/blank? (str (:body deleted)))))

    (let [gone (handler (mock/request :get "/books/1"))]
      (t/is (= 404 (:status gone))))

    (let [again (handler (mock/request :delete "/books/1"))]
      (t/is (= 404 (:status again))))

    (let [remaining (handler (mock/request :get "/books"))]
      (t/is (= 1 (count (parse-body remaining)))))))

(t/deftest unknown-routes-return-json-404
  (with-test-db [_db handler]
    (doseq [request [(mock/request :get "/nope")
                     (mock/request :get "/books/1/extra")
                     (json-request :post "/nope"
                                   (json/generate-string {:title "T" :author "A"}))
                     (mock/request :delete "/nope")]]
      (let [response (handler request)]
        (t/is (= 404 (:status response)))
        (t/is (= "not found" (:error (parse-body response))))))))