(defproject book-api "0.1.0"
  :description "REST API for managing a book collection"
  :url "https://example.com/book-api"
  :license {:name "MIT"}
  :dependencies [[org.clojure/clojure "1.12.0"]
                 [ring/ring-jetty-adapter "1.12.0"]
                 [ring/ring-defaults "0.4.0"]
                 [compojure "1.7.1"]
                 [ring-cors "0.1.13"]
                 [ring/ring-json "0.5.1"]
                 [org.clojure/java.jdbc "0.7.12"]
                 [org.xerial/sqlite-jdbc "3.45.1.0"]]
  :main ^:skip-aot book-api.core
  :target-path "target"
  :profiles {:dev {:dependencies [[ring/ring-mock "0.4.0"]]}})
