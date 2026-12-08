(ns brazilian-soccer.core
  "Entry point. Loads the Kaggle datasets once, then serves MCP over stdio.

  Usage: clojure -M:run [data-dir]
  The data directory defaults to $SOCCER_DATA_DIR, then data/kaggle."
  (:gen-class)
  (:require [brazilian-soccer.data :as data]
            [brazilian-soccer.mcp :as mcp]))

(defn- log [& parts]
  (binding [*out* *err*]
    (println (apply str parts))))

(defn -main [& args]
  (let [dir (or (first args) (System/getenv "SOCCER_DATA_DIR") data/default-data-dir)
        ds (data/load-dataset dir)]
    (log "brazilian-soccer-mcp: loaded " (count (:matches ds)) " matches and "
         (count (:players ds)) " players from " dir)
    (mcp/serve ds System/in System/out)))
