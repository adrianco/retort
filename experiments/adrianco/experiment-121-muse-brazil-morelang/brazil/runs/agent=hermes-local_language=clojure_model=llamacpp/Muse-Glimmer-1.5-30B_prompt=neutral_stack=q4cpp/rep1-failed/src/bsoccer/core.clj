;; Entry point: loads datasets and serves MCP over stdio.
(ns bsoccer.core
  (:require [clojure.tools.cli :refer [parse-opts]]
            [bsoccer.loader :as loader]
            [bsoccer.mcp :as mcp]))

(def ^:private cli-options
  [["-d" "--data-dir DIR" "Directory containing Kaggle CSVs" :default "data/kaggle"]
   ["-h" "--help" "Show help"]])

(defn -main [& args]
  (let [{:keys [options errors summary]} (parse-opts args cli-options)]
    (cond
      errors (do (binding [*out* *err*] (doseq [e errors] (println e))) (System/exit 1))
      (:help options) (do (println summary) (System/exit 0))
      :else (let [db (loader/load-all (:data-dir options))]
              (binding [*out* *err*]
                (println (str "Loaded " (count (:matches db)) " matches, "
                              (count (:players db)) " players from " (:data-dir options))))
              (mcp/run-stdio! db)))))
