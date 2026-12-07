(ns book-api.core
  "Ring app and Jetty entry point for the book collection API.

  Run with:  clj -M -m book-api.core
  Env vars:  PORT (default 3000), BOOKS_DB (default books.db)"
  (:require [book-api.db :as db]
            [book-api.handlers :as handlers]
            [cheshire.core :as json]
            [clojure.string :as str]
            [clojure.walk :as walk]
            [compojure.core :refer [ANY DELETE GET POST PUT routes]]
            [ring.adapter.jetty :refer [run-jetty]]
            [ring.middleware.keyword-params :refer [wrap-keyword-params]]
            [ring.middleware.params :refer [wrap-params]]))

(defn- content-type
  "Content-Type header value, tolerating either header-key casing."
  [request]
  (let [headers (:headers request)]
    (or (get headers "content-type")
        (get headers "Content-Type"))))

(defn- json-content-type?
  "True when the request has no Content-Type or a JSON one. (str nil) is the
  empty string, so header-less requests (e.g. plain curl GETs) count as JSON."
  [request]
  (let [ct (str (content-type request))]
    (or (str/blank? ct)
        (boolean (re-find #"application/json" ct)))))

(defn- body-as-string
  "Slurp the request body (stream or string) into a string."
  [request]
  (let [body (:body request)]
    (cond
      (nil? body) ""
      (string? body) body
      :else (slurp body :encoding "UTF-8"))))

(defn wrap-parse-json-body
  "Parse POST/PUT request bodies into :parsed-body (a keyword-keyed map, or
  nil when there is no body). Malformed JSON, a JSON non-object body, or an
  unsupported Content-Type short-circuit with a 400 JSON error."
  [handler]
  (fn [request]
    (if (contains? #{:post :put} (:request-method request))
      (cond
        ;; urlencoded form body: already parsed by wrap-params upstream
        (seq (:form-params request))
        (handler (assoc request :parsed-body (walk/keywordize-keys (:form-params request))))

        ;; JSON body (or no Content-Type at all)
        (json-content-type? request)
        (let [raw (body-as-string request)]
          (cond
            (str/blank? raw)
            (handler (assoc request :parsed-body nil))

            :else
            (try
              (let [parsed (json/parse-string raw true)]
                (if (map? parsed)
                  (handler (assoc request :parsed-body parsed))
                  (handlers/error-response 400 "request body must be a JSON object")))
              (catch Exception _
                (handlers/error-response 400 "request body must be valid JSON")))))

        :else
        (handler (assoc request :parsed-body nil)))
      (handler request))))

(defn wrap-exceptions
  "Last-resort exception handler: log the stack trace to stderr, answer with
  a JSON 500 instead of dropping the connection. (ring-core ships no such
  middleware; this replaces one.)"
  [handler]
  (fn [request]
    (try
      (handler request)
      (catch Exception e
        (let [sw (java.io.StringWriter.)]
          (.printStackTrace ^Throwable e (java.io.PrintWriter. sw))
          (binding [*out* *err*]
            (println "book-api: unhandled exception:" (.getMessage e))
            (print (.toString sw))
            (flush)))
        (handlers/error-response 500 "internal server error")))))

(defn make-routes
  "Compojure routes for the book API, bound to a db spec."
  [db]
  (let [{:keys [health list-books create-book get-book update-book delete-book
                not-found]}
        (handlers/route-handlers db)]
    (routes
      (GET "/health" request (health request))
      (GET "/books" [author] (list-books author))
      (POST "/books" request (create-book request))
      (GET "/books/:id" [id] (get-book id))
      (PUT "/books/:id" [id :as request] (update-book id request))
      (DELETE "/books/:id" [id] (delete-book id))
      (ANY "/*" request (not-found request)))))

(defn app
  "The full Ring handler.

  Request flow, outermost first: wrap-exceptions, wrap-params,
  wrap-keyword-params, wrap-parse-json-body, routes. wrap-params must run
  before wrap-keyword-params so :params is populated before being
  keywordized; wrap-parse-json-body sits closest to the routes so it sees
  the finished request."
  [db]
  (-> (make-routes db)
      wrap-parse-json-body
      wrap-keyword-params
      wrap-params
      wrap-exceptions))

(defn- env-or
  "Env var value, or default when unset/blank."
  [key default]
  (let [v (System/getenv key)]
    (if (str/blank? v) default v)))

(defn -main [& _args]
  (let [port (Integer/parseInt (env-or "PORT" "3000"))
        db-path (env-or "BOOKS_DB" "books.db")
        db (db/db-spec db-path)]
    (db/init-db! db)
    (println (str "book-api: listening on http://localhost:" port
                  " (sqlite file: " db-path ")"))
    (run-jetty (app db) {:port port :join? true})))