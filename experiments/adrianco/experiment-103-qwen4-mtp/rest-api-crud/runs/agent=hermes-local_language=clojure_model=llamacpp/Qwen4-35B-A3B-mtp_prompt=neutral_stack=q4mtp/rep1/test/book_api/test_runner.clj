(ns book-api.test-runner
  "Test entry point: runs the test suite and exits non-zero on failure
  (so `clj -M:test` behaves like a normal test runner)."
  (:require [book-api.handlers-test]
            [clojure.test :as t])
  (:gen-class))

(defn -main [& _args]
  (let [{:keys [fail error]} (t/run-tests 'book-api.handlers-test)]
    (when (pos? (+ (or fail 0) (or error 0)))
      (System/exit 1))))