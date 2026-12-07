(ns book-api.handlers
  "Ring handlers for the book collection API.

  (route-handlers db) builds the handler map; book-api.core wires the
  handlers into Compojure routes. All responses are Ring maps carrying a
  JSON body; errors are {\"error\": message} with a 4xx/5xx status."
  (:require [book-api.db :as db]
            [cheshire.core :as json]
            [clojure.string :as str]))

(defn json-response
  "Ring response map with a Cheshire-encoded JSON body."
  ([body] (json-response 200 body))
  ([status body]
   {:status status
    :headers {"Content-Type" "application/json"}
    :body (json/generate-string body)}))

(defn error-response
  "JSON error response: {\"error\": message}."
  [status message]
  (json-response status {:error message}))

(defn- book-json
  "Project a db row (keyword keys) onto the public book shape."
  [{:keys [id title author year isbn]}]
  {:id id :title title :author author :year year :isbn isbn})

(defn- parse-id
  "Parse a path id segment; nil when it is not a non-negative integer."
  [s]
  (when (re-matches #"\d+" (str s))
    (Long/parseLong (str s))))

(defn- validated-book
  "Validate a parsed request payload. Returns {:ok book-map} or
  {:error message}. title and author are required and non-blank; year must
  be an integer when present (absent or null means no year); isbn is
  optional and stored as given."
  [payload]
  (let [title (:title payload)
        author (:author payload)
        year (:year payload)]
    (cond
      (not (map? payload))
      {:error "request body must be a JSON object"}

      (or (nil? title) (str/blank? (str title)))
      {:error "title is required"}

      (or (nil? author) (str/blank? (str author)))
      {:error "author is required"}

      (and year (not (integer? year)))
      {:error "year must be an integer"}

      :else
      {:ok {:title (str title)
            :author (str author)
            :year year
            :isbn (:isbn payload)}})))

(defn route-handlers
  "Build the API handlers, bound to a clojure.java.jdbc db spec."
  [db]
  {:health
   (fn health [_request]
     (json-response {:status "ok"}))

   :list-books
   (fn list-books [author]
     (json-response (map book-json (db/list-books db author))))

   :create-book
   (fn create-book [request]
     (let [{:keys [ok error]} (validated-book (:parsed-body request))]
       (if error
         (error-response 400 error)
         (let [id (db/insert-book! db ok)
               book (db/get-book db id)]
           (-> (json-response 201 (book-json book))
               (assoc-in [:headers "Location"] (str "/books/" id)))))))

   :get-book
   (fn get-book [id]
     (if-let [n (parse-id id)]
       (if-let [book (db/get-book db n)]
         (json-response (book-json book))
         (error-response 404 (str "book " n " not found")))
       (error-response 400 "book id must be an integer")))

   :update-book
   (fn update-book [id request]
     (if-let [n (parse-id id)]
       (let [{:keys [ok error]} (validated-book (:parsed-body request))]
         (cond
           error (error-response 400 error)
           (db/update-book! db n ok)
           (json-response (book-json (db/get-book db n)))
           :else
           (error-response 404 (str "book " n " not found"))))
       (error-response 400 "book id must be an integer")))

   :delete-book
   (fn delete-book [id]
     (if-let [n (parse-id id)]
       (if (db/delete-book! db n)
         {:status 204}
         (error-response 404 (str "book " n " not found")))
       (error-response 400 "book id must be an integer")))

   :not-found
   (fn not-found [request]
     (error-response 404
                     (str "no route for " (name (:request-method request))
                          " " (:uri request))))})