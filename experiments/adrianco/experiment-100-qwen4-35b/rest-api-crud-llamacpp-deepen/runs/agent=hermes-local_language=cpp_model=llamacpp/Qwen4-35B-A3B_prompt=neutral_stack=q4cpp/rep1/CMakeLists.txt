cmake_minimum_required(VERSION 3.16)
project(book_api CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

find_package(Threads REQUIRED)

# --- sqlite3 -------------------------------------------------------------
find_path(SQLITE3_INCLUDE_DIR sqlite3.h
  HINTS ENV SQLITE3_ROOT
        /opt/homebrew/opt/sqlite3/include
        /usr/local/opt/sqlite3/include)
find_library(SQLITE3_LIBRARY NAMES sqlite3
  HINTS ENV SQLITE3_ROOT
        /opt/homebrew/opt/sqlite3/lib
        /usr/local/opt/sqlite3/lib)

if(NOT SQLITE3_LIBRARY)
  message(FATAL_ERROR
    "sqlite3 library not found. Install it (e.g. `brew install sqlite3` or "
    "`apt install libsqlite3-dev`) or set SQLITE3_ROOT.")
endif()

# --- library -------------------------------------------------------------
add_library(bookapi STATIC
  src/json.cpp
  src/http_server.cpp
  src/book_store.cpp
  src/book_api.cpp)

target_include_directories(bookapi PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/src)
if(SQLITE3_INCLUDE_DIR)
  target_include_directories(bookapi PUBLIC ${SQLITE3_INCLUDE_DIR})
endif()
target_link_libraries(bookapi PUBLIC ${SQLITE3_LIBRARY} Threads::Threads)

# --- server binary ---------------------------------------------------------
add_executable(book-api src/main.cpp)
target_link_libraries(book-api PRIVATE bookapi)

# --- tests -----------------------------------------------------------------
enable_testing()

add_executable(test_json tests/test_json.cpp)
target_link_libraries(test_json PRIVATE bookapi)
add_test(NAME json COMMAND test_json)

add_executable(test_book_store tests/test_book_store.cpp)
target_link_libraries(test_book_store PRIVATE bookapi)
add_test(NAME book_store COMMAND test_book_store)

add_executable(test_http_api tests/test_http_api.cpp)
target_link_libraries(test_http_api PRIVATE bookapi)
add_test(NAME http_api COMMAND test_http_api)