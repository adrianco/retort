(ns bsoccer.mcp-test
  (:require [clojure.test :refer [deftest is use-fixtures]]
            [cheshire.core :as json]
            [bsoccer.loader :as loader]
            [bsoccer.mcp :as mcp]
            [bsoccer.fixtures :as fx]))

(def db (atom nil))
(use-fixtures :once (fn [f] (reset! db (loader/load-all (str (fx/make-fixture-dir)))) (f)))

(deftest initialize-handshake
  (let [r (mcp/handle-request @db {:jsonrpc "2.0" :id 1 :method "initialize" :params {}})]
    (is (= 1 (:id r))) (is (= "brazilian-soccer-mcp" (get-in r [:result :serverInfo :name])))))

(deftest tools-list-exposes-tools
  (let [names (map :name (get-in (mcp/handle-request @db {:id 2 :method "tools/list"}) [:result :tools]))]
    (is (>= (count names) 12)) (is (contains? (set names) "head_to_head"))))

(deftest tools-call-returns-json-text
  (let [r (mcp/handle-request @db {:id 3 :method "tools/call"
                                   :params {:name "head_to_head" :arguments {:a "Flamengo" :b "Palmeiras"}}})
        payload (json/parse-string (get-in r [:result :content 0 :text]))]
    (is (= "text" (get-in r [:result :content 0 :type])))
    (is (= 2 (get payload "a-wins"))) (is (= 3 (count (get payload "matches"))))))

(deftest notifications-and-unknown-methods
  (is (nil? (mcp/handle-request @db {:method "notifications/initialized"})))
  (is (= -32601 (get-in (mcp/handle-request @db {:id 9 :method "nope"}) [:error :code]))))
