(ns brazilian-soccer.data-test
  (:require [clojure.test :refer [deftest is testing]]
            [brazilian-soccer.data :as data]
            [brazilian-soccer.support :refer [real-dataset]]))

(def ^:private ds (delay @real-dataset))

(deftest given-data-directory-when-loaded-then-all-six-files-are-parsed
  ;; Given the Kaggle directory in the project
  ;; When the dataset is loaded
  ;; Then every match file and the player file contributed rows
  (let [sources (:sources @ds)]
    (doseq [f ["Brasileirao_Matches.csv" "Brazilian_Cup_Matches.csv"
               "Libertadores_Matches.csv" "BR-Football-Dataset.csv"
               "novo_campeonato_brasileiro.csv" "fifa_data.csv"]]
      (is (pos? (get sources f 0)) (str "no rows parsed from " f)))))

(deftest given-player-file-when-loaded-then-every-player-has-a-name
  ;; Given the FIFA file has 18,207 player rows
  (is (= 18207 (count (:players @ds))))
  (is (every? :name (:players @ds))))

(deftest given-all-sources_when-loaded-then-every-competition-is-represented
  (let [comps (set (map :competition (:matches @ds)))]
    (is (= #{:brasileirao-a :brasileirao-b :brasileirao-c :copa-do-brasil :libertadores}
           comps))))

(deftest given-matches-when-loaded-then-scores-are-non-negative-integers
  ;; Libertadores and BR-Football store scores as strings or floats; they must
  ;; come out as integers
  (is (every? #(and (integer? (:home-goals %)) (<= 0 (:home-goals %))) (:matches @ds)))
  (is (every? #(and (integer? (:away-goals %)) (<= 0 (:away-goals %))) (:matches @ds))))

(deftest given-overlapping-files_when-loaded-then-no-duplicate-fixtures
  ;; Given the 2012-2019 Brasileirão appears in two files, and BR-Football dates
  ;; can be one day off from the curated file
  ;; Then no ordered pairing appears twice within a day of itself
  (let [dupes (->> (:matches @ds)
                   (group-by (juxt :competition
                                   #(get-in % [:home :base]) #(get-in % [:away :base])))
                   vals
                   (filter #(> (count %) 1))
                   (filter (fn [ms]
                             (some (fn [[a b]]
                                     (<= (Math/abs (.between java.time.temporal.ChronoUnit/DAYS (:date a) (:date b)))
                                         1))
                                   (for [a ms b ms :when (not (identical? a b))] [a b])))))]
    (is (empty? dupes) (str "duplicate fixtures: " (count dupes)))))

(deftest given-state-suffixes_when-loaded-then-atletico-clubs-stay-distinct
  ;; Given Atlético-MG and Atlético-GO both appear in the Brasileirão data
  (let [states (set (for [m (:matches @ds)
                          :when (= "atletico" (get-in m [:home :base]))]
                      (get-in m [:home :state])))]
    (testing "both states are recorded rather than merged away"
      (is (contains? states "MG"))
      (is (contains? states "GO")))))

(deftest given-missing-directory_when-loaded-then-clear-error
  (let [e (try (data/load-dataset "no/such/dir") nil
               (catch clojure.lang.ExceptionInfo e e))]
    (is (some? e))
    (is (re-find #"Data file not found" (ex-message e)))))

(deftest given-league-rows_when-loaded-then-clubs-with-a-dominant-state-carry-it
  ;; Given Flamengo rows from BR-Football that carry no state
  ;; Then after loading every league row for Flamengo has a state, so one club
  ;; does not split into "Flamengo" and "Flamengo-RJ" in the tables
  (let [rows (for [m (:matches @ds)
                   :when (#{:brasileirao-a :brasileirao-b :brasileirao-c} (:competition m))
                   s [:home :away]
                   :let [t (get m s)]
                   :when (= "flamengo" (:base t))]
               t)]
    (is (pos? (count rows)))
    (is (every? :state rows))))
