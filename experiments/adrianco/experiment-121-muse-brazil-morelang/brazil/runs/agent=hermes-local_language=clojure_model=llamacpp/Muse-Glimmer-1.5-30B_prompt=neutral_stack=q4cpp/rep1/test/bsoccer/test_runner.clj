(ns bsoccer.test-runner
  (:require [clojure.test :as t]
            [bsoccer.normalize-test]
            [bsoccer.query-test]
            [bsoccer.mcp-test]))
(defn -main [& _]
  (let [{:keys [fail error]} (t/run-tests 'bsoccer.normalize-test 'bsoccer.query-test 'bsoccer.mcp-test)]
    (System/exit (if (zero? (+ fail error)) 0 1))))
