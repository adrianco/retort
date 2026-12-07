(ns book-api.test-runner
  "Test entry point so `clj -M:test` works without cognitect test-runner:
   runs all test namespaces and exits non-zero when anything fails."
  (:require [clojure.test :as test]
            [book-api.db-test]
            [book-api.handlers-test]))

(defn -main
  [& _args]
  (let [summary (test/run-tests 'book-api.db-test
                                'book-api.handlers-test)]
    (when (or (pos? (:fail summary)) (pos? (:error summary)))
      (System/exit 1))))
