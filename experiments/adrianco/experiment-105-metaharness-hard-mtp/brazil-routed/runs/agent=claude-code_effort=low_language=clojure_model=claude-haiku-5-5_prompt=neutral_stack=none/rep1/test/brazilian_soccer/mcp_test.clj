(ns brazilian-soccer.mcp-test
  "JSON-RPC / MCP protocol behaviour over the stdio transport."
  (:require [clojure.test :refer [deftest is testing]]
            [clojure.data.json :as json]
            [clojure.java.io :as io]
            [brazilian-soccer.mcp :as mcp]
            [brazilian-soccer.support :refer [synthetic-dataset]]))

(defn- run-session
  "Feeds the given raw lines to the server and returns the parsed responses."
  [& lines]
  (let [in (java.io.ByteArrayInputStream. (.getBytes (str (clojure.string/join "\n" lines) "\n") "UTF-8"))
        out (java.io.ByteArrayOutputStream.)]
    (mcp/serve synthetic-dataset in out)
    (->> (clojure.string/split-lines (.toString out "UTF-8"))
         (remove clojure.string/blank?)
         (map #(json/read-str % :key-fn keyword)))))

(deftest given-initialize_when-sent-then-protocol-version-and-tool-capability
  (let [[r] (run-session "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}")]
    (is (= "2.0" (:jsonrpc r)))
    (is (= 1 (:id r)))
    (is (= mcp/protocol-version (get-in r [:result :protocolVersion])))
    (is (contains? (get-in r [:result :capabilities]) :tools))
    (is (= "brazilian-soccer-mcp" (get-in r [:result :serverInfo :name])))))

(deftest given-initialized_notification_when-sent-then-no-response
  ;; Notifications have no id and must not be answered
  (let [rs (run-session "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}")]
    (is (empty? rs))))

(deftest given-tools-list_when-sent-then-tools-returned
  (let [[r] (run-session "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}")
        names (set (map :name (get-in r [:result :tools])))]
    (is (contains? names "head_to_head"))
    (is (contains? names "search_players"))))

(deftest given-tools-call_when-sent-then-text-content-returned
  (let [[r] (run-session "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"team_record\",\"arguments\":{\"team\":\"Alpha\",\"season\":\"2023\"}}}")]
    (is (= 3 (:id r)))
    (is (= false (get-in r [:result :isError])))
    (is (re-find #"Matches: 5" (get-in r [:result :content 0 :text])))))

(deftest given-tool_argument_error_when-called-then-result-flagged-not-protocol-error
  (let [[r] (run-session "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"team_record\",\"arguments\":{}}}")]
    (is (nil? (:error r)))
    (is (= true (get-in r [:result :isError])))))

(deftest given-unknown-method_when-sent-then-method-not-found-error
  (let [[r] (run-session "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"resources/list\"}")]
    (is (= -32601 (get-in r [:error :code])))))

(deftest given-malformed-json_when-sent-then-parse-error-and-session-continues
  (testing "parse error is reported with null id"
    (let [[bad ok] (run-session "{not json" "{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"ping\"}")]
      (is (= -32700 (get-in bad [:error :code])))
      (is (nil? (:id bad)))
      (is (= 6 (:id ok))))))

(deftest given-ping_when-sent-then-empty-result
  (let [[r] (run-session "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}")]
    (is (= {} (:result r)))))

(deftest given-tools-call_without_name_when-sent-then-invalid-params
  (let [[r] (run-session "{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"tools/call\",\"params\":{}}")]
    (is (= -32602 (get-in r [:error :code])))))
