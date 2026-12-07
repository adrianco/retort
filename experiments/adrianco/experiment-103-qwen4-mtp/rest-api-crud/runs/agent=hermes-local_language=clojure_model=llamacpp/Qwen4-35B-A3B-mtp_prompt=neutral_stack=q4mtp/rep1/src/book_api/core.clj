(ns book-api.core
  "Ring app wiring, routes and Jetty entry point for the book API.

  Run with:  clj -M -m book-api.core
  Env vars:  PORT (default 3000), BOOKS_DB (default books.db)."
  (:require [book-api.db :as db]
            [book-api.handlers :as handlers]
            [compojure.core :refer [defroutes GET POST PUT DELETE ANY]]
            [ring.adapter.jetty :as jetty]
            [ring.middleware.keyword-params :refer [wrap-keyword-params]]
            [ring.middleware.params :refer [wrap-params]])
  (:gen-class))

(defn- wrap-exceptions
  "Catch unhandled handler exceptions, log them, and return a JSON 500."
  [handler]
  (fn [request]
    (try
      (handler request)
      (catch Exception e
        (binding [*out* *err*]
          (println "book-api: unhandled exception:" (class e) (.getMessage e))
          (.printStackTrace e))
        (handlers/error-response 500 "Internal server error")))))

(defroutes api-routes
  (GET "/health" request (handlers/health request))
  (GET "/books" request (handlers/list-books request))
  (POST "/books" request (handlers/create-book request))
  (GET "/books/:id" [id :as request] (handlers/get-book request id))
  (PUT "/books/:id" [id :as request] (handlers/update-book request id))
  (DELETE "/books/:id" [id :as request] (handlers/delete-book request id))
  (ANY "/*" request (handlers/not-found request)))

(defn- wrap-inject-db
  "Attach the database spec to every request as :db."
  [handler db]
  (fn [request]
    (handler (assoc request :db db))))

(defn app
  "Build the ring handler for the given database spec.

  Middleware note: keyword-params must run AFTER wrap-params has filled
  in :params (i.e. earlier in this -> thread), otherwise :params gets
  keywordised while still nil and route/param lookups fail."
  [db]
  (-> api-routes
      (wrap-inject-db db)
      handlers/wrap-parse-body
      wrap-keyword-params
      wrap-params
      wrap-exceptions))

(defn -main [& _args]
  (let [port (Integer/parseInt (or (System/getenv "PORT") "3000"))
        db-path (or (System/getenv "BOOKS_DB") "books.db")
        spec (db/db-spec db-path)]
    (db/init-db! spec)
    (println (str "book-api listening on http://localhost:" port
                  " (sqlite: " db-path ")"))
    (jetty/run-jetty (app spec) {:port port :join? true})))