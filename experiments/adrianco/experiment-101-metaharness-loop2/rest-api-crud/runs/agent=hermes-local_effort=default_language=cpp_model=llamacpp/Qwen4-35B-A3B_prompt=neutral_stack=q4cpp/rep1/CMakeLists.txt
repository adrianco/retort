cmake_minimum_required(VERSION 3.16)
project(book_api CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release CACHE STRING "Build type" FORCE)
endif()

find_package(Threads REQUIRED)

# --- Boost (header-only usage: Beast + Asio) ---
find_path(BOOKAPI_BOOST_INCLUDE_DIR
  NAMES boost/beast.hpp
  HINTS ${BOOKAPI_BOOST_ROOT} $ENV{BOOST_ROOT} /opt/homebrew /usr/local /usr
  DOC "Boost include directory containing boost/beast.hpp")
if(NOT BOOKAPI_BOOST_INCLUDE_DIR)
  message(FATAL_ERROR "boost/beast.hpp not found. Install Boost or set -DBOOKAPI_BOOST_INCLUDE_DIR=...")
endif()

# --- SQLite3 ---
find_path(SQLITE3_INCLUDE_DIR
  NAMES sqlite3.h
  HINTS /opt/homebrew/opt/sqlite3/include /opt/homebrew/include
        /usr/local/opt/sqlite3/include /usr/local/include /usr/include)
find_library(SQLITE3_LIBRARY
  NAMES sqlite3
  HINTS /opt/homebrew/opt/sqlite3/lib /opt/homebrew/lib
        /usr/local/opt/sqlite3/lib /usr/local/lib /usr/lib)
if(NOT SQLITE3_INCLUDE_DIR OR NOT SQLITE3_LIBRARY)
  message(FATAL_ERROR "sqlite3 not found. Install sqlite3 or set SQLITE3_INCLUDE_DIR / SQLITE3_LIBRARY.")
endif()

message(STATUS "Boost include:   ${BOOKAPI_BOOST_INCLUDE_DIR}")
message(STATUS "SQLite3 header:  ${SQLITE3_INCLUDE_DIR}")
message(STATUS "SQLite3 library: ${SQLITE3_LIBRARY}")

# --- Core library ---
add_library(bookapi_lib STATIC
  src/json.cpp
  src/store.cpp
  src/server.cpp
)
target_include_directories(bookapi_lib
  PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}/src
    ${BOOKAPI_BOOST_INCLUDE_DIR}
    ${SQLITE3_INCLUDE_DIR}
)
target_link_libraries(bookapi_lib
  PUBLIC
    ${SQLITE3_LIBRARY}
    Threads::Threads
)
target_compile_definitions(bookapi_lib PUBLIC BOOST_ASIO_NO_DEPRECATED)
if(CMAKE_CXX_COMPILER_ID MATCHES "Clang|GNU")
  target_compile_options(bookapi_lib PRIVATE -Wall -Wextra)
endif()

# --- Server executable ---
add_executable(bookapi_server src/main.cpp)
target_link_libraries(bookapi_server PRIVATE bookapi_lib)

# --- Tests ---
enable_testing()
add_executable(bookapi_tests
  tests/test_main.cpp
  tests/json_tests.cpp
  tests/store_tests.cpp
  tests/integration_tests.cpp
)
target_include_directories(bookapi_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/tests)
target_link_libraries(bookapi_tests PRIVATE bookapi_lib)

add_test(NAME bookapi_tests COMMAND bookapi_tests)