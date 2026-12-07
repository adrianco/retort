(ns book-api.handlers
  "Ring handlers for the book API.

   Each handler is a plain function of the injected db spec plus the
   request (and, for item routes, the path id), so they can be exercised
   through the full Ring app or directly."
  (:require [cheshire.core :as json]
            [clojure.string :as str]
            [book-api.db :as db]))

(defn- json-response
  ([body] (json-response 200 body))
  ([status body]
   {:status  status
    :headers {"Content-Type" "application/json; charset=utf-8"}
    :body    (json/generate-string body)}))

(defn- error-response
  [status message]
  (json-response status {:error message}))

(defn health
  "GET /health — liveness probe."
  [_request]
  (json-response {:status "ok"}))

(defn- validation-error
  "Error message for an invalid book payload, or nil when valid.

   title and author are required non-blank strings; year, when present
   and not null, must be an integer."
  [book]
  (cond
    (or (not (string? (:title book))) (str/blank? (:title book)))
    "title is required and must be a non-blank string"

    (or (not (string? (:author book))) (str/blank? (:author book)))
    "author is required and must be a non-blank string"

    (and (contains? book :year)
         (not (nil? (:year book)))
         (not (integer? (:year book))))
    "year must be an integer"

    :else
    nil))

(defn- book-from-request
  "Book fields from the (already JSON-decoded) request params."
  [request]
  (select-keys (:params request) [:title :author :year :isbn]))

(defn- parse-id
  "Path ids arrive as strings; only accept plain integers."
  [id]
  (when (and id (re-matches #"\d+" (str id)))
    (Long/parseLong (str id))))

(defn list-books
  "GET /books — all books, optional ?author= substring filter."
  [db request]
  (json-response {:books (db/fetch-books db (:author (:params request)))}))

(defn create-book
  "POST /books — create a book; 201 + Location on success."
  [db request]
  (let [book (book-from-request request)]
    (if-let [err (validation-error book)]
      (error-response 400 err)
      (let [created (db/insert-book! db book)]
        (-> (json-response 201 created)
            (assoc-in [:headers "Location"] (str "/books/" (:id created))))))))

(defn get-book
  "GET /books/:id — one book or 404."
  [db id]
  (if-let [n (parse-id id)]
    (if-let [book (db/fetch-book db n)]
      (json-response book)
      (error-response 404 (str "book " id " not found")))
    (error-response 400 "book id must be an integer")))

(defn update-book
  "PUT /books/:id — full replacement (omitted fields become null)."
  [db id request]
  (if-let [n (parse-id id)]
    (let [book (book-from-request request)]
      (if-let [err (validation-error book)]
        (error-response 400 err)
        (if-let [updated (db/update-book! db n book)]
          (json-response updated)
          (error-response 404 (str "book " id " not found")))))
    (error-response 400 "book id must be an integer")))

(defn delete-book
  "DELETE /books/:id — remove a book; 204 on success, 404 if absent."
  [db id]
  (if-let [n (parse-id id)]
    (if (db/delete-book! db n)
      {:status 204 :headers {}}
      (error-response 404 (str "book " id " not found")))
    (error-response 400 "book id must be an integer")))
