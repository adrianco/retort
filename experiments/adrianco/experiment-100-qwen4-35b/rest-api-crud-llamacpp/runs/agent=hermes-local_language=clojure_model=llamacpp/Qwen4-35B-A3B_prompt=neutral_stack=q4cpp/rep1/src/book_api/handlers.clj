(ns book-api.handlers
  "Ring/Compojure HTTP layer for the book API.

  All responses are JSON. Errors are reported as
  {\"error\": \"<message>\"} with an appropriate status code."
  (:require [book-api.db :as db]
            [cheshire.core :as json]
            [clojure.string :as str]
            [compojure.core :refer [defroutes GET POST PUT DELETE ANY]]
            [ring.middleware.keyword-params :as keyword-params]
            [ring.middleware.params :as params]))

(defn- json-response
  ([body] (json-response body 200))
  ([body status]
   {:status status
    :headers {"Content-Type" "application/json; charset=utf-8"}
    :body (json/generate-string body)}))

(defn- parse-id
  "Parses a path id, returning nil when it is not a non-negative
  integer."
  [s]
  (when (re-matches #"\d+" (str s))
    (Long/valueOf (str s))))

(defn- coerce-year
  "Normalises a year value coming from JSON to an integer, or returns
  ::invalid-year when it cannot be represented as one."
  [year]
  (cond
    (nil? year) nil
    (integer? year) year
    :else (try (Long/valueOf (str/trim (str year)))
               (catch Exception _ ::invalid-year))))

(defn- normalize-book-params
  "Trims string fields and coerces year, so that validation and
  storage see consistent values."
  [{:keys [title author year isbn]}]
  {:title  (when (some? title) (str/trim (str title)))
   :author (when (some? author) (str/trim (str author)))
   :year   (coerce-year year)
   :isbn   (when (some? isbn) (str/trim (str isbn)))})

(defn- validate-book
  "Returns an error message when the normalised book params are
  invalid, otherwise nil. Title and author are required; year, when
  present, must be an integer."
  [{:keys [title author year]}]
  (cond
    (str/blank? title)  "title is required"
    (str/blank? author) "author is required"
    (= ::invalid-year year) "year must be an integer"
    :else nil))

(defn- book-created-response
  [book]
  {:status 201
   :headers {"Content-Type" "application/json; charset=utf-8"
             "Location" (str "/books/" (:id book))}
   :body (json/generate-string book)})

(defn- body->string
  "Returns the request body as a string, whether it arrives as a
  string, a byte stream (as ring adapters and ring-mock provide), or
  nil."
  [body]
  (cond
    (nil? body) nil
    (string? body) body
    :else (slurp (java.io.BufferedReader.
                  (java.io.InputStreamReader.
                   body java.nio.charset.StandardCharsets/UTF_8)))))

(defn- wrap-parse-json-body
  "Parses JSON request bodies into keyword-keyed maps. A body that is
  present but not valid JSON (or not a JSON object) yields a 400
  response instead of an unhandled exception."
  [handler]
  (fn [request]
    (let [body (body->string (:body request))
          ;; plain str (not some->>) so that a missing content-type
          ;; header yields "" instead of nil
          content-type (str (some->> (:headers request)
                                     (keep (fn [[k v]]
                                             (when (= "content-type" (str/lower-case (name k))) v)))
                                     first))]
      (if (and (some? body)
               (or (str/includes? content-type "json")
                   (str/starts-with? (str/trim body) "{")))
        (try
          (let [parsed (json/parse-string body true)]
            (if (map? parsed)
              (handler (assoc request :body parsed))
              (json-response {:error "Request body must be a JSON object"} 400)))
          (catch Exception _
            (json-response {:error "Request body is not valid JSON"} 400)))
        (handler request)))))

(defn- wrap-json-exceptions
  "Turns any unhandled exception into a JSON 500 response so that API
  clients never receive an HTML error page. The stack trace is logged
  to stderr."
  [handler]
  (fn [request]
    (try
      (handler request)
      (catch Exception e
        (.printStackTrace e *err*)
        (flush)
        (json-response {:error (str "Internal server error: " (.getMessage e))} 500)))))

(defroutes api-routes
  (GET "/health" []
    (json-response {:status "ok"}))

  (POST "/books" request
    (let [book-params (normalize-book-params (:body request))]
      (if-let [error (validate-book book-params)]
        (json-response {:error error} 400)
        (book-created-response (db/create-book! book-params)))))

  (GET "/books" {{author :author} :params}
    (let [author (when author (str/trim (str author)))]
      (json-response
       (if (str/blank? author)
         (db/all-books)
         (db/books-by-author author)))))

  (GET "/books/:id" [id]
    (if-let [book-id (parse-id id)]
      (if-let [book (db/get-book book-id)]
        (json-response book)
        (json-response {:error "Book not found"} 404))
      (json-response {:error "Book id must be an integer"} 400)))

  (PUT "/books/:id" [id :as request]
    (if-let [book-id (parse-id id)]
      (let [book-params (normalize-book-params (:body request))]
        (if-let [error (validate-book book-params)]
          (json-response {:error error} 400)
          (if-let [book (db/update-book! book-id book-params)]
            (json-response book)
            (json-response {:error "Book not found"} 404))))
      (json-response {:error "Book id must be an integer"} 400)))

  (DELETE "/books/:id" [id]
    (if-let [book-id (parse-id id)]
      (if (db/delete-book! book-id)
        {:status 204}
        (json-response {:error "Book not found"} 404))
      (json-response {:error "Book id must be an integer"} 400)))

  ;; Catch-all so that unknown paths also get a JSON 404.
  (ANY "*" []
    (json-response {:error "Not found"} 404)))

(def app
  (-> api-routes
      wrap-parse-json-body
      ;; keyword-params must sit INSIDE wrap-params so that it
      ;; keywordises the :params map wrap-params has just parsed.
      keyword-params/wrap-keyword-params
      params/wrap-params
      wrap-json-exceptions))
