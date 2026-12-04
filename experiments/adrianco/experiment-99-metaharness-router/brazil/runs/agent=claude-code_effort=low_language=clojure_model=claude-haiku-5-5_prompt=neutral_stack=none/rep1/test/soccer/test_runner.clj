;; Context block
;; File:    test/soccer/test_runner.clj
;; Purpose: Runs every test namespace with clojure.test and exits non-zero on failure.
;;          Invoked by `clojure -M:test`.
(ns soccer.test-runner
  (:require [clojure.test :as t]))

(def test-namespaces
  '[soccer.normalize-test
    soccer.data-test
    soccer.query-test
    soccer.mcp-test])

(defn -main [& _]
  (apply require test-namespaces)
  (let [{:keys [fail error] :as summary} (apply t/run-tests test-namespaces)]
    (shutdown-agents)
    (System/exit (if (zero? (+ fail error)) 0 1))))
