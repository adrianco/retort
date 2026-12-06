cmake_minimum_required(VERSION 3.16)
project(book_api CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

# --- SQLite3 -----------------------------------------------------------------
# Prefer pkg-config when available; fall back to well-known locations.
find_package(PkgConfig QUIET)
set(SQLITE_HINT_DIRS
    /opt/homebrew/opt/sqlite3
    /usr/local/opt/sqlite3
    /usr/local/opt/sqlite)

if(PkgConfig_FOUND)
  pkg_check_modules(PC_SQLITE3 QUIET sqlite3)
endif()

find_path(SQLITE3_INCLUDE_DIR
  NAMES sqlite3.h
  HINTS ${PC_SQLITE3_INCLUDE_DIRS} ${SQLITE_HINT_DIRS}
  PATH_SUFFIXES include)

find_library(SQLITE3_LIBRARY
  NAMES sqlite3
  HINTS ${PC_SQLITE3_LIBRARY_DIRS} ${SQLITE_HINT_DIRS}
  PATH_SUFFIXES lib)

if(NOT SQLITE3_INCLUDE_DIR OR NOT SQLITE3_LIBRARY)
  message(FATAL_ERROR
    "sqlite3 not found. Install it (e.g. 'brew install sqlite' or "
    "'apt install libsqlite3-dev') or point CMake at it with "
    "-DSQLITE3_INCLUDE_DIR=... -DSQLITE3_LIBRARY=...")
endif()
message(STATUS "sqlite3 include: ${SQLITE3_INCLUDE_DIR}")
message(STATUS "sqlite3 library: ${SQLITE3_LIBRARY}")

# --- Threads (needed by cpp-httplib's thread pool) ---------------------------
find_package(Threads REQUIRED)

# --- Core library (repo + HTTP routes, shared by app and tests) --------------
add_library(book_api_core STATIC
  src/book_repo.cpp
  src/server.cpp)

target_include_directories(book_api_core
  PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}/src
    ${CMAKE_CURRENT_SOURCE_DIR}/third_party
    ${SQLITE3_INCLUDE_DIR})

target_link_libraries(book_api_core
  PUBLIC
    ${SQLITE3_LIBRARY}
    Threads::Threads)

# --- Server executable --------------------------------------------------------
add_executable(book_api src/main.cpp)
target_link_libraries(book_api PRIVATE book_api_core)

# --- Tests --------------------------------------------------------------------
enable_testing()

add_executable(book_api_tests
  tests/test_main.cpp
  tests/test_book_repo.cpp
  tests/test_book_api.cpp)

target_link_libraries(book_api_tests PRIVATE book_api_core)

add_test(NAME book_api_tests COMMAND book_api_tests)