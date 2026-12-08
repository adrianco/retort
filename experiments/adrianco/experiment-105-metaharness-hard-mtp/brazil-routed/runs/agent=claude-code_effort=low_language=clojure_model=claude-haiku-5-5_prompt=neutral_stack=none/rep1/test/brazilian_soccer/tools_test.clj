(ns brazilian-soccer.tools-test
  "MCP tool behaviour against the real dataset: argument handling, formatted
  output, error reporting and the response-time budgets from the spec."
  (:require [clojure.test :refer [deftest is testing]]
            [clojure.string :as str]
            [brazilian-soccer.tools :as tools]
            [brazilian-soccer.support :refer [real-dataset]]))

(defn- text-of [result] (-> result :content first :text))

(defn- call [tool args]
  (tools/call-tool @real-dataset tool args))

(deftest given-server_when-listing-tools-then-every-tool-has-a-schema
  (let [specs (tools/tool-list)]
    (is (= #{"search_matches" "team_record" "head_to_head" "standings"
             "league_stats" "compare_seasons" "search_players"}
           (set (map :name specs))))
    (doseq [s specs]
      (is (= "object" (get-in s [:inputSchema :type])) (:name s))
      (is (string? (:description s)) (:name s)))))

(deftest given-flamengo_and_fluminense_when-head-to-head-then-fla-flu-summary
  ;; Given the spec's example question
  ;; When the head-to-head tool is called
  ;; Then the answer names both clubs with the record and recent matches
  (let [r (call "head_to_head" {:team_a "Flamengo" :team_b "Fluminense"})
        text (text-of r)]
    (is (false? (:isError r)))
    (is (str/includes? text "head-to-head"))
    (is (str/includes? text "Recent matches:"))
    (is (re-find #"\d{4}-\d{2}-\d{2}: " text))))

(deftest given-palmeiras_when-team-record-2023-then-wins-losses-goals-reported
  ;; Given Palmeiras in 2023 (spec scenario)
  (let [r (call "team_record" {:team "Palmeiras" :season "2023"})
        text (text-of r)]
    (is (false? (:isError r)))
    (is (str/includes? text "Matches:"))
    (is (str/includes? text "Wins:"))
    (is (str/includes? text "Goals For:"))))

(deftest given-serie-a-2023_when-standings-then-twenty-ranked-rows
  (let [text (text-of (call "standings" {:season "2023"}))
        lines (filter #(re-matches #"\s*\d+\. .*" %) (str/split-lines text))]
    (is (str/starts-with? text "Brasileirão Série A 2023 standings"))
    (is (= 20 (count lines)))
    (is (str/includes? (first lines) " pts "))))

(deftest given-serie-a-2023_when-league-stats-then-averages-reported
  (let [text (text-of (call "league_stats" {:season "2023" :competition "Brasileirão Série A"}))]
    (is (str/includes? text "Average goals per match:"))
    (is (str/includes? text "Biggest home win:"))))

(deftest given-two-seasons_when-compare-then-both-seasons-in-output
  (let [text (text-of (call "compare_seasons" {:season_a "2018" :season_b "2019" :team "Flamengo"}))]
    (is (str/includes? text "2018:"))
    (is (str/includes? text "2019:"))))

(deftest given-brazilian-flamengo-forwards_when-searched-then-players-listed
  (let [text (text-of (call "search_players" {:nationality "Brazil" :club "Flamengo"
                                              :position "ST" :limit 5}))]
    (is (or (str/includes? text "players found")
            (str/includes? text "No players found")))))

(deftest given-copa-do-brasil_when-asked-for-finals-then-final-rounds-returned
  ;; Given the cup file numbers rounds 1..N per season, the last being the final
  (let [r (call "search_matches" {:competition "Copa do Brasil" :stage "final" :limit 5})
        text (text-of r)]
    (is (false? (:isError r)))
    (is (re-find #"matches found for Copa do Brasil, final" text) text)
    (is (str/includes? text "(Copa do Brasil, final)"))))

(deftest given-missing-required-argument_when-called-then-tool-error
  (let [r (call "team_record" {})]
    (is (true? (:isError r)))
    (is (str/includes? (text-of r) "team"))))

(deftest given-unknown-competition_when-called-then-tool-error-names-the-value
  (let [r (call "search_matches" {:competition "Premier League"})]
    (is (true? (:isError r)))
    (is (str/includes? (text-of r) "Premier League"))))

(deftest given-unknown-tool_when-called-then-tool-error
  (is (true? (:isError (call "make_coffee" {})))))

(deftest given-hyphenated-argument_when-called-then-accepted-in-snake-case
  ;; JSON clients send snake_case; the handler works in kebab-case internally
  (is (false? (:isError (call "search_matches" {:date_from "2023-01-01" :date_to "2023-12-31"
                                                :competition "Brasileirão Série A" :limit 3})))))

(deftest given-team-matching-no_matches_when-called-then-friendly-message-not-error
  (let [r (call "team_record" {:team "Nonexistent FC" :season "2023"})]
    (is (false? (:isError r)))
    (is (str/includes? (text-of r) "No matches found"))))

(deftest given-aggregate-query_when-timed-then-under-five-seconds
  ;; Spec: aggregate queries respond in < 5 seconds, simple lookups in < 2
  (testing "aggregate"
    (let [start (System/nanoTime)]
      (call "league_stats" {:season "2010"})
      (is (< (/ (- (System/nanoTime) start) 1e9) 5.0))))
  (testing "simple lookup"
    (let [start (System/nanoTime)]
      (call "search_matches" {:team "Flamengo" :limit 5})
      (is (< (/ (- (System/nanoTime) start) 1e9) 2.0)))))
