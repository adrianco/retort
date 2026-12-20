(ns book-api.handlers
  (:require [cheshire.core :as json]
            [clojure.string :as str]
            [book-api.db :as db]))

(defn json-response [status body]
  {:status status :headers {"Content-Type" "application/json"} :body (json/generate-string body)})

(defn error-response [status msg]
  (json-response status {:error msg}))

(defn- blank? [v] (or (nil? v) (and (string? v) (str/blank? v))))

(defn- validate [body]
  (cond
    (not (map? body)) "body must be a JSON object"
    (blank? (:title body)) "title is required"
    (blank? (:author body)) "author is required"
    (and (some? (:year body)) (not (integer? (:year body)))) "year must be an integer"
    (and (some? (:isbn body)) (not (string? (:isbn body)))) "isbn must be a string"
    :else nil))

(defn health [_req]
  (json-response 200 {:status "ok"}))

(defn list-books [req spec]
  (let [author (get-in req [:params :author] (get-in req [:params "author"]))]
    (json-response 200 (db/all-books spec author))))

(defn create-book [req spec]
  (let [body (:body-params req)]
    (if-let [err (validate body)]
      (error-response 400 err)
      (let [book (db/create-book! spec {:title (:title body) :author (:author body) :year (:year body) :isbn (:isbn body)})]
        {:status 201
         :headers {"Content-Type" "application/json" "Location" (str "/books/" (:id book))}
         :body (json/generate-string book)}))))

(defn parse-id [s]
  (try (Long/parseLong (str s)) (catch Exception _ nil)))

(defn get-one [id spec]
  (let [parsed (parse-id id)]
    (if (and parsed (db/get-book spec parsed))
      (json-response 200 (db/get-book spec parsed))
      (error-response 404 "book not found"))))

(defn update-book [req id spec]
  (let [body (:body-params req)]
    (cond
      (nil? (parse-id id)) (error-response 400 "id must be an integer")
      (nil? (db/get-book spec (parse-id id))) (error-response 404 "book not found")
      :else
      (if-let [err (validate body)]
        (error-response 400 err)
        (if-let [book (db/update-book! spec (parse-id id) {:title (:title body) :author (:author body) :year (:year body) :isbn (:isbn body)})]
          (json-response 200 book)
          (error-response 404 "book not found"))))))

(defn delete-book [id spec]
  (let [parsed (parse-id id)]
    (cond
      (nil? parsed) (error-response 400 "id must be an integer")
      (db/delete-book! spec parsed) {:status 204 :headers {} :body ""}
      :else (error-response 404 "book not found"))))
