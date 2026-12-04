(ns books.validation
  "Input validation and normalisation for book payloads.")

(defn- blank? [s]
  (or (nil? s) (and (string? s) (empty? (.trim ^String s)))))

(defn validate-book
  "Validates a parsed JSON book payload (a map with keyword keys).
  Returns {:ok book} with a normalised book map, or {:errors [msg ...]}."
  [m]
  (let [{:keys [title author year isbn]} m
        errors (cond-> []
                 (not (string? title))  (conj "title is required")
                 (and (string? title) (blank? title)) (conj "title is required")
                 (not (string? author)) (conj "author is required")
                 (and (string? author) (blank? author)) (conj "author is required")
                 (and (some? year) (not (integer? year))) (conj "year must be an integer")
                 (and (some? isbn) (not (string? isbn))) (conj "isbn must be a string"))]
    (if (seq errors)
      {:errors (vec (distinct errors))}
      {:ok {:title  (.trim ^String title)
            :author (.trim ^String author)
            :year   year
            :isbn   (when (some? isbn) (.trim ^String isbn))}})))
