(ns brazilian-soccer.normalize
  "Normalization helpers for team names, dates and numbers.

  Team names in the datasets appear as \"Palmeiras-SP\", \"Palmeiras\",
  \"Sport Club Corinthians Paulista\", \"Nacional (URU)\", \"São Paulo\" and
  \"Sao Paulo\". A parsed team has:
    :name  display name without state suffix or parenthetical notes
    :base  folded key used for matching (accents/case/punctuation removed,
           well-known long names aliased to their short form)
    :state upper-case state/country code when the source gave one, else nil."
  (:require [clojure.string :as str])
  (:import [java.text Normalizer Normalizer$Form]
           [java.time LocalDate]
           [java.time.format DateTimeFormatter]))

(def ^:private aliases
  "Folded club name -> [base state]. Covers long official names and older or
  alternative short names that appear in only some of the datasets."
  {"sport club corinthians paulista" ["corinthians" "SP"]
   "sociedade esportiva palmeiras" ["palmeiras" "SP"]
   "clube de regatas do flamengo" ["flamengo" "RJ"]
   "sao paulo futebol clube" ["sao paulo" "SP"]
   "gremio foot ball porto alegrense" ["gremio" "RS"]
   "sport club internacional" ["internacional" "RS"]
   "clube atletico mineiro" ["atletico" "MG"]
   "atletico mineiro" ["atletico" "MG"]
   "atletico goianiense" ["atletico" "GO"]
   "club athletico paranaense" ["athletico" "PR"]
   "athletico paranaense" ["athletico" "PR"]
   "atletico paranaense" ["athletico" "PR"]
   "santos futebol clube" ["santos" "SP"]
   "fluminense football club" ["fluminense" "RJ"]
   "vasco" ["vasco da gama" "RJ"]
   "red bull bragantino" ["bragantino" "SP"]
   "sport recife" ["sport" "PE"]})

(def ^:private club-type-tokens
  "Club-type abbreviations that look like state codes but are not (\"Fortaleza FC\", \"Sao Paulo FC\").
  SC is a real state code (Santa Catarina), so it is not listed here."
  #{"FC" "EC" "CR" "SE" "AC"})

(def ^:private leading-club-prefixes
  "Club-type tokens that appear before a name in some sources (\"EC Bahia\", \"CR Flamengo\")."
  #{"ec" "cr" "se" "ac" "sc"})

(defn- canonical-base
  "Applies cross-state rules: the Paranaense club is \"Atlético-PR\" in some files and \"Athletico\" in others."
  [base state]
  (if (and (= base "atletico") (= state "PR")) "athletico" base))

(defn- strip-club-affixes
  "Drops leading club-type tokens and a trailing \"FC\" when more than one token remains."
  [folded]
  (let [toks (str/split folded #" ")
        toks (if (and (> (count toks) 1) (leading-club-prefixes (first toks))) (rest toks) toks)
        toks (if (and (> (count toks) 1) (= "fc" (last toks))) (butlast toks) toks)]
    (str/join " " toks)))

(defn strip-accents
  "Removes diacritics: \"São Paulo\" -> \"Sao Paulo\"."
  [s]
  (str/replace (Normalizer/normalize (str s) Normalizer$Form/NFD) #"\p{M}" ""))

(defn fold
  "Canonical comparison key: no accents, lower case, only [a-z0-9] separated by single spaces."
  [s]
  (-> (strip-accents (str s))
      str/lower-case
      (str/replace #"[^a-z0-9]+" " ")
      str/trim))

(defn parse-team
  "Parses a raw team string into {:name :base :state}. Never throws; blank input gives an empty base.
  State comes from a suffix (\"Palmeiras-SP\", \"America MG\", \"Nacional (URU)\") or from the alias table."
  [raw]
  (let [s (str/trim (str raw))
        suffix-state (or (second (re-find #"[-–]\s*([A-Za-z]{2,3})\s*$" s))
                         (second (re-find #"\(\s*([A-Za-z]{2,3})\s*\)\s*$" s))
                         (let [[_ st] (re-find #"\s([A-Z]{2})$" s)]
                           (when-not (contains? club-type-tokens st) st)))
        nm (-> s
               (str/replace #"\s*\([^)]*\)" "")
               (str/replace #"\s*[-–]\s*[A-Za-z]{2,3}\s*$" "")
               (str/replace #"\s[A-Z]{2}$" "")
               str/trim)
        folded (fold nm)
        stripped (strip-club-affixes folded)
        [alias-base alias-state] (or (get aliases folded) (get aliases stripped))
        base (or alias-base stripped)
        state (some-> (or suffix-state alias-state) str/upper-case)]
    {:name nm
     :base (canonical-base base state)
     :state state}))

(def ^:private iso-date (DateTimeFormatter/ofPattern "yyyy-MM-dd"))
(def ^:private br-date (DateTimeFormatter/ofPattern "dd/MM/yyyy"))

(defn parse-date
  "Parses \"2012-05-19 18:30:00\", \"2023-09-24\" or \"29/03/2003\" into a LocalDate; nil when unrecognised."
  [raw]
  (let [s (str/trim (str raw))]
    (try
      (cond
        (re-matches #"\d{4}-\d{2}-\d{2}.*" s) (LocalDate/parse (subs s 0 10) iso-date)
        (re-matches #"\d{2}/\d{2}/\d{4}" s) (LocalDate/parse s br-date)
        :else nil)
      (catch Exception _ nil))))

(defn parse-int
  "Parses integers and decimal strings such as \"2\" or \"1.0\". Returns nil for blank or non-numeric input (e.g. \"NA\")."
  [raw]
  (let [s (str/trim (str raw))]
    (when-not (str/blank? s)
      (try
        (long (Math/round (Double/parseDouble s)))
        (catch NumberFormatException _ nil)))))
