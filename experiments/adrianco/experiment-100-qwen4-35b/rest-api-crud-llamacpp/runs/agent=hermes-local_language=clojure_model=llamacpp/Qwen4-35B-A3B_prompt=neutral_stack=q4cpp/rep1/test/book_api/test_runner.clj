(ns book-api.test-runner
  "Standalone test entry point so the suite can be run with the
  Clojure CLI alone: clj -M:test"
  (:require [book-api.handlers-test]
            [clojure.test :as t]))

(defn -main [& _args]
  (let [{:keys [fail error]} (t/run-tests 'book-api.handlers-test)]
    (System/exit (if (or (pos? fail) (pos? error)) 1 0))))
