(ns brazilian-soccer.mcp-test
  "Feature: An MCP client can discover and call the soccer tools over JSON-RPC."
  (:require [brazilian-soccer.data :as data]
            [brazilian-soccer.mcp :as mcp]
            [brazilian-soccer.normalize :as n]
            [cheshire.core :as json]
            [clojure.string]
            [clojure.test :refer [deftest is testing use-fixtures]])
  (:import [java.io StringReader StringWriter]
           [java.time LocalDate]))

(def ^:private db (atom nil))

(defn- load-db [f]
  (reset! db (data/load-db "data/kaggle"))
  (f))

(use-fixtures :once load-db)

(defn- call [method params & [id]]
  (mcp/handle-message @db {:jsonrpc "2.0" :id (or id 1) :method method :params params}))

(defn- tool-text
  "Calls a tool the way a real client does: the request is JSON, decoded with keyword keys."
  [name args]
  (let [req (json/generate-string {:jsonrpc "2.0" :id 1 :method "tools/call"
                                   :params {:name name :arguments args}})
        resp (json/parse-string (mcp/handle-line @db req) true)]
    (-> resp :result :content first :text)))

(deftest protocol-handshake
  (testing "Scenario: a client initializes and sees the tools capability"
    (let [res (:result (call "initialize" {:protocolVersion mcp/protocol-version}))]
      (is (= mcp/protocol-version (:protocolVersion res)))
      (is (contains? (:capabilities res) :tools))
      (is (= "brazilian-soccer-mcp" (get-in res [:serverInfo :name])))))

  (testing "Scenario: notifications get no reply"
    (is (nil? (mcp/handle-message @db {:jsonrpc "2.0" :method "notifications/initialized"}))))

  (testing "Scenario: ping answers with an empty result"
    (is (= {} (:result (call "ping" {})))))

  (testing "Scenario: an unknown method is reported as method not found"
    (is (= -32601 (get-in (call "no/such/method" {}) [:error :code])))))

(deftest tool-discovery
  (testing "Scenario: the client lists every tool with a JSON schema"
    (let [names (set (map :name (:tools (:result (call "tools/list" {})))))]
      (is (every? names ["find_matches" "team_record" "head_to_head" "standings" "biggest_wins"
                         "match_statistics" "venue_ranking" "search_players" "club_squads"
                         "player_club_record"]))))
  (testing "Scenario: each tool declares an object input schema"
    (is (every? #(= "object" (get-in % [:inputSchema :type])) mcp/tools))))

(deftest answering-questions
  (testing "Scenario: find Flamengo vs Fluminense matches"
    (let [text (tool-text "find_matches" {:team "Flamengo" :opponent "Fluminense" :limit 3})]
      (is (re-find #"Flamengo matches vs Fluminense:" text))
      (is (re-find #"\d{4}-\d{2}-\d{2}: .+ \d+-\d+ .+ \(Brasileirão Série A" text))))

  (testing "Scenario: a 2019 standings question is answered with the champion"
    (let [text (tool-text "standings" {:season 2019})]
      (is (re-find #"1\. Flamengo - 90 pts" text))))

  (testing "Scenario: a team record question with a season"
    (let [text (tool-text "team_record" {:team "Corinthians" :season 2022 :venue "home"})]
      (is (re-find #"Corinthians record \(2022\)" text))
      (is (re-find #"Win rate: \d+\.\d%" text))))

  (testing "Scenario: a player question returns ranked players"
    (let [text (tool-text "search_players" {:nationality "Brazil" :position "forward" :limit 3})]
      (is (re-find #"players matched" text))
      (is (re-find #"Overall: \d+" text))))

  (testing "Scenario: a cross-file question joins player to club record"
    (let [text (tool-text "player_club_record" {:player "Neymar" :season 2020})]
      (is (re-find #"Neymar Jr - Overall" text))))

  (testing "Scenario: an unknown tool is an error result, not a crash"
    (let [res (:result (call "tools/call" {:name "nope" :arguments {}}))]
      (is (true? (:isError res)))))

  (testing "Scenario: a missing required argument is an error result"
    (let [res (:result (call "tools/call" {:name "team_record" :arguments {}}))]
      (is (true? (:isError res)))
      (is (re-find #"Missing required argument: team" (get-in res [:content 0 :text]))))))

(deftest stdio-transport
  (testing "Scenario: a stream of requests gets one JSON reply per request line"
    (let [in (StringReader. (str (json/generate-string {:jsonrpc "2.0" :id 1 :method "ping"}) "\n"
                                 "\n"
                                 (json/generate-string {:jsonrpc "2.0" :method "notifications/initialized"}) "\n"
                                 (json/generate-string {:jsonrpc "2.0" :id 2 :method "tools/list"}) "\n"))
          out (StringWriter.)]
      (mcp/serve @db in out)
      (let [lines (remove empty? (clojure.string/split-lines (str out)))
            replies (map #(json/parse-string % true) lines)]
        (is (= 2 (count replies)))
        (is (= [1 2] (map :id replies))))))

  (testing "Scenario: malformed JSON gets a parse error and the server keeps going"
    (let [reply (json/parse-string (mcp/handle-line @db "{not json") true)]
      (is (= -32700 (get-in reply [:error :code]))))))

(deftest name-helpers
  (testing "Scenario: an argument date string is parsed"
    (is (= (LocalDate/of 2023 9 24) (n/parse-date "2023-09-24")))))
