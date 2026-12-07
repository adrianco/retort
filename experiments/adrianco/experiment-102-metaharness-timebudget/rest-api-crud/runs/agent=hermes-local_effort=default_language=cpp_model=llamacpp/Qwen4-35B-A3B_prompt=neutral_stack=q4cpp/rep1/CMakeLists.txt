cmake_minimum_required(VERSION 3.16)
project(book_api CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE RelWithDebInfo)
endif()

find_package(Threads REQUIRED)

# --- SQLite (system library) ------------------------------------------------
# On macOS the SDK provides sqlite3.h and libsqlite3; on Linux install
# libsqlite3-dev (Debian/Ubuntu) or sqlite-devel (Fedora/RHEL).
find_library(SQLITE3_LIBRARY NAMES sqlite3)
find_path(SQLITE3_INCLUDE_DIR sqlite3.h)
if(NOT SQLITE3_LIBRARY AND NOT SQLITE3_INCLUDE_DIR)
  message(FATAL_ERROR
    "sqlite3 not found. Install the SQLite development files "
    "(e.g. libsqlite3-dev / sqlite-devel) and retry.")
endif()

# --- Core library ------------------------------------------------------------
add_library(bookapi
  src/store.cpp
  src/api.cpp
)
target_include_directories(bookapi PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/include
  ${CMAKE_CURRENT_SOURCE_DIR}/third_party
)
if(SQLITE3_INCLUDE_DIR)
  target_include_directories(bookapi PUBLIC ${SQLITE3_INCLUDE_DIR})
endif()
target_link_libraries(bookapi PUBLIC sqlite3 Threads::Threads)

# --- Server executable -------------------------------------------------------
add_executable(book_server src/main.cpp)
target_link_libraries(book_server PRIVATE bookapi)

# --- Tests -------------------------------------------------------------------
enable_testing()
add_executable(test_bookapi
  tests/test_main.cpp
  tests/test_store.cpp
  tests/test_api.cpp
)
target_link_libraries(test_bookapi PRIVATE bookapi)
add_test(NAME bookapi_tests COMMAND test_bookapi)