cmake_minimum_required(VERSION 3.16)
project(bookapi LANGUAGES CXX)

if(NOT DEFINED CMAKE_BUILD_TYPE OR CMAKE_BUILD_TYPE STREQUAL "")
  set(CMAKE_BUILD_TYPE Release)
endif()

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(Threads REQUIRED)

# Core library: SQLite store + HTTP-facing API + server wrapper.
add_library(bookapi
  src/store.cpp
  src/api.cpp
  src/server.cpp
)
target_include_directories(bookapi PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/include
  ${CMAKE_CURRENT_SOURCE_DIR}/third_party
  ${CMAKE_CURRENT_SOURCE_DIR}/third_party/httplib
)
# System SQLite (macOS SDK ships header + lib; on Linux install
# libsqlite3-dev / sqlite-devel).
target_link_libraries(bookapi PUBLIC sqlite3 Threads::Threads)

# Standalone server binary.
add_executable(book_server src/main.cpp)
target_link_libraries(book_server PRIVATE bookapi)

# Tests (doctest; unit + integration).
enable_testing()
add_executable(test_bookapi
  tests/test_main.cpp
  tests/test_store.cpp
  tests/test_api.cpp
  tests/test_integration.cpp
)
target_link_libraries(test_bookapi PRIVATE bookapi)
add_test(NAME bookapi COMMAND test_bookapi)