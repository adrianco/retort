(ns brazilian-soccer.mcp
  "Minimal Model Context Protocol server over newline-delimited JSON-RPC 2.0 on
  stdio. Implements initialize, ping, tools/list and tools/call. Notifications
  (messages without an id) get no response. stdout carries protocol messages
  only; diagnostics go to stderr."
  (:require [clojure.data.json :as json]
            [clojure.java.io :as io]
            [clojure.string :as str]
            [brazilian-soccer.tools :as tools]))

(def protocol-version "2024-11-05")

(def server-info {:name "brazilian-soccer-mcp" :version "0.1.0"})

(defn- ok [id result] {:jsonrpc "2.0" :id id :result result})

(defn- fail [id code message]
  {:jsonrpc "2.0" :id id :error {:code code :message message}})

(defn handle-message
  "Handles one parsed JSON-RPC message. Returns a response map, or nil for
  notifications and client responses that need no reply."
  [ds {:keys [id method params]}]
  (cond
    (and (nil? method) (some? id)) nil          ; a response from the client
    (nil? method) (fail nil -32600 "Invalid Request: missing method")
    (nil? id) nil                               ; notification, e.g. notifications/initialized
    :else
    (case method
      "initialize" (ok id {:protocolVersion protocol-version
                           :capabilities   {:tools {}}
                           :serverInfo     server-info})
      "ping"       (ok id {})
      "tools/list" (ok id {:tools (tools/tool-list)})
      "tools/call" (if (and (map? params) (string? (:name params)))
                     (ok id (tools/call-tool ds (:name params) (:arguments params)))
                     (fail id -32602 "tools/call requires params.name"))
      (fail id -32601 (str "Method not found: " method)))))

(defn- parse-line [line]
  (try
    {:ok (json/read-str line :key-fn keyword)}
    (catch Exception _
      {:error (fail nil -32700 "Parse error")})))

(defn serve
  "Reads JSON-RPC messages from `in` (one per line) and writes responses to
  `out`, until end of input."
  [ds in out]
  (with-open [reader (io/reader in :encoding "UTF-8")]
    (let [writer (io/writer out :encoding "UTF-8")]
      (doseq [line (line-seq reader)
              :when (not (str/blank? line))]
        (let [{:keys [ok error]} (parse-line line)
              response (if error
                         error
                         (try
                           (handle-message ds ok)
                           (catch Exception e
                             (fail (:id ok) -32603
                                   (str "Internal error: " (or (ex-message e) (str e)))))))]
          (when response
            (.write writer (json/write-str response))
            (.write writer "\n")
            (.flush writer)))))))
