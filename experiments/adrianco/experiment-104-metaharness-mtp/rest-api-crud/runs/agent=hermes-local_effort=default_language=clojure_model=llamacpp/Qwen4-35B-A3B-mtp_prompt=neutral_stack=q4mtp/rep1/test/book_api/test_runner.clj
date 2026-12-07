(ns book-api.test-runner
  "Small test entry point: runs the suite and exits nonzero on any failure
  or error, so `clj -M:test` works as a check without extra tooling."
  (:require [book-api.handlers-test]
            [clojure.test :as t]))

(defn -main [& _args]
  (let [summary (t/run-tests 'book-api.handlers-test)]
    (println (str "tests: " (:test summary)
                  "  passing: " (:pass summary)
                  "  failing: " (:fail summary)
                  "  errors: " (:error summary)))
    (flush)
    (System/exit (if (or (pos? (:fail summary)) (pos? (:error summary)))
                   1
                   0))))