(ns book-api.handlers
  (:require [compojure.core :refer [GET POST PUT DELETE ANY defroutes]]
            [cheshire.core :as json]
            [clojure.string :as str]
            [ring.middleware.keyword-params :refer [wrap-keyword-params]]
            [ring.middleware.params :refer [wrap-params]]
            [book-api.db :as db]))

(defn json-response [status body]
  {:status status
   :headers {"Content-Type" "application/json"}
   :body (json/generate-string body)})

(defn error-response [status msg]
  (json-response status {"error" msg}))

(defn book->json [row]
  (when row
    {"id" (:id row) "title" (:title row) "author" (:author row)
     "year" (:year row) "isbn" (:isbn row)}))

(defn- non-blank-string? [v]
  (and (string? v) (not (str/blank? v))))

(defn validate-book! [params]
  (cond
    (not (non-blank-string? (:title params))) (error-response 400 "title is required")
    (not (non-blank-string? (:author params))) (error-response 400 "author is required")
    (and (some? (:year params)) (not (integer? (:year params))))
    (error-response 400 "year must be an integer")
    (and (some? (:isbn params)) (not (string? (:isbn params))))
    (error-response 400 "isbn must be a string")
    :else nil))

(defn- parse-id [id]
  (try (Long/parseLong (str id)) (catch Exception _ nil)))

(defn- make-handlers [spec]
  {:health (fn [_req]
             (json-response 200 {"status" "ok"}))
   :list (fn [req]
           (let [author (get-in req [:params :author] (get-in req [:params "author"]))]
             (json-response 200 (mapv book->json (db/find-books spec author)))))
   :create (fn [req]
             (let [params (:params req)
                   err (validate-book! params)]
               (if err err
                   (let [book (db/create-book! spec {:title (:title params)
                                                     :author (:author params)
                                                     :year (:year params)
                                                     :isbn (:isbn params)})]
                     (assoc (json-response 201 (book->json book))
                            :headers {"Content-Type" "application/json"
                                      "Location" (str "/books/" (:id book))})))))
   :get-one (fn [req id]
              (let [pid (parse-id id)]
                (if-not pid (error-response 400 "id must be an integer")
                  (if-let [row (db/find-book spec pid)]
                    (json-response 200 (book->json row))
                    (error-response 404 "book not found")))))
   :update (fn [req id]
             (let [pid (parse-id id)]
               (if-not pid (error-response 400 "id must be an integer")
                 (let [params (:params req)
                       err (validate-book! params)]
                   (if err err
                     (if (db/find-book spec pid)
                       (do (db/update-book! spec pid {:title (:title params)
                                                      :author (:author params)
                                                      :year (:year params)
                                                      :isbn (:isbn params)})
                           (json-response 200 (book->json (db/find-book spec pid))))
                       (error-response 404 "book not found")))))))
   :delete (fn [_req id]
             (let [pid (parse-id id)]
               (if-not pid (error-response 400 "id must be an integer")
                 (if (db/find-book spec pid)
                   (do (db/delete-book! spec pid) {:status 204 :headers {} :body ""})
                   (error-response 404 "book not found")))))})

(defn- routes-for [spec]
  (let [h (make-handlers spec)]
    (defroutes app-routes
      (GET "/health" request ((:health h) request))
      (POST "/books" request ((:create h) request))
      (GET "/books" request ((:list h) request))
      (GET "/books/:id" [id :as request] ((:get-one h) request id))
      (PUT "/books/:id" [id :as request] ((:update h) request id))
      (DELETE "/books/:id" [id :as request] ((:delete h) request id))
      (ANY "*" [] (json-response 404 {"error" "not found"})))))

(defn- wrap-exceptions [handler]
  (fn [req]
    (try (handler req)
         (catch Throwable t
           (.printStackTrace t *err*)
           (error-response 500 "internal server error")))))

(defn- wrap-parse-body [handler]
  (fn [req]
    (if-not (#{:post :put} (:request-method req))
      (handler req)
      (let [body (slurp (:body req))
            parsed (when-not (str/blank? body)
                     (try (json/parse-string body true)
                          (catch Exception _ ::malformed)))]
        (cond
          (nil? parsed) (handler (assoc req :params {}))
          (= ::malformed parsed) (error-response 400 "malformed JSON")
          (not (map? parsed)) (error-response 400 "body must be a JSON object")
          :else (handler (assoc req :params parsed)))))))

(defn app [db-path]
  (let [spec (db/db-spec db-path)]
    (db/init-db! spec)
    (-> (routes-for spec)
        wrap-parse-body
        wrap-keyword-params
        wrap-params
        wrap-exceptions)))
