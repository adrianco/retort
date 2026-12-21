(ns book-api.core
  (:require [compojure.core :refer [defroutes GET POST PUT DELETE]]
            [compojure.route :as route]
            [cheshire.core :as json]
            [ring.adapter.jetty :as jetty]
            [ring.middleware.keyword-params :refer [wrap-keyword-params]]
            [ring.middleware.params :refer [wrap-params]]
            [book-api.db :as db]
            [book-api.handlers :as h])
  (:gen-class))

(defn- parse-body [handler]
  (fn [request]
    (if (#{:post :put} (:request-method request))
      (let [ct (str (get-in request [:headers "content-type"] ""))
            stream (:body request)
            text (when stream
                   (let [s (slurp stream)]
                     (when-not (clojure.string/blank? s) s)))]
        (cond
          (and text (clojure.string/includes? ct "application/json"))
          (try
            (handler (assoc request :body (json/parse-string text true)))
            (catch Exception _
              {:status 400
               :headers {"Content-Type" "application/json"}
               :body (json/generate-string {"error" "Malformed JSON"})}))
          ;; Body present but not declared JSON: try parsing anyway; failure is a 400.
          text
          (try
            (handler (assoc request :body (json/parse-string text true)))
            (catch Exception _
              {:status 400
               :headers {"Content-Type" "application/json"}
               :body (json/generate-string {"error" "Malformed JSON"})}))
          :else (handler (assoc request :body nil))))
      (handler request))))

(defn- wrap-exceptions [handler]
  (fn [request]
    (try
      (handler request)
      (catch Exception e
        (.printStackTrace e *err*)
        {:status 500
         :headers {"Content-Type" "application/json"}
         :body (json/generate-string {"error" "Internal server error"})}))))

(defn app [spec]
  (let [routes
        (defroutes app-routes
          (GET "/health" request (h/handle-health request))
          (POST "/books" request (h/handle-create spec request))
          (GET "/books" request (h/handle-list spec request))
          (GET "/books/:id" [id :as request] (h/handle-get spec id request))
          (PUT "/books/:id" [id :as request] (h/handle-update spec id request))
          (DELETE "/books/:id" [id :as request] (h/handle-delete spec id request))
          (route/not-found (fn [_] (h/error-response 404 "Not found"))))]
    (-> routes
        parse-body
        wrap-keyword-params
        wrap-params
        wrap-exceptions)))

(defn -main [& _args]
  (let [db-path (or (System/getenv "BOOKS_DB") "books.db")
        port (Integer/parseInt (or (System/getenv "PORT") "3000"))
        spec (db/init! (db/make-spec db-path))]
    (println (format "Book API listening on port %d (db: %s)" port db-path))
    (jetty/run-jetty (app spec) {:port port :join? true})))
