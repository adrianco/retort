(ns book-api.core
  (:gen-class)
  (:require [cheshire.core :as json]
            [clojure.string :as str]
            [clojure.walk :refer [keywordize-keys]]
            [compojure.core :refer [routes GET POST PUT DELETE]]
            [ring.adapter.jetty :as jetty]
            [ring.middleware.keyword-params :refer [wrap-keyword-params]]
            [ring.middleware.params :refer [wrap-params]]
            [book-api.db :as db]
            [book-api.handlers :as h]))

(defn- json-error
  [status message]
  {:status  status
   :headers {"Content-Type" "application/json; charset=utf-8"}
   :body    (json/generate-string {:error message})})

(defn parse-json-body
  "Decodes JSON request bodies into :params with keyword keys. Malformed
   JSON becomes a 400.

   Two things this must get right:
   - the body may be an InputStream (Jetty) or a ByteArrayInputStream
     (ring-mock), so always slurp it;
   - a missing Content-Type header is normal (e.g. plain curl GET), so
     coerce with (str ...) before str/includes? to avoid an NPE."
  [handler]
  (fn [request]
    (let [content-type (str (get-in request [:headers "content-type"]))
          body (:body request)]
      (if (and body (str/includes? content-type "application/json"))
        (let [raw (slurp body)]
          (cond
            (str/blank? raw) (handler request)
            :else
            (try
              (let [decoded (json/decode raw)]
                (if (map? decoded)
                  (handler (update request :params merge (keywordize-keys decoded)))
                  (json-error 400 "request body must be a JSON object")))
              (catch Exception e
                (json-error 400 "malformed JSON body")))))
        (handler request)))))

(defn wrap-exceptions
  "Catch-all so unexpected errors surface as JSON 500s, not stack traces."
  [handler]
  (fn [request]
    (try
      (handler request)
      (catch Exception e
        (json-error 500 (str "internal error: " (ex-message e)))))))

(defn- make-handler
  [db]
  (let [api (routes
              (GET "/health" request (h/health request))
              (GET "/books" request (h/list-books db request))
              (POST "/books" request (h/create-book db request))
              (GET "/books/:id" [id] (h/get-book db id))
              (PUT "/books/:id" [id :as request] (h/update-book db id request))
              (DELETE "/books/:id" [id] (h/delete-book db id)))]
    (fn [request]
      ;; compojure's `routes` returns nil when nothing matches
      (or (api request)
          (json-error 404 (str "no resource for " (:uri request)))))))

(defn app
  "The book API as a Ring handler, with the db spec injected.

   Middleware order matters: wrap-params (outermost, fills :params with
   string keys) must run BEFORE wrap-keyword-params, which keywordizes
   them; parse-json-body sits closest to the routes and merges decoded
   JSON bodies into :params."
  [db]
  (-> (make-handler db)
      parse-json-body
      wrap-keyword-params
      wrap-params
      wrap-exceptions))

(defn -main
  [& _args]
  (let [db (db/default-db-spec)
        port (Integer/parseInt (or (System/getenv "PORT") "3000"))]
    (db/init-db! db)
    (println (str "book-api listening on http://localhost:" port
                  " (sqlite: " (:subname db) ")"))
    (jetty/run-jetty (app db) {:port port :join? true})))
