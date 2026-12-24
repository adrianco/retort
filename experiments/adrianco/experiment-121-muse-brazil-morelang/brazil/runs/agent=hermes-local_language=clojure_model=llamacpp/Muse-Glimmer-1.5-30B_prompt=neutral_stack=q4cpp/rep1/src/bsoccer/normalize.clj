;; Team-name normalization: accent stripping, state-suffix removal,
;; parenthetical removal, and known full-name aliases, so "Palmeiras-SP",
;; "Palmeiras" and "Sociedade Esportiva Palmeiras" all match.
(ns bsoccer.normalize
  (:require [clojure.string :as str])
  (:import [java.text Normalizer Normalizer$Form]))

(defn strip-accents [^String s]
  (let [n (Normalizer/normalize s Normalizer$Form/NFD)]
    (str/replace n #"\p{M}" "")))

;; Full official names -> short canonical name.
(def aliases
  {"sport club corinthians paulista" "corinthians"
   "sociedade esportiva palmeiras" "palmeiras"
   "fluminense football club" "fluminense"
   "botafogo de futebol e regatas" "botafogo"
   "botafogo fr" "botafogo"
   "sao paulo futebol clube" "sao paulo"
   "atletico mineiro" "atletico-mg"
   "club atletico mineiro" "atletico-mg"
   "atletico paranaense" "atletico-pr"
   "club athletico paranaense" "atletico-pr"
   "flamengo" "flamengo"
   "santos fc" "santos"
   "santos futebol clube" "santos"
   "gremio" "gremio"
   "gremio foot-ball porto-alegrense" "gremio"
   "sao paulo fc" "sao paulo"
   "cruzeiro esporte clube" "cruzeiro"
   "vasco da gama" "vasco"
   "clube de regatas vasco da gama" "vasco"
   "internacional" "internacional"
   "sport club internacional" "internacional"
   "fortaleza esporte clube" "fortaleza"
   "sport club do recife" "sport recife"
   "sport recife" "sport recife"
   "esporte clube vitoria" "vitoria"
   "coritiba foot ball club" "coritiba"
   "athletico paranaense" "atletico-pr"
   "athletico" "atletico-pr"
   "sport" "sport recife"
   "sao paulo" "sao paulo"})

(defn- remove-parenthetical [s]
  (str/replace s #"\(.*?\)" ""))

(defn- remove-state-suffix
  "Removes trailing ' - SP', '-SP' or ' SP' (two-letter state code) suffixes."
  [s]
  (let [s (str/trim (remove-parenthetical s))]
    (cond
      (re-find #"\s*-\s*[A-Za-z]{2}$" s) (str/trim (str/replace s #"\s*-\s*[A-Za-z]{2}$" ""))
      (re-find #"\s+[A-Za-z]{2}$" s)     (str/trim (str/replace s #"\s+[A-Za-z]{2}$" ""))
      :else s)))

(defn team-key
  "Canonical comparison key for a team name (any spelling variant)."
  [name]
  (when (and name (not (str/blank? name)))
    (let [base (-> name strip-accents str/lower-case remove-state-suffix
                   (str/replace #"\s+" " ") str/trim)]
      (get aliases base base))))

(defn display-name
  "Human-friendly team name: accents preserved, state suffix removed."
  [name]
  (when (and name (not (str/blank? name)))
    (str/trim (remove-state-suffix (str/trim name)))))

(defn parse-int
  "Tolerant integer parse: accepts \"3\", \"3.0\", \" 3 \"; nil otherwise."
  [v]
  (when (and v (not (str/blank? (str v))))
    (try (let [d (Double/parseDouble (str/trim (str v)))]
           (if (== d (Math/floor d)) (long d) nil))
         (catch Exception _ nil))))

(defn parse-date
  "Parses ISO (yyyy-MM-dd, yyyy-MM-dd HH:mm:ss) and Brazilian (dd/MM/yyyy) dates."
  [v]
  (when (and v (not (str/blank? (str v))))
    (let [s (str/trim (str v))]
      (try (java.time.LocalDate/parse (subs s 0 10))
           (catch Exception _
             (try (let [[d m y] (map parse-int (str/split s #"/"))]
                    (when (and d m y) (java.time.LocalDate/of y m d)))
                  (catch Exception _ nil)))))))
