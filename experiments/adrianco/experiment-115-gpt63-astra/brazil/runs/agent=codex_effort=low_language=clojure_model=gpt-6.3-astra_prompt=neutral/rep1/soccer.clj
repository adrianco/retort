(ns soccer
  (:require [clojure.data.csv :as csv] [clojure.data.json :as json]
            [clojure.java.io :as io] [clojure.string :as s]))

(defn fold [x]
  (-> (java.text.Normalizer/normalize (str x) java.text.Normalizer$Form/NFD)
      s/lower-case (s/replace #"\p{M}" "") s/trim))

(def aliases
  {"vitoria ec" "vitoria" "athletico" "atletico pr"
   "sport club corinthians paulista" "corinthians" "corinthians paulista" "corinthians"
   "sociedade esportiva palmeiras" "palmeiras" "clube de regatas do flamengo" "flamengo"
   "sao paulo futebol clube" "sao paulo" "fortaleza esporte clube" "fortaleza"
   "red bull bragantino" "bragantino" "vasco da gama" "vasco" "sport recife" "sport"
   "atletico mineiro" "atletico mg" "atletico goianiense" "atletico go"
   "athletico pr" "atletico pr" "athletico paranaense" "atletico pr"
   "atletico paranaense" "atletico pr" "botafogo rj" "botafogo"})
(defn team [x]
  (let [n (-> (fold x) (s/replace #"\s*-\s*" " ")
              (s/replace #"^(ec|sc|se|cr) | \(bra\)$" ""))
        k (-> (if (re-matches #"(america|atletico|athletico|botafogo) .." n)
                n (s/replace n #" (ac|al|ap|am|ba|ce|df|es|go|ma|mt|ms|mg|pa|pb|pr|pe|pi|rj|rn|rs|ro|rr|sc|sp|se|to)$" ""))
              (s/replace #" fc$" ""))]
    (aliases k k)))

(defn date [x]
  (if-let [[_ d m y] (re-matches #"(\d\d)/(\d\d)/(\d{4})" x)]
    (str y "-" m "-" d) (first (s/split x #"[ T]"))))

(defn read-table [file f]
  (with-open [r (io/reader (str "data/kaggle/" file ".csv") :encoding "UTF-8")]
    (let [[header & rows] (csv/read-csv r)]
      (mapv #(f (zipmap header %)) rows))))

(def files {"league" "Brasileirao_Matches" "cup" "Brazilian_Cup_Matches"
            "lib" "Libertadores_Matches" "history" "novo_campeonato_brasileiro"
            "extended" "BR-Football-Dataset"})
(defn goal [v] (when (re-matches #"\d+(\.0)?" v) (long (Double/parseDouble v))))
(defn fixture [src r]
  (let [d (date (or (r "datetime") (r "Data") (r "date")))
        c (case src "cup" "Copa do Brasil" "lib" "Libertadores" (or (r "tournament") "Serie A"))
        ;; The last Libertadores row follows the 2022 semifinals but lacks a year.
        y (if (= "NA" d) 2022 (parse-long (or (r "season") (r "Ano") (subs d 0 4))))
        y (if (and (= src "extended") (= y 2021)
                   (neg? (compare d (if (= c "Copa do Brasil") "2021-03-09" "2021-03-01")))) 2020 y)
        round (or (r "round") (r "Rodada"))
        final? (and (= c "Copa do Brasil")
                    (if round (= round ({2012 "6" 2016 "7" 2021 nil} y "8"))
                      (#{"2021-12-16" "2021-12-12" "2022-10-20" "2022-10-13" "2023-09-17" "2023-09-24"} d)))]
    (cond-> {:source src :competition c :season y :date (when-not (= d "NA") d) :round round
             :stage (if final? "final" (r "stage"))
             :home (team (or (r "home_team") (r "Equipe_mandante") (r "home")))
             :away (team (or (r "away_team") (r "Equipe_visitante") (r "away")))
             :home_goal (goal (or (r "home_goal") (r "Gols_mandante")))
             :away_goal (goal (or (r "away_goal") (r "Gols_visitante")))}
      (= src "history") (assoc :arena (r "Arena"))
      (= src "extended") (assoc :details r))))

(defn preferred? [{:keys [source season competition date]}]
  (case source
    "history" (< season 2012)
    "extended" (case competition
                 "Serie A" (> season 2022)
                 "Copa do Brasil" (pos? (compare date "2021-08-06"))
                 true)
    true))
(defn played? [m] (and (:home_goal m) (:away_goal m)))
(defn combined [sources]
  (let [identity-fields (juxt :competition :season :home :away)
        backups (group-by identity-fields (filter played? (concat (sources "extended") (sources "history"))))]
    (mapv (fn [m]
            (let [[backup & more] (when-not (played? m) (backups (identity-fields m)))]
              (if (and backup (empty? more))
                (merge m (select-keys backup [:home_goal :away_goal]) {:scoreSource (:source backup)})
                m)))
          (filter preferred? (mapcat val sources)))))

(def matches
  (delay
    (let [sources (into {} (for [[src file] files]
                             [src (read-table file #(fixture src %))]))]
      (assoc sources nil (combined sources)))))

(def players (delay (read-table "fifa_data"
  #(-> % (dissoc (str \ufeff) "") (update "Overall" parse-long) (update "Potential" parse-long)
       (assoc "clubKey" (team (% "Club")) "nameKey" (fold (% "Name")) "countryKey" (fold (% "Nationality")))))))

(defn page [xs {:keys [limit offset] :or {limit 20 offset 0}}]
  {:total (count xs) :items (vec (take (min limit 100) (drop offset xs)))})
(defn roster [{:keys [name nationality club position minRating] :as opts}]
  (let [n (fold name) country (fold nationality) k (team (or club (:team opts))) p (fold position)]
    (->> @players
         (filter #(and (s/includes? (% "nameKey") n)
                       (or (empty? country) (= country (% "countryKey")))
                       (or (empty? k) (if (:exact opts) (= k (% "clubKey")) (s/includes? (% "clubKey") k)))
                       (>= (% "Overall") (or minRating 0))
                       (case p "" true "forward" (#{"ST" "CF" "LW" "RW" "LF" "RF" "LS" "RS"} (% "Position"))
                             (= p (fold (% "Position"))))))
         (sort-by #(get % "Overall") >)
         (map #(dissoc % "nameKey" "countryKey" "clubKey"))
         (#(page % opts)))))

(def rivals [#{"flamengo" "fluminense" "vasco" "botafogo"}
             #{"palmeiras" "corinthians" "santos" "sao paulo"}
             #{"internacional" "gremio"} #{"cruzeiro" "atletico mg"}
             #{"bahia" "vitoria"} #{"ceara" "fortaleza"} #{"coritiba" "atletico pr"}
             #{"sport" "nautico" "santa cruz"}])
(defn select-games [{:keys [source competition season from to stage derby venue opponent] :as opts}]
  (let [a (some-> (:team opts) team) b (some-> opponent team)
        c (case (fold competition) ("brasileirao" "brasileirao serie a") "serie a"
                "copa libertadores" "libertadores" (fold competition))
        start (some-> from date) end (some-> to date)]
    (filterv
     (fn [{:keys [home away date] :as m}]
       (and (or (nil? season) (= season (:season m)))
            (or (nil? a) (case venue "home" (= a home) "away" (= a away) (or (= home a) (= away a))))
            (or (nil? b) (and (not= a b) (or (= home b) (= away b))))
            (or (empty? c) (= c (fold (:competition m))))
            (or (nil? stage) (= (fold stage) (fold (or (:stage m) (:round m)))))
            (or date (not (or start end)))
            (or (nil? start) (<= (compare start date) 0))
            (or (nil? end) (>= (compare end date) 0))
            (or (not derby) (some #(and (% home) (% away)) rivals))))
     (@matches source))))

(defn ratio [a b] (when (pos? b) (/ (double a) b)))
(defn summary [games]
  (let [ms (filter played? games) n (count ms)]
    {:played n :goalsPerMatch (ratio (reduce + (map #(+ (:home_goal %) (:away_goal %)) ms)) n)
     :homeWinRate (ratio (count (filter #(> (:home_goal %) (:away_goal %)) ms)) n)}))

(defn standings [games venue]
  (let [rows (for [{:keys [home away home_goal away_goal] :as m} games :when (played? m)
                   [side t gf ga] [["home" home home_goal away_goal] ["away" away away_goal home_goal]]
                   :when (or (nil? venue) (= venue side))]
               [t gf ga])
        stats (fn [[t games]]
                (let [n (count games) w (count (filter #(apply > (rest %)) games))
                      d (count (filter #(apply = (rest %)) games))
                      gf (reduce + (map second games)) ga (reduce + (map last games))]
                  {:team t :played n :wins w :draws d :losses (- n w d) :points (+ (* 3 w) d)
                   :goalsFor gf :goalsAgainst ga :difference (- gf ga) :winRate (ratio w n)}))]
    (sort-by (juxt (comp - :points) (comp - :wins) (comp - :difference) (comp - :goalsFor) :team)
             (map stats (group-by first rows)))))

(defn table [ms {:keys [venue order] :as opts}]
  (let [rows (standings ms venue)
        rows (if-let [metric ({"goals" :goalsFor "rate" :winRate} order)]
               (sort-by metric > rows) rows)]
    (page rows opts)))

(defn query [tool {:keys [groupBy order venue] :as opts}]
  (if (= tool "players") (roster opts)
    (let [ms (select-games opts)
          club (some-> (:team opts) team)
          record (fn [games side] (first (filter #(= club (:team %)) (standings games side))))]
      (case tool
        "matches" (merge (summary ms)
                         (when club {:record (record ms venue)})
                         (page (case order
                                 "margin" (sort-by #(abs (- (:home_goal %) (:away_goal %))) > (filter played? ms))
                                 "oldest" (sort-by #(or (:date %) "unknown") ms)
                                 (reverse (sort-by :date ms))) opts))
        "club" (do (when-not club (throw (Exception. "team required")))
                   {:record (record ms venue) :players (roster (assoc opts :exact true))})
        "standings" (table ms opts)
        "analysis"
        (let [groups (case groupBy
                       "season" (group-by :season ms)
                       "competition" (group-by :competition ms)
                       "venue" (do (when-not club (throw (Exception. "venue grouping requires team")))
                                   (group-by #(if (= club (:home %)) "home" "away") ms))
                       {"all" ms})]
          (into (sorted-map)
                (for [[k games] groups]
                  [(str k) (cond-> (summary games) club (assoc :record (record games venue)))])))))))

(def string-field {:type "string"})
(defn choices [& values] (assoc string-field :enum values))
(def common {:limit {:type "integer" :minimum 1 :maximum 100 :default 20}
             :offset {:type "integer" :minimum 0}})
(def filters
  {:team string-field :opponent string-field :season {:type "integer"}
   :venue (choices "home" "away") :derby {:type "boolean"}
   :from string-field :to string-field :stage string-field
   :competition (assoc string-field :description "Serie A (Brasileirão), Serie B, Serie C, Copa do Brasil or Libertadores")
   :source (assoc string-field :enum (keys files) :description "Optional individual CSV. extended includes shots and corners. Omit for combined coverage.")})
(defn tool [n desc props]
  {:name n :description desc :inputSchema {:type "object" :properties props :additionalProperties false}})
(def catalog
  [(tool "matches" "Results and schedules, newest first. Use team and opponent for head-to-head, stage final for finals, derby for selected rivalries. Inclusive ISO dates. Record covers all filtered results."
         (merge common filters {:order (choices "latest" "oldest" "margin")}))
   (tool "standings" "Calculated table for filtered results. Set competition and season for league standings. Venue restricts the side counted. Sort by points, goals scored or win rate."
         (merge common filters {:order (choices "points" "goals" "rate")}))
   (tool "analysis" "Goals per match and home win fraction. Include team for W/D/L and goals. Group by venue with team, season for trends or competition for participation."
         (assoc filters :groupBy (choices "season" "competition" "venue")))
   (tool "club" "Supply team to join its filtered match record to exact FIFA club roster. Season filters matches only." (merge common filters))
   (tool "players" "FIFA snapshot sorted by overall. Partial name and club, nationality e.g. Brazil, position code or forward. Use Club as team in matches or analysis. No individual match scorers available."
         (merge common {:name string-field :club string-field :nationality string-field
                        :position string-field :minRating {:type "integer"}}))])

(defn call-tool [{:keys [name arguments]}]
  (try
    (let [props (some #(when (= name (:name %)) (get-in % [:inputSchema :properties])) catalog)]
      (when-not props (throw (Exception. "Unknown tool")))
      (doseq [[k v] arguments]
        (let [{:keys [type enum minimum maximum]} (props k)]
          (when-not (and (case type "integer" (integer? v) "string" (string? v) "boolean" (boolean? v) false)
                         (or (nil? enum) (some #{v} enum))
                         (or (nil? minimum) (<= minimum v)) (or (nil? maximum) (<= v maximum)))
            (throw (Exception. (str "Invalid argument " k))))))
      {:content [{:type "text" :text (json/write-str (query name arguments) :escape-unicode false)}]})
    (catch Exception e {:isError true :content [{:type "text" :text (.getMessage e)}]})))

(defn respond [{:keys [id method params] :as req}]
  (when (contains? req :id)
    (let [result (case method
                   "initialize" {:protocolVersion (let [v (:protocolVersion params)]
                                                    (if (#{"2024-11-05" "2025-03-26" "2025-06-18" "2025-11-25"} v)
                                                      v "2025-06-18"))
                                 :capabilities {:tools {}} :serverInfo {:name "soccer" :version "1.0.0"}}
                   "ping" {}
                   "tools/list" {:tools catalog}
                   "tools/call" (call-tool params)
                   nil)]
      (merge {:jsonrpc "2.0" :id id}
             (if result {:result result} {:error {:code -32601 :message "Method not found"}})))))

(defn -main [& _]
  (doseq [line (line-seq (java.io.BufferedReader. (io/reader System/in :encoding "UTF-8")))]
    (when-let [response (try (respond (json/read-str line :key-fn keyword))
                             (catch Exception _ {:jsonrpc "2.0" :id nil :error {:code -32700 :message "Parse error"}}))]
      (println (json/write-str response))
      (flush))))
