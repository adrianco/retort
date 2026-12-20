(ns books-test
  (:require [books :as books]
            [clojure.data.json :as json]
            [clojure.string :as str]
            [clojure.test :refer :all]))

(def ^:dynamic *app* nil)

(use-fixtures :each
  (fn [test]
    (let [file (java.io.File/createTempFile "books" ".db")]
      (try
        (binding [*app* (books/app (books/database (.getPath file)))]
          (test))
        (finally (.delete file))))))

(defn request [method path & [data]]
  (let [[uri query] (str/split path #"\?" 2)
        {:keys [status body]}
        (*app* {:request-method method :uri uri :query-string query
                :headers {"content-type" "application/json"}
                :body (java.io.StringReader. (if (string? data) data (json/write-str data)))})]
    [status (json/read-str body :key-fn keyword)]))

(def book {:title "Kindred" :author "Octavia Butler" :year 1979 :isbn "0123"})

(deftest health
  (is (= [200 {:status "ok"}] (request :get "/health"))))

(deftest lifecycle
  (let [created (assoc book :id 1)
        updated (assoc created :year 1980)]
    (is (= [201 created] (request :post "/books" book)))
    (is (= [200 created] (request :get "/books/1")))
    (is (= [200 updated] (request :put "/books/1" updated)))
    (is (= [200 updated] (request :delete "/books/1")))
    (is (= 404 (first (request :get "/books/1"))))
    (is (= 404 (first (request :put "/books/1" book))))
    (is (= 404 (first (request :delete "/books/1"))))))

(deftest filtering
  (request :post "/books" book)
  (is (= 201 (first (request :post "/books" {:title "Emma" :author "Jane Austen"}))))
  (is (= 2 (count (second (request :get "/books")))))
  (is (= [200 [(assoc book :id 1)]] (request :get "/books?author=Octavia%20Butler"))))

(deftest validation
  (doseq [data ["{" {:title "A"} {:author "B"} (assoc book :title "  ")
                (assoc book :author 5) (assoc book :year false)]]
    (is (= 400 (first (request :post "/books" data)))))
  (is (= [200 []] (request :get "/books"))))

(defn -main [& _]
  (when-not (successful? (run-tests 'books-test)) (System/exit 1)))
