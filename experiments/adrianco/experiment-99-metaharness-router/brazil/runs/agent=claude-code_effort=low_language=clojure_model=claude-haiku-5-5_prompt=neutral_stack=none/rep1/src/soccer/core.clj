;; Context block
;; File:    src/soccer/core.clj
;; Purpose: Entry point. Loads the CSV datasets once, then serves MCP over stdio.
;;          Data directory: first CLI arg, else $SOCCER_DATA_DIR, else data/kaggle.
;;          Logs go to stderr only; stdout carries protocol messages exclusively.
;; Used by: `clojure -M:server [data-dir]`
(ns soccer.core
  (:require [soccer.data :as data]
            [soccer.mcp :as mcp]
            [clojure.java.io :as io])
  (:gen-class))

(defn -main [& args]
  (let [dir (or (first args) (System/getenv "SOCCER_DATA_DIR") "data/kaggle")
        _   (binding [*out* *err*]
              (println "Loading soccer data from" dir))
        db  (data/load-db dir)]
    (binding [*out* *err*]
      (println "Loaded" (count (:matches db)) "matches and"
               (count (:players db)) "players"))
    (mcp/serve db
               (io/reader System/in :encoding "UTF-8")
               (io/writer System/out :encoding "UTF-8"))))
