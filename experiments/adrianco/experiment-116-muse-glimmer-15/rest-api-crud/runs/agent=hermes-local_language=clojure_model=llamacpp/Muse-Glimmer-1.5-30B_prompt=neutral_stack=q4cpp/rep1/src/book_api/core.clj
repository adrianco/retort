(ns book-api.core
  (:require [compojure.core :refer [defroutes GET POST PUT DELETE ANY]]
            [compojure.handler :refer [site]]
            [compojure.route :as route]
            [cheshire.core :as json]
            [ring.adapter.jetty :refer [run-jetty]]
            [ring.middleware.params :refer [wrap-params]]
            [ring.middleware.keyword-params :refer [wrap-keyword-params]]
            [clojure.string :as str]
            [book-api.db :as db]
            [book-api.handlers :as h])
  (:gen-class))

(defn wrap-parse-body [handler]
  (fn [req]
    (if (#{:post :put} (:request-method req))
      (let [ct (str (get-in req [:headers "content-type"] ""))
            stream (:body req)
            raw (when stream (slurp stream))]
        (cond
          (str/blank? (or raw "")) (handler (assoc req :body-params nil))
          (re-find #"application/json" ct)
          (try (handler (assoc req :body-params (json/parse-string raw true)))
               (catch Exception _ {:status 400 :headers {"Content-Type" "application/json"} :body (json/generate-string {:error "malformed JSON"})}))
          :else (handler (assoc req :body-params nil))))
      (handler req))))

(defn wrap-exceptions [handler]
  (fn [req]
    (try (handler req)
         (catch Exception e
           (.printStackTrace e *err*)
           {:status 500 :headers {"Content-Type" "application/json"} :body (json/generate-string {:error "internal server error"})}))))

(defn make-routes [spec]
  (compojure.core/routes
    (GET "/health" request (h/health request))
    (POST "/books" request (h/create-book request spec))
    (GET "/books" request (h/list-books request spec))
    (GET "/books/:id" [id :as request] (h/get-one id spec))
    (PUT "/books/:id" [id :as request] (h/update-book request id spec))
    (DELETE "/books/:id" [id :as request] (h/delete-book id spec))
    (ANY "*" [] {:status 404 :headers {"Content-Type" "application/json"} :body (json/generate-string {:error "not found"})})))

(defn make-handler [spec]
  (-> (make-routes spec)
      wrap-parse-body
      wrap-keyword-params
      wrap-params
      wrap-exceptions))

(defn -main [& _]
  (let [port (Integer/parseInt (or (System/getenv "PORT") "3000"))
        path (or (System/getenv "BOOKS_DB") "books.db")
        spec (db/init-db! (db/db-spec path))]
    (println "Book API listening on port" port "db:" path)
    (run-jetty (make-handler spec) {:port port :join? true})))
