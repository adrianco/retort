(ns book-api.test-runner
  (:require [clojure.test :as t]))

(defn -main [& _]
  (require 'book-api.handlers-test)
  (let [{:keys [fail error]} (t/run-tests 'book-api.handlers-test)]
    (System/exit (if (zero? (+ fail error)) 0 1))))
