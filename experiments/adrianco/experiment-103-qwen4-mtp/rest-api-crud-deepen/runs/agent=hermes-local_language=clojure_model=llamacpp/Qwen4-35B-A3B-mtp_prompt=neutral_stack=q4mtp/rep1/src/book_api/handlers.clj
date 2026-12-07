(ns book-api.handlers
  "Ring handlers for the book API. Every handler is a plain function of
   (db request & args), so it can be exercised with ring-mock or over Jetty."
  (:require [book-api.db :as db]
            [cheshire.core :as json]
            [clojure.string :as str]))

(defn json-response
  "Build a Ring response with a JSON body."
  ([status body] (json-response status body nil))
  ([status body headers]
   {:status  status
    :headers (merge {"Content-Type" "application/json; charset=utf-8"} headers)
    :body    (json/generate-string body)}))

(defn error-response
  "JSON error response with body {\"error\": msg}."
  [status msg]
  (json-response status {:error msg}))

(defn health
  "GET /health — liveness check."
  [_request]
  (json-response 200 {:status "ok"}))

(defn- parse-id
  "Parse a route id to a positive integer, or nil when it is not valid."
  [s]
  (let [v (some-> s str str/trim)]
    (when (and v (re-matches #"[1-9][0-9]*" v))
      (try (Long/parseLong v)
           (catch NumberFormatException _ nil)))))

(defn- param
  "Fetch request param k, tolerating keyword or string keys in :params."
  [request k]
  (let [params (or (:params request) {})]
    (or (get params k) (get params (name k)))))

(defn- validate-book
  "Validate a decoded JSON body (keyword keys). Returns
   {:ok bool :errors [msg] :book {:title ... :author ... :year ... :isbn ...}}.
   title and author are required non-blank strings; year, when present, must
   be an integer; isbn, when present, must be a string."
  [{:keys [title author year isbn]}]
  (let [title-error (cond
                      (nil? title) "title is required"
                      (not (string? title)) "title must be a string"
                      (str/blank? title) "title is required"
                      :else nil)
        author-error (cond
                       (nil? author) "author is required"
                       (not (string? author)) "author must be a string"
                       (str/blank? author) "author is required"
                       :else nil)
        year-error (when (and (some? year) (not (integer? year)))
                     "year must be an integer")
        isbn-error (when (and (some? isbn) (not (string? isbn)))
                     "isbn must be a string")
        errors (vec (remove nil? [title-error author-error year-error isbn-error]))]
    {:ok     (empty? errors)
     :errors errors
     :book   {:title  (when (string? title) (str/trim title))
              :author (when (string? author) (str/trim author))
              :year   year
              :isbn   (when (string? isbn) (str/trim isbn))}}))

(defn create-book
  "POST /books — create a book from the JSON body (decoded into :body-params)."
  [db request]
  (let [{:keys [ok errors book]} (validate-book (get request :body-params {}))]
    (if-not ok
      (error-response 400 (first errors))
      (if-let [created (db/create-book! db book)]
        (json-response 201 created {"Location" (str "/books/" (:id created))})
        (error-response 500 "could not create book")))))

(defn list-books
  "GET /books — list all books; optional ?author= case-insensitive substring filter."
  [db request]
  (json-response 200 (db/list-books db (param request :author))))

(defn get-book
  "GET /books/:id — fetch one book by id."
  [db request id-str]
  (let [id (parse-id id-str)]
    (cond
      (nil? id) (error-response 400 "invalid book id")
      :else (if-let [book (db/get-book db id)]
              (json-response 200 book)
              (error-response 404 "book not found")))))

(defn update-book
  "PUT /books/:id — full replacement of a book. Optional fields omitted from
   the body are stored as null."
  [db request id-str]
  (let [id (parse-id id-str)
        {:keys [ok errors book]} (validate-book (get request :body-params {}))]
    (cond
      (nil? id) (error-response 400 "invalid book id")
      (not ok) (error-response 400 (first errors))
      :else (if-let [updated (db/update-book! db id book)]
              (json-response 200 updated)
              (error-response 404 "book not found")))))

(defn delete-book
  "DELETE /books/:id — delete a book; 204 on success."
  [db request id-str]
  (let [id (parse-id id-str)]
    (cond
      (nil? id) (error-response 400 "invalid book id")
      (db/delete-book! db id) {:status 204}
      :else (error-response 404 "book not found"))))