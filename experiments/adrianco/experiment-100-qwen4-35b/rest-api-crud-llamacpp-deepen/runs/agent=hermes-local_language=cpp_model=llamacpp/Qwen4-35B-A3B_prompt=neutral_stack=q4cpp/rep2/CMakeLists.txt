cmake_minimum_required(VERSION 3.16)
project(book_api_cpp VERSION 1.0.0 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
  set(CMAKE_BUILD_TYPE Release CACHE STRING "Build type" FORCE)
endif()

find_package(Threads REQUIRED)
find_package(SQLite3 REQUIRED)

# CMake >= 4 renames the imported target; support both names.
if(TARGET SQLite3::SQLite3)
  set(SQLITE_TARGET SQLite3::SQLite3)
else()
  set(SQLITE_TARGET SQLite::SQLite3)
endif()

# ---------------------------------------------------------------------------
# Vendored third-party dependencies (licenses in third_party/*/LICENSE)
# ---------------------------------------------------------------------------

add_library(third_party_cjson STATIC third_party/cJSON/cJSON.c)
target_include_directories(third_party_cjson PUBLIC
  $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/third_party/cJSON>)

add_library(third_party_httplib INTERFACE)
target_include_directories(third_party_httplib INTERFACE
  $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/third_party/httplib>)
target_link_libraries(third_party_httplib INTERFACE Threads::Threads)

# ---------------------------------------------------------------------------
# Core library: SQLite storage + JSON handling + HTTP routing
# ---------------------------------------------------------------------------

add_library(bookapi_core STATIC
  src/book_store.cpp
  src/json_book.cpp
  src/book_server.cpp)
target_include_directories(bookapi_core PUBLIC
  $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/src>)
target_link_libraries(bookapi_core PUBLIC
  third_party_cjson
  third_party_httplib
  ${SQLITE_TARGET}
  Threads::Threads)
target_compile_options(bookapi_core PRIVATE -Wall -Wextra)

# ---------------------------------------------------------------------------
# Server executable
# ---------------------------------------------------------------------------

add_executable(bookserver src/main.cpp)
target_link_libraries(bookserver PRIVATE bookapi_core)
target_compile_options(bookserver PRIVATE -Wall -Wextra)

# ---------------------------------------------------------------------------
# Tests
# ---------------------------------------------------------------------------

enable_testing()
add_executable(bookapi_tests tests/test_book_api.cpp)
target_link_libraries(bookapi_tests PRIVATE bookapi_core)
target_compile_options(bookapi_tests PRIVATE -Wall -Wextra)
add_test(NAME book_api_integration COMMAND bookapi_tests)
