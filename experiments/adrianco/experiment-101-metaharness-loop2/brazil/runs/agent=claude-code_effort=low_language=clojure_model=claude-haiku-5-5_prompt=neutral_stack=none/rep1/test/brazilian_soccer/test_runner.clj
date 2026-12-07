(ns brazilian-soccer.test-runner
  "Runs every test namespace. Exit status is non-zero when any test fails or errors.
  Run with: clojure -M:test"
  (:require [brazilian-soccer.data-test]
            [brazilian-soccer.mcp-test]
            [brazilian-soccer.normalize-test]
            [brazilian-soccer.query-test]
            [clojure.test :as t])
  (:gen-class))

(defn -main [& _]
  (let [{:keys [fail error]} (t/run-tests 'brazilian-soccer.normalize-test
                                          'brazilian-soccer.data-test
                                          'brazilian-soccer.query-test
                                          'brazilian-soccer.mcp-test)]
    (shutdown-agents)
    (System/exit (if (zero? (+ fail error)) 0 1))))
