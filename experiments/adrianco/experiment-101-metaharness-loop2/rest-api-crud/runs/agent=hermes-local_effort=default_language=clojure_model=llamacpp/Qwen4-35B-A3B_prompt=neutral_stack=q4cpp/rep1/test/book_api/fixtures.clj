(ns book-api.fixtures
  "Shared test fixtures: a fresh temp SQLite file per test, with the
   Ring app wired to it."
  (:require [book-api.core :as core]
            [book-api.db :as db])
  (:import [java.nio.file Files]
           [java.nio.file.attribute FileAttribute]))

(def ^:dynamic *db* nil)
(def ^:dynamic *app* nil)

(defn with-temp-db
  "Runs f with *db*/*app* bound to a fresh empty SQLite file, deleted
   afterwards.

   Keeps the Path object returned by Files/createTempFile and only
   strifies it for the JDBC subname — round-tripping a bare String
   through Paths/get can pick the wrong (String->URI) overload."
  [f]
  (let [db-file (Files/createTempFile "book-api-test" ".db"
                                      (make-array FileAttribute 0))
        spec (db/sqlite-spec db-file)]
    (db/init-db! spec)
    (try
      (binding [*db* spec
                *app* (core/app spec)]
        (f))
      (finally
        (Files/deleteIfExists db-file)))))
