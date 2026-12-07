(ns books.handler
  "Ring handler exposing the book collection as a JSON REST API."
  (:require [books.db :as db]
            [books.validation :as v]
            [cheshire.core :as json]
            [compojure.core :refer [defroutes GET POST PUT DELETE]]
            [compojure.route :as route]
            [ring.middleware.params :refer [wrap-params]]
            [ring.util.response :as resp]))

(defn- json-response [status body]
  (-> (resp/response (json/generate-string body))
      (resp/status status)
      (resp/content-type "application/json; charset=utf-8")))

(defn- error [status msg] (json-response status {:error msg}))

(defn- validation-error [errors]
  (json-response 400 {:error "validation failed" :details errors}))

(defn- parse-id [s]
  (when (and s (re-matches #"\d+" s))
    (Long/parseLong s)))

(defn- body-of [request]
  (let [b (:body request)]
    (when b
      (try
        (json/parse-string (slurp b))
        (catch Exception _ ::invalid)))))

(defn- with-body
  "Parses and validates the JSON body, then calls (f book) or returns an error response."
  [request f]
  (let [body (body-of request)]
    (cond
      (= body ::invalid) (error 400 "malformed JSON body")
      :else (let [{:keys [ok errors]} (v/validate-book body)]
              (if errors (validation-error errors) (f ok))))))

(defn make-routes
  "Builds the route table bound to datasource `ds`."
  [ds]
  (defroutes routes
    (GET "/health" []
      (if (db/ping ds)
        (json-response 200 {:status "ok"})
        (json-response 503 {:status "unavailable"})))

    (POST "/books" request
      (with-body request
        (fn [book] (json-response 201 (db/insert! ds book)))))

    (GET "/books" request
      (let [author (get-in request [:params "author"])]
        (json-response 200 (db/find-all ds (when (seq author) author)))))

    (GET "/books/:id" [id]
      (if-let [pid (parse-id id)]
        (if-let [book (db/find-by-id ds pid)]
          (json-response 200 book)
          (error 404 "book not found"))
        (error 404 "book not found")))

    (PUT "/books/:id" [id :as request]
      (if-let [pid (parse-id id)]
        (with-body request
          (fn [book]
            (if-let [updated (db/update! ds pid book)]
              (json-response 200 updated)
              (error 404 "book not found"))))
        (error 404 "book not found")))

    (DELETE "/books/:id" [id]
      (if-let [pid (parse-id id)]
        (if (db/delete! ds pid)
          (resp/status (resp/response "") 204)
          (error 404 "book not found"))
        (error 404 "book not found")))

    (route/not-found (json-response 404 {:error "not found"}))))

(defn app
  "Returns a Ring handler for datasource `ds`."
  [ds]
  (let [routes (make-routes ds)
        safe (fn [request]
               (try
                 (routes request)
                 (catch Exception _
                   (json-response 500 {:error "internal server error"}))))]
    (wrap-params safe)))
