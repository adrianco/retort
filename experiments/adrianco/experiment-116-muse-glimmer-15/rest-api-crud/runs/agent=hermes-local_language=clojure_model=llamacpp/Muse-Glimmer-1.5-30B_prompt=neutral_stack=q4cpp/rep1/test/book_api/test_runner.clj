(ns book-api.test-runner
  (:require [clojure.test :as t]
            [book-api.handlers-test]))

(defn -main [& _]
  (let [{:keys [fail error] :as res} (t/run-tests 'book-api.handlers-test)]
    (println res)
    (System/exit (if (zero? (+ fail error)) 0 1))))
