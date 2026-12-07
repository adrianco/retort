(ns book-api.core
  "Ring application for the book API: routing, middleware, and the Jetty
   entry point. Run with: clj -M -m book-api.core"
  (:require [book-api.db :as db]
            [book-api.handlers :as handlers]
            [cheshire.core :as json]
            [clojure.string :as str]
            [compojure.core :refer [DELETE GET POST PUT routes]]
            [ring.adapter.jetty :as jetty]
            [ring.middleware.keyword-params :refer [wrap-keyword-params]]
            [ring.middleware.params :refer [wrap-params]]))

(defn- read-body
  "Read a request body as a String, tolerating streams, strings, or nil."
  [request]
  (let [body (:body request)]
    (cond
      (nil? body) ""
      (string? body) body
      :else (slurp body))))

(defn wrap-parse-body
  "Middleware for POST/PUT: decode the JSON request body into
   request[:body-params] (keyword keys). An empty body, or a JSON value that
   is not an object, is rejected with a 400 JSON error before the route runs.
   Note: :request-method is a keyword (:post/:put), not a string."
  [handler]
  (fn [request]
    (if (#{:post :put} (:request-method request))
      (let [trimmed (str/trim (read-body request))]
        (cond
          (str/blank? trimmed)
          (handlers/error-response 400 "request body is required")

          :else
          (let [parsed (try (json/parse-string trimmed true)
                            (catch Exception _ ::malformed))]
            (if (map? parsed)
              (handler (assoc request :body-params parsed))
              (handlers/error-response 400 "body must be a JSON object")))))
      (handler request))))

(defn wrap-json-404
  "Middleware: Compojure's routes handler returns nil when nothing matches;
   turn that into a JSON 404 so every endpoint speaks JSON."
  [handler]
  (fn [request]
    (or (handler request)
        (handlers/error-response 404 "not found"))))

(defn wrap-exceptions
  "Middleware: convert uncaught exceptions into JSON 500 responses
   (ring-core has no built-in exceptions middleware)."
  [handler]
  (fn [request]
    (try
      (handler request)
      (catch Exception e
        (.printStackTrace e)
        (handlers/error-response 500 "internal server error")))))

(defn app-handler
  "Build the Ring handler for the book API over the database spec `db`."
  [db]
  (-> (routes
        (GET "/health" request (handlers/health request))
        (GET "/books" request (handlers/list-books db request))
        (POST "/books" request (handlers/create-book db request))
        (GET "/books/:id" [id :as request] (handlers/get-book db request id))
        (PUT "/books/:id" [id :as request] (handlers/update-book db request id))
        (DELETE "/books/:id" [id :as request] (handlers/delete-book db request id)))
      wrap-json-404
      wrap-parse-body
      wrap-keyword-params
      wrap-params
      wrap-exceptions))

(defn -main [& _args]
  (let [port    (Integer/parseInt (or (System/getenv "PORT") "3000"))
        db-path (or (System/getenv "BOOKS_DB") "books.db")
        db      (db/make-db db-path)]
    (db/init-db! db)
    (println (str "book-api listening on http://localhost:" port
                  " (sqlite: " db-path ")"))
    (jetty/run-jetty (app-handler db) {:port port :join? true})))