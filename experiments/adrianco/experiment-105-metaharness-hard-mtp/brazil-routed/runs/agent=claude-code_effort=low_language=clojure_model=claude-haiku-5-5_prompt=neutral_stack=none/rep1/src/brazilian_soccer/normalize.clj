(ns brazilian-soccer.normalize
  "Text, team-name, competition and date normalization.

  The source files disagree about naming: state suffixes (\"Palmeiras-SP\"),
  accents (\"Grêmio\"), full club names (\"Sport Club Corinthians Paulista\") and
  parenthetical notes (\"Nacional (URU)\"). Every comparison in the server goes
  through `parse-team`, `parse-competition` and `parse-date` so that lookups
  behave the same regardless of which file a row came from."
  (:require [clojure.string :as str])
  (:import (java.text Normalizer Normalizer$Form)
           (java.time LocalDate)
           (java.time.format DateTimeFormatter)))

(defn strip-accents
  "Removes combining diacritical marks: \"São Paulo\" -> \"Sao Paulo\"."
  [s]
  (str/replace (Normalizer/normalize s Normalizer$Form/NFD) #"\p{M}+" ""))

(defn fold
  "Matching form of `s`: accent-free, lower-cased, trimmed, single-spaced.
  nil and blank input both fold to the empty string."
  [s]
  (-> (or s "")
      strip-accents
      str/lower-case
      str/trim
      (str/replace #"\s+" " ")))

(defn blank->nil
  "Trimmed `s`, or nil when `s` is nil or blank."
  [s]
  (when-not (str/blank? s)
    (str/trim s)))

(def ^:private uf-codes
  "Brazilian state codes (lower-case). Used to recognise a trailing state in
  any spelling: \"Botafogo RJ\", \"Botafogo-RJ\", \"Botafogo - RJ\"."
  #{"ac" "al" "ap" "am" "ba" "ce" "df" "es" "go" "ma" "mg" "ms" "mt" "pa" "pb"
    "pe" "pi" "pr" "rj" "rn" "ro" "rr" "rs" "sc" "se" "sp" "to"})

(def ^:private trailing-code
  #"^(.*?)[\s-]+([A-Za-z]{2})$")

(def ^:private club-noise
  "Tokens that vary between sources without changing the club (FC, EC, Clube...)."
  #{"fc" "ec" "sc" "ac" "afc" "clube" "esporte" "futebol" "regatas" "sociedade"
    "de" "da" "do" "dos" "das"})

(def ^:private aliases
  "Canonical name -> canonical base. A vector value [base state] also pins the
  state, for long names that identify one club (Atlético Mineiro is MG)."
  {"sport club corinthians paulista" "corinthians"
   "corinthians paulista"            "corinthians"
   "vasco"                           "vasco gama"
   "red bull bragantino"             "bragantino"
   "athletico paranaense"            ["athletico" "PR"]
   "atletico paranaense"             ["athletico" "PR"]
   "atletico mineiro"                ["atletico" "MG"]
   "atletico goianiense"             ["atletico" "GO"]
   "sport recife"                    ["sport" "PE"]})

(def ^:private state-aliases
  "[base state] pairs whose name is spelled differently in the source."
  {["atletico" "PR"] "athletico"})

(defn- canonical-name
  "Folded name with club-noise tokens removed. Falls back to the folded name when
  removal would leave nothing."
  [s]
  (let [folded (fold s)
        kept (remove club-noise (str/split folded #" "))]
    (if (seq kept)
      (str/join " " kept)
      folded)))

(defn- resolve-identity [canonical state]
  (let [target (get aliases canonical canonical)
        [base pinned] (if (vector? target) target [target nil])
        state (or state pinned)]
    {:base  (get state-aliases [base state] base)
     :state state}))

(defn parse-team
  "Parses a raw club name into {:base :state :name}.

  - :base  canonical folded name used for matching (\"palmeiras\", \"vasco gama\")
  - :state two-letter state code when the source carried one (\"SP\"), else nil
  - :name  display name without the state suffix (\"Palmeiras\")

  Parenthetical notes are dropped. Returns nil for blank input."
  [raw]
  (when-let [cleaned (blank->nil raw)]
    (let [without-notes (str/trim (str/replace cleaned #"\([^)]*\)" ""))
          [_ before code] (re-matches trailing-code without-notes)
          uf? (and code (uf-codes (str/lower-case code)))
          name-part (str/trim (if uf? before without-notes))
          state (when uf? (str/upper-case code))
          {:keys [base state]} (resolve-identity (canonical-name name-part) state)]
      {:base  base
       :state state
       :name  name-part})))

(defn with-state
  "Fills in the state of a parsed team from a separate UF column when the
  name itself carried no suffix."
  [team uf]
  (if (and team (nil? (:state team)) (blank->nil uf))
    (assoc team :state (str/upper-case (str/trim uf)))
    team))

(defn team-key
  "Stable grouping key: \"atletico-mg\" when a state is known, else \"atletico\"."
  [{:keys [base state]}]
  (if state
    (str base "-" (str/lower-case state))
    base))

(defn team-label
  "Human-readable team label, e.g. \"Palmeiras-SP\" or \"Nacional\"."
  [{:keys [name state]}]
  (if state
    (str name "-" state)
    name))

(def competitions
  "Canonical competition keywords, display labels and folded aliases."
  {:brasileirao-a {:label "Brasileirão Série A"
                   :aliases ["brasileirao" "brasileirao a" "brasileirao serie a"
                             "campeonato brasileiro" "serie a"]}
   :brasileirao-b {:label "Brasileirão Série B"
                   :aliases ["brasileirao b" "brasileirao serie b" "serie b"]}
   :brasileirao-c {:label "Brasileirão Série C"
                   :aliases ["brasileirao c" "brasileirao serie c" "serie c"]}
   :copa-do-brasil {:label "Copa do Brasil"
                    :aliases ["copa do brasil" "copa brasil" "brazilian cup" "cup"]}
   :libertadores {:label "Copa Libertadores"
                  :aliases ["libertadores" "copa libertadores" "copa libertadores da america"]}})

(defn parse-competition
  "Maps a free-text competition name to its keyword, or nil when unknown."
  [raw]
  (when-let [f (blank->nil (fold (str/replace (or raw "") #"[-_]" " ")))]
    (some (fn [[k {:keys [aliases label]}]]
            (when (some #{f} (conj aliases (fold label)))
              k))
          competitions)))

(defn competition-label [k]
  (get-in competitions [k :label] (name k)))

(defn parse-date
  "Parses ISO (\"2023-09-24\", \"2012-05-19 18:30:00\") or Brazilian (\"29/03/2003\")
  dates. Returns nil for anything else."
  [raw]
  (when-let [s (blank->nil raw)]
    (try
      (cond
        (re-matches #"\d{4}-\d{2}-\d{2}.*" s) (LocalDate/parse (subs s 0 10))
        (re-matches #"\d{2}/\d{2}/\d{4}" s) (LocalDate/parse s (DateTimeFormatter/ofPattern "dd/MM/yyyy"))
        :else nil)
      (catch Exception _ nil))))

(defn parse-integer
  "Parses integers that may be written as floats (\"2\", \"2.0\"). nil on failure."
  [raw]
  (when-let [s (blank->nil raw)]
    (try
      (long (Double/parseDouble s))
      (catch NumberFormatException _ nil))))
