(ns book-api.db-test
  "Unit tests for the SQLite persistence layer."
  (:require [book-api.db :as db]
            [book-api.fixtures :refer [*db* with-temp-db]]
            [clojure.test :refer [deftest is testing use-fixtures]]))

(use-fixtures :each with-temp-db)

(deftest fresh-db-is-empty
  (is (empty? (db/fetch-books *db*)))
  (is (nil? (db/fetch-book *db* 1))))

(deftest insert-assigns-ids-and-persists
  (let [a (db/insert-book! *db* {:title "Dune" :author "Frank Herbert"
                                 :year 1965 :isbn "978-0441013593"})
        b (db/insert-book! *db* {:title "Emma" :author "Jane Austen"})]
    (is (integer? (:id a)))
    (is (= (+ 1 (:id a)) (:id b)))
    (is (= "Dune" (:title (db/fetch-book *db* (:id a)))))
    (is (= 2 (count (db/fetch-books *db*))))
    ;; optional fields default to nil
    (is (nil? (:year (db/fetch-book *db* (:id b)))))))

(deftest author-filter-is-case-insensitive-substring
  (db/insert-book! *db* {:title "Pride and Prejudice" :author "Jane Austen"})
  (db/insert-book! *db* {:title "Oliver Twist" :author "Charles Dickens"})
  (is (= 1 (count (db/fetch-books *db* "austen"))))
  (is (= 1 (count (db/fetch-books *db* "AUSTEN"))))
  (is (= 1 (count (db/fetch-books *db* "Jane Aust"))))
  (is (= 2 (count (db/fetch-books *db* "e"))))
  (is (= 0 (count (db/fetch-books *db* "nobody"))))
  ;; nil/blank filter returns everything
  (is (= 2 (count (db/fetch-books *db* nil))))
  (is (= 2 (count (db/fetch-books *db* "  ")))))

(deftest author-filter-escapes-like-wildcards
  (db/insert-book! *db* {:title "Discounts" :author "50% Off Store"})
  (db/insert-book! *db* {:title "Other" :author "Plain Author"})
  (db/insert-book! *db* {:title "Third" :author "A_B Books"})
  (db/insert-book! *db* {:title "Fourth" :author "AXB Books"})
  ;; a literal "%" must NOT act as a wildcard matching everything
  (is (= 1 (count (db/fetch-books *db* "%"))))
  (is (= "50% Off Store" (:author (first (db/fetch-books *db* "%")))))
  ;; "_" must not match any single character either
  (is (= 1 (count (db/fetch-books *db* "a_b"))))
  (is (= "A_B Books" (:author (first (db/fetch-books *db* "a_b"))))))

(deftest update-replaces-and-reports-missing
  (let [book (db/insert-book! *db* {:title "Old" :author "Author"
                                    :year 1900 :isbn "x"})]
    (let [updated (db/update-book! *db* (:id book)
                                   {:title "New" :author "Author Jr."})]
      (is (= "New" (:title updated)))
      (is (= "Author Jr." (:author updated)))
      ;; omitted fields become NULL (full replacement)
      (is (nil? (:year updated)))
      (is (nil? (:isbn updated))))
    (is (nil? (db/update-book! *db* 999999 {:title "x" :author "y"})))))

(deftest delete-reports-missing
  (let [book (db/insert-book! *db* {:title "Gone" :author "Soon"})]
    (is (true? (db/delete-book! *db* (:id book))))
    (is (nil? (db/fetch-book *db* (:id book))))
    (is (false? (db/delete-book! *db* (:id book))))
    (is (false? (db/delete-book! *db* 999999)))))
