(ns brazilian-soccer.core
  "Entry point: loads the datasets and serves MCP over stdio.

  Usage: clojure -M:run [data-dir]
  The data directory defaults to $BRAZIL_SOCCER_DATA or data/kaggle. Logs go to stderr; stdout is protocol-only."
  (:require [brazilian-soccer.data :as data]
            [brazilian-soccer.mcp :as mcp])
  (:gen-class))

(defn -main [& args]
  (let [dir (or (first args) data/default-data-dir)
        db (data/load-db dir)]
    (binding [*out* *err*]
      (println (format "brazilian-soccer-mcp: loaded %d matches and %d players from %s"
                       (count (:matches db)) (count (:players db)) dir)))
    (mcp/serve db *in* *out*)))
