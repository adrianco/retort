(ns book-api.test-runner
  (:require [clojure.test :as test]
            [book-api.handlers-test]))

(defn -main [& _]
  (let [{:keys [fail error]} (test/run-tests 'book-api.handlers-test)]
    (System/exit (if (zero? (+ fail error)) 0 1))))
