(ns books.app
  "HTTP routes for the book API. `make-app` returns a Ring handler bound to a datasource."
  (:require [books.db :as db]
            [books.validation :as v]
            [cheshire.core :as json]
            [clojure.string :as str]
            [compojure.core :refer [routes GET POST PUT DELETE ANY]]
            [ring.middleware.params :refer [wrap-params]]))

(defn- json-resp [status body]
  {:status  status
   :headers {"Content-Type" "application/json"}
   :body    (json/generate-string body)})

(defn- error-resp [status msg]
  (json-resp status {:error msg}))

(defn- parse-body
  "Parses the request body as a JSON object. Returns the map, or ::malformed."
  [req]
  (let [s (some-> (:body req) slurp)]
    (if (str/blank? s)
      ::malformed
      (try
        (let [parsed (json/parse-string s true)]
          (if (map? parsed) parsed ::malformed))
        (catch Exception _ ::malformed)))))

(defn- parse-id [s]
  (try (Long/parseLong s) (catch NumberFormatException _ nil)))

(defn- with-id
  "Calls `f` with the parsed numeric id, or responds 400 if `s` is not an integer."
  [s f]
  (if-let [id (parse-id s)]
    (f id)
    (error-resp 400 "id must be an integer")))

(defn- with-book
  "Parses and validates the request body, then calls `f` with the normalised book."
  [req f]
  (let [body (parse-body req)]
    (if (= body ::malformed)
      (error-resp 400 "request body must be a JSON object")
      (let [{:keys [ok errors]} (v/validate-book body)]
        (if errors
          (json-resp 400 {:error "validation failed" :details errors})
          (f ok))))))

(defn make-app
  "Builds the Ring handler for the book API using datasource `ds`."
  [ds]
  (wrap-params
   (routes
    (GET "/health" []
      (try
        (db/ping ds)
        (json-resp 200 {:status "ok"})
        (catch Exception _
          (json-resp 503 {:status "unavailable"}))))

    (POST "/books" req
      (with-book req
        (fn [book] (json-resp 201 (db/create-book! ds book)))))

    (GET "/books" [author]
      (let [author (when-not (str/blank? author) author)]
        (json-resp 200 (db/list-books ds author))))

    (GET "/books/:id" [id]
      (with-id id
        (fn [id]
          (if-let [book (db/find-book ds id)]
            (json-resp 200 book)
            (error-resp 404 "book not found")))))

    (PUT "/books/:id" [id :as req]
      (with-id id
        (fn [id]
          (with-book req
            (fn [book]
              (if-let [updated (db/update-book! ds id book)]
                (json-resp 200 updated)
                (error-resp 404 "book not found")))))))

    (DELETE "/books/:id" [id]
      (with-id id
        (fn [id]
          (if (db/delete-book! ds id)
            {:status 204 :headers {} :body ""}
            (error-resp 404 "book not found")))))

    (ANY "*" []
      (error-resp 404 "not found")))))
