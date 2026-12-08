(ns brazilian-soccer.test-runner
  "Runs every test namespace and exits non-zero on any failure or error."
  (:require [clojure.test :as t]))

(def test-namespaces
  '[brazilian-soccer.normalize-test
    brazilian-soccer.data-test
    brazilian-soccer.queries-test
    brazilian-soccer.tools-test
    brazilian-soccer.mcp-test])

(defn -main [& _]
  (apply require test-namespaces)
  (let [{:keys [fail error]} (apply t/run-tests test-namespaces)]
    (shutdown-agents)
    (System/exit (if (zero? (+ fail error)) 0 1))))
