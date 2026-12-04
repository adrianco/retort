;; Context block
;; File:    src/soccer/normalize.clj
;; Purpose: Pure helpers. Canonicalise Brazilian team names (state suffixes,
;;          parenthetical notes, accents, known aliases) and parse the date,
;;          integer and search-key formats found in the CSV datasets.
;; Used by: soccer.data (loading), soccer.query (user input matching)
(ns soccer.normalize
  (:require [clojure.string :as str])
  (:import [java.text Normalizer Normalizer$Form]
           [java.time LocalDate DateTimeException]))

(def ambiguous-bases
  "Club base names shared by several states; the state suffix is kept for these."
  #{"atletico" "america"})

(def aliases
  "Long/alternate club names mapped to the canonical key (keys are search-keys)."
  {"sport club corinthians paulista"  "corinthians"
   "sociedade esportiva palmeiras"    "palmeiras"
   "clube de regatas do flamengo"     "flamengo"
   "sao paulo futebol clube"          "sao paulo"
   "gremio foot ball porto alegrense" "gremio"
   "gremio foot ball"                 "gremio"
   "club athletico paranaense"        "athletico"
   "athletico paranaense"             "athletico"
   "atletico paranaense"              "athletico"
   "esporte clube bahia"              "bahia"
   "clube atletico mineiro"           "atletico-mg"
   "atletico mineiro"                 "atletico-mg"
   "atletico goianiense"              "atletico-go"
   "sport recife"                     "sport"
   "bragantino"                       "red bull bragantino"
   "vasco da gama"                    "vasco"})

(defn strip-bom
  "Removes a UTF-8 byte-order mark if present."
  [s]
  (str/replace (or s "") "\uFEFF" ""))

(defn strip-accents
  "Removes diacritics: \"São Paulo\" -> \"Sao Paulo\"."
  [s]
  (-> (Normalizer/normalize (str s) Normalizer$Form/NFD)
      (str/replace #"\p{InCombiningDiacriticalMarks}+" "")))

(defn search-key
  "Lowercase ASCII, alphanumerics separated by single spaces. Used for free-text matching."
  [s]
  (-> (strip-accents (or s ""))
      str/lower-case
      (str/replace #"[^a-z0-9]+" " ")
      str/trim))

(def final-aliases
  "Applied to the finished key, so one club spelled two ways in the sources maps to one key."
  {"atletico-pr" "athletico"})

(def ^:private paren-note #"\s*\([^)]*\)")
(def ^:private hyphen-state #"^(.*?)\s*-\s*([A-Z]{2,3})$")   ; "Palmeiras-SP"
(def ^:private spaced-state #"^(.*?)\s+([A-Z]{2})$")         ; "Botafogo RJ"

(defn- split-state
  "[base-name state-or-nil] for a raw name with an optional state suffix."
  [s]
  (let [[_ base st] (or (re-matches hyphen-state s) (re-matches spaced-state s))]
    [(or base s) st]))

(defn- strip-affixes
  "Removes club-type affixes that vary between sources: 'EC Juventude', 'Fortaleza FC'."
  [k]
  (-> k (str/replace #"^ec " "") (str/replace #" fc$" "")))

(defn team-key
  "Canonical key for a raw team name, or nil when blank.
  Handles 'Palmeiras-SP', 'Botafogo RJ', 'Nacional (URU)', 'Fortaleza FC',
  'Sport Club Corinthians Paulista', 'Atlético-MG' (state kept for ambiguous
  names), and accent/case differences."
  [raw]
  (when-not (str/blank? raw)
    (let [cleaned        (str/trim (str/replace raw paren-note ""))
          [base state]   (split-state cleaned)
          norm           (strip-affixes (search-key base))
          norm           (get aliases norm norm)
          key            (cond (str/blank? norm) nil
                               (and state (ambiguous-bases norm))
                               (str norm "-" (str/lower-case state))
                               :else norm)]
      (when key (get final-aliases key key)))))

(defn team-display
  "Human-readable form of a canonical team key, e.g. \"sao paulo\" -> \"Sao Paulo\"."
  [k]
  (when k
    (if-let [[_ base st] (re-matches #"(.*)-([a-z]{2})" k)]
      (str (team-display base) "-" (str/upper-case st))
      (->> (str/split k #" ")
           (map str/capitalize)
           (str/join " ")))))

(defn parse-date
  "Parses 'YYYY-MM-DD', 'YYYY-MM-DD HH:MM:SS' and 'DD/MM/YYYY'. Returns nil if unparseable."
  [raw]
  (let [s (str/trim (or raw ""))]
    (try
      (cond
        (re-matches #"\d{4}-\d{2}-\d{2}(?:[ T].*)?" s)
        (LocalDate/parse (subs s 0 10))

        (re-matches #"\d{2}/\d{2}/\d{4}" s)
        (let [[d m y] (str/split s #"/")]
          (LocalDate/of (parse-long y) (parse-long m) (parse-long d)))

        :else nil)
      (catch DateTimeException _ nil))))

(defn parse-int
  "Parses integers, including float-formatted ones such as \"3.0\". Nil if not numeric."
  [raw]
  (let [s (str/trim (str raw))]
    (when (re-matches #"-?\d+(\.\d+)?" s)
      (long (Double/parseDouble s)))))

(defn blank->nil [s]
  (let [t (some-> s str/trim)]
    (when-not (str/blank? t) t)))
