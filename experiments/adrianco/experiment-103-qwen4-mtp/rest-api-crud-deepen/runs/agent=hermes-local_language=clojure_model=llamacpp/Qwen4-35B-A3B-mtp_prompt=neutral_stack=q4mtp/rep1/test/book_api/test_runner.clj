(ns book-api.test-runner
  "Entry point for `clj -M:test`: runs the test suite and exits nonzero on
   any failure or error, so CI/scripts can rely on the exit code."
  (:require [book-api.handlers-test]
            [clojure.test :as t]))

(defn -main [& _args]
  (let [summary  (t/run-tests 'book-api.handlers-test)
        failures (get summary :fail 0)
        errors   (get summary :error 0)]
    (println (format "Ran %d tests: %d assertions, %d failures, %d errors"
                     (get summary :test 0) (get summary :pass 0)
                     failures errors))
    (System/exit (if (or (pos? failures) (pos? errors)) 1 0))))