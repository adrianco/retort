(ns book-api.handlers
  "Ring request handlers for the book collection API.

  Handlers receive the full ring request. The database spec is attached
  to the request as :db by `book-api.core/app`, and the parsed JSON body
  (keyword keys) is attached as :body by `wrap-parse-body`."
  (:require [book-api.db :as db]
            [cheshire.core :as json]
            [clojure.string :as str]))

(defn json-response
  "Build a JSON response. Optional :headers merge over the JSON content type."
  ([body] (json-response 200 body))
  ([status body & {:keys [headers]}]
   {:status status
    :headers (merge {"Content-Type" "application/json; charset=utf-8"} headers)
    :body (json/generate-string body)}))

(defn error-response
  "JSON error body: {\"error\": message}."
  [status message]
  (json-response status {:error message}))

(defn- validate-book
  "Return an error message when the book payload is invalid, else nil.

  title and author are required non-empty strings; year (when present and
  non-null) must be an integer; isbn (when present and non-null) must be
  a string."
  [m]
  (cond
    (not (map? m))
    "Request body must be a JSON object"

    (or (not (string? (:title m))) (str/blank? (:title m)))
    "title is required and must be a non-empty string"

    (or (not (string? (:author m))) (str/blank? (:author m)))
    "author is required and must be a non-empty string"

    (and (contains? m :year) (some? (:year m)) (not (integer? (:year m))))
    "year must be an integer"

    (and (contains? m :isbn) (some? (:isbn m)) (not (string? (:isbn m))))
    "isbn must be a string"

    :else
    nil))

(defn- parse-id
  "Parse a path-param id string into a Long, or nil when invalid."
  [s]
  (try
    (when (re-matches #"\d+" (str s))
      (Long/parseLong (str s)))
    (catch NumberFormatException _ nil)))

(defn wrap-parse-body
  "Middleware: for POST/PUT requests, parse the JSON body into :body
  (keyword keys). Malformed JSON yields a 400 JSON error."
  [handler]
  (fn [request]
    (if (#{:post :put} (:request-method request))
      (let [body (:body request)
            raw (cond
                  (nil? body) ""
                  (string? body) body
                  :else (slurp body))
            parsed (when (seq (str/trim raw))
                     (try
                       (json/parse-string raw true)
                       (catch Exception _ ::invalid)))]
        (if (= parsed ::invalid)
          (error-response 400 "Malformed JSON body")
          (handler (assoc request :body parsed))))
      (handler request))))

(defn health
  "GET /health"
  [_request]
  (json-response 200 {:status "ok"}))

(defn list-books
  "GET /books — optionally filtered with ?author= (case-insensitive substring)."
  [request]
  (json-response 200
                 (db/list-books (:db request)
                                (get-in request [:params :author]))))

(defn create-book
  "POST /books — create a book; 201 with a Location header on success."
  [request]
  (let [m (:body request)]
    (if-let [err (validate-book m)]
      (error-response 400 err)
      (let [id (db/insert-book! (:db request) m)]
        (json-response 201 (db/get-book (:db request) id)
                       :headers {"Location" (str "/books/" id)})))))

(defn get-book
  "GET /books/:id"
  [request id]
  (let [id (parse-id id)]
    (cond
      (nil? id) (error-response 400 "Book id must be a positive integer")
      :else (if-let [book (db/get-book (:db request) id)]
              (json-response 200 book)
              (error-response 404 "Book not found")))))

(defn update-book
  "PUT /books/:id — full replacement; omitted fields are set to null."
  [request id]
  (let [id (parse-id id)
        m (:body request)]
    (if (nil? id)
      (error-response 400 "Book id must be a positive integer")
      (if-let [err (validate-book m)]
        (error-response 400 err)
        (let [n (db/update-book! (:db request) id m)]
          (if (pos? n)
            (json-response 200 (db/get-book (:db request) id))
            (error-response 404 "Book not found")))))))

(defn delete-book
  "DELETE /books/:id — 204 on success."
  [request id]
  (let [id (parse-id id)]
    (cond
      (nil? id) (error-response 400 "Book id must be a positive integer")
      :else (let [n (db/delete-book! (:db request) id)]
              (if (pos? n)
                {:status 204}
                (error-response 404 "Book not found"))))))

(defn not-found
  "Catch-all JSON 404 for unmatched routes."
  [_request]
  (error-response 404 "Not found"))