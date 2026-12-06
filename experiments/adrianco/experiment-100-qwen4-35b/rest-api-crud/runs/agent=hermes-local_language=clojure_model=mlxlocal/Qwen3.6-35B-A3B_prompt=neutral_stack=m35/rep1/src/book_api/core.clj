(ns book-api.core
  (:require [ring.middleware.params :refer [wrap-params]]
            [ring.adapter.jetty :as jetty]
            [cheshire.core :as json]
            [book-api.db :as db]))

;; --- Helpers ----------------------------------------------------------------

(defn- error-response [status msg]
  {:status status :body (json/generate-string {:error msg})
   :headers {"Content-Type" "application/json"}})

(defn- ok-response [data]
  {:status 200 :body (json/generate-string data)
   :headers {"Content-Type" "application/json"}})

(defn- created-response [data]
  {:status 201 :body (json/generate-string data)
   :headers {"Content-Type" "application/json"}})

(defn- no-content-response []
  {:status 204 :body ""})

;; --- Validation -------------------------------------------------------------

(defn- validate-book [params]
  (cond
    (empty? (:title params))  (error-response 400 "title is required")
    (empty? (:author params)) (error-response 400 "author is required")
    :else nil))

(defn- parse-json-body [req]
  (let [body-str (:body req)]
    (if (string? body-str)
      (json/parse-string body-str true)
      {})))

(defn- extract-book-id [uri]
  (when-let [m (re-find #"/books/(\d+)" uri)]
    (Long/parseLong (nth m 1))))

;; --- App factory ------------------------------------------------------------

(defn make-app [db-spec]
  (letfn [(handler [req]
            (let [uri (:uri req)
                  method (:request-method req)]
              (cond
                ;; Health check
                (= uri "/health")
                {:status 200 :body (json/generate-string {:status "ok"})
                 :headers {"Content-Type" "application/json"}}

                ;; GET /books — list all (with optional ?author= filter)
                (and (= uri "/books") (= method :get))
                (let [author (get (:query-params req) "author")]
                  (if author
                    (ok-response (db/all-books-by-author db-spec author))
                    (ok-response (db/all-books db-spec))))

                ;; POST /books — create
                (and (= uri "/books") (= method :post))
                (let [params (parse-json-body req)]
                  (if-let [err (validate-book params)]
                    err
                    (let [book (db/add-book! db-spec params)]
                      (created-response book))))

                ;; GET /books/:id — get single
                (and (= method :get) (extract-book-id uri))
                (let [id (extract-book-id uri)]
                  (if-let [book (db/find-book-by-id db-spec id)]
                    (ok-response book)
                    (error-response 404 "Book not found")))

                ;; PUT /books/:id — update
                (and (= method :put) (extract-book-id uri))
                (let [id (extract-book-id uri)
                      params (parse-json-body req)
                      book (db/find-book-by-id db-spec id)]
                  (if (nil? book)
                    (error-response 404 "Book not found")
                    (let [updated (db/update-book! db-spec id params)
                          result  (db/find-book-by-id db-spec id)]
                      (ok-response result))))

                ;; DELETE /books/:id
                (and (= method :delete) (extract-book-id uri))
                (let [id (extract-book-id uri)
                      book (db/find-book-by-id db-spec id)]
                  (if (nil? book)
                    (error-response 404 "Book not found")
                    (do
                      (db/delete-book! db-spec id)
                      (no-content-response))))

                ;; Not found
                :else
                (error-response 404 "Not found"))))]
    (wrap-params handler)))

;; --- Server -----------------------------------------------------------------

(def default-db-spec {:subprotocol "sqlite"
                      :subname     "books.db"})

(defn -main [& [_ port]]
  (db/init-db! default-db-spec)
  (let [port (Integer. (or port 3000))
        app (make-app default-db-spec)]
    (println (str "Starting server on port " port))
    (jetty/run-jetty app {:port port :join? true})))
