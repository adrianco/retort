;; Context block
;; File:    test/soccer/mcp_test.clj
;; Purpose: BDD-style scenarios for the MCP protocol layer: handshake, tool
;;          listing, tool calls (success, validation error), notifications,
;;          malformed input, and a full stdio round trip.
(ns soccer.mcp-test
  (:require [clojure.test :refer [deftest is testing]]
            [clojure.data.json :as json]
            [clojure.string :as str]
            [soccer.mcp :as mcp]
            [soccer.test-support :refer [small-db]])
  (:import [java.io StringReader StringWriter]))

(defn- rpc [method params]
  {"jsonrpc" "2.0" "id" 1 "method" method "params" params})

(defn- call [tool args]
  (mcp/handle-message small-db (rpc "tools/call" {"name" tool "arguments" args})))

(deftest scenario-handshake-advertises-tools
  (let [r (mcp/handle-message small-db (rpc "initialize" {}))]
    (is (= "2024-11-05" (get-in r [:result :protocolVersion])))
    (is (contains? (get-in r [:result :capabilities]) :tools))
    (is (= "brazilian-soccer-mcp" (get-in r [:result :serverInfo :name])))))

(deftest scenario-tools-list-describes-every-query
  (let [names (set (map :name (:tools (:result (mcp/handle-message small-db (rpc "tools/list" {}))))))]
    (is (= #{"search_matches" "team_record" "head_to_head" "standings"
             "match_statistics" "biggest_wins" "search_players"}
           names))))

(deftest scenario-tool-call-returns-json-text
  ;; Given the fixture data
  ;; When an LLM calls team_record for Palmeiras 2023
  ;; Then the result is text content containing the record
  (let [r (call "team_record" {"team" "Palmeiras-SP" "season" 2023})
        body (json/read-str (get-in r [:result :content 0 :text]) :key-fn keyword)]
    (is (false? (get-in r [:result :isError])))
    (is (= 4 (:matches body)))
    (is (= "Palmeiras" (:team body)))
    (is (number? (:win_rate body)) "output keys are snake_case")))

(deftest scenario-tool-call-missing-argument-is-a-tool-error
  ;; Given team_record requires "team"
  ;; When it is called without one
  ;; Then the tool result is flagged isError and names the missing argument
  (let [r (call "team_record" {})]
    (is (true? (get-in r [:result :isError])))
    (is (re-find #"team" (get-in r [:result :content 0 :text])))))

(deftest scenario-tool-domain-error-is-reported-in-result
  (testing "a query-level validation failure (season missing for standings)"
    (let [r (call "standings" {})]
      (is (true? (get-in r [:result :isError])))
      (is (re-find #"missing required argument\(s\): season" (get-in r [:result :content 0 :text])))))
  (testing "a bad date argument"
    (let [r (mcp/handle-message small-db (rpc "tools/call"
                                              {"name" "search_matches"
                                               "arguments" {"team" "Flamengo" "from" "bad"}}))]
      (is (true? (get-in r [:result :isError])))
      (is (re-find #"must be a date" (get-in r [:result :content 0 :text]))))))

(deftest scenario-unknown-tool-and-method
  (is (= -32602 (get-in (call "no_such_tool" {}) [:error :code])))
  (is (= -32601 (get-in (mcp/handle-message small-db (rpc "resources/list" {})) [:error :code]))))

(deftest scenario-notifications-get-no-reply
  (is (nil? (mcp/handle-message small-db {"jsonrpc" "2.0" "method" "notifications/initialized"}))))

(deftest scenario-malformed-json-yields-parse-error
  (let [out (mcp/process-line small-db "{not json")]
    (is (= -32700 (get-in (json/read-str out) ["error" "code"])))))

(deftest scenario-blank-lines-are-ignored
  (is (nil? (mcp/process-line small-db "   "))))

(deftest scenario-stdio-round-trip
  ;; Given a client sends initialize, a notification, and a tool call
  ;; When the server serves the stream
  ;; Then it replies once per request and stays silent for the notification
  (let [input (str/join "\n"
                        [(json/write-str (rpc "initialize" {}))
                         (json/write-str {"jsonrpc" "2.0" "method" "notifications/initialized"})
                         (json/write-str {"jsonrpc" "2.0" "id" 7 "method" "tools/call"
                                          "params" {"name" "head_to_head"
                                                    "arguments" {"team_a" "Flamengo"
                                                                 "team_b" "Fluminense"
                                                                 "season" 2023}}})])
        out (StringWriter.)]
    (mcp/serve small-db (StringReader. input) out)
    (let [replies (map json/read-str (remove str/blank? (str/split-lines (str out))))]
      (is (= 2 (count replies)))
      (is (= 1 (get (first replies) "id")))
      (is (= 7 (get (second replies) "id"))))))
