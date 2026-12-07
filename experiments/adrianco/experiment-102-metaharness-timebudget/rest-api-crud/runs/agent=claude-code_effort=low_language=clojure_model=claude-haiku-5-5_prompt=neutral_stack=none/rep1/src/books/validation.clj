(ns books.validation
  "Input validation and normalisation for book payloads.")

(defn- blank? [s] (or (nil? s) (and (string? s) (= "" (.trim ^String s)))))

(defn- present-string? [v] (and (string? v) (not (blank? v))))

(defn validate-book
  "Validates a parsed JSON body (string keys). Returns {:ok book} with normalised
  keyword-keyed fields, or {:errors {field message}}."
  [body]
  (if-not (map? body)
    {:errors {:body "request body must be a JSON object"}}
    (let [{:strs [title author year isbn]} body
          errors (cond-> {}
                   (not (present-string? title))  (assoc :title "title is required and must be a non-empty string")
                   (not (present-string? author)) (assoc :author "author is required and must be a non-empty string")
                   (and (some? year)
                        (not (and (integer? year) (<= 0 year 9999))))
                   (assoc :year "year must be an integer between 0 and 9999")
                   (and (some? isbn) (not (string? isbn)))
                   (assoc :isbn "isbn must be a string"))]
      (if (seq errors)
        {:errors errors}
        {:ok {:title (.trim ^String title)
              :author (.trim ^String author)
              :year (some-> year long)
              :isbn (some-> isbn not-empty)}}))))
