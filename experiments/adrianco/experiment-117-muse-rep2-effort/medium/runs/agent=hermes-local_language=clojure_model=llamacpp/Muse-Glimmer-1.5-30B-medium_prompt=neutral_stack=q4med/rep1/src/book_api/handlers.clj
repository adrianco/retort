(ns book-api.handlers
  (:require [cheshire.core :as json]
            [clojure.string :as str]
            [book-api.db :as db]))

(defn json-response [status data]
  {:status status
   :headers {"Content-Type" "application/json"}
   :body (json/generate-string data)})

(defn error-response [status message]
  (json-response status {"error" message}))

(defn blank? [v]
  (or (nil? v) (not (string? v)) (str/blank? v)))

(defn parse-id [id]
  (try (Long/parseLong (str id))
       (catch Exception _ nil)))

(defn validate-book [body]
  (cond
    (not (map? body))
    {:error "Request body must be a JSON object"}

    (blank? (:title body))
    {:error "title is required"}

    (not (string? (:title body)))
    {:error "title must be a string"}

    (blank? (:author body))
    {:error "author is required"}

    (not (string? (:author body)))
    {:error "author must be a string"}

    (and (some? (:year body)) (not (integer? (:year body))))
    {:error "year must be an integer"}

    (and (some? (:isbn body)) (not (string? (:isbn body))))
    {:error "isbn must be a string"}

    :else
    {:book {:title (:title body)
            :author (:author body)
            :year (:year body)
            :isbn (:isbn body)}}))

(defn handle-health [_request]
  (json-response 200 {"status" "ok"}))

(defn handle-create [spec request]
  (let [{:keys [book error]} (validate-book (:body request))]
    (if error
      (error-response 400 error)
      (let [created (db/insert-book! spec book)]
        (-> (json-response 201 created)
            (assoc-in [:headers "Location"] (str "/books/" (:id created))))))))

(defn handle-list [spec request]
  ;; :params may be keywordized by middleware; check both key forms.
  (let [author (or (:author (:params request)) (get (:params request) "author"))]
    (json-response 200 (db/list-books spec author))))

(defn handle-get [spec id _request]
  (let [parsed (parse-id id)]
    (if-not parsed
      (error-response 404 "Book not found")
      (if-let [book (db/get-by-id spec parsed)]
        (json-response 200 book)
        (error-response 404 "Book not found")))))

(defn handle-update [spec id request]
  (let [{:keys [book error]} (validate-book (:body request))]
    (cond
      error (error-response 400 error)
      (nil? (parse-id id)) (error-response 404 "Book not found")
      (not (db/update-book! spec (parse-id id) book))
      (error-response 404 "Book not found")
      :else (json-response 200 (db/get-by-id spec (parse-id id))))))

(defn handle-delete [spec id _request]
  (let [parsed (parse-id id)]
    (if (and parsed (db/delete-book! spec parsed))
      {:status 204 :headers {} :body ""}
      (error-response 404 "Book not found"))))
