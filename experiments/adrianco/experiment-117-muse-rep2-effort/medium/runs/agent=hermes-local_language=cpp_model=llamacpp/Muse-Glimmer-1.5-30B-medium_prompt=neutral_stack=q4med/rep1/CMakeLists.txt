cmake_minimum_required(VERSION 3.16)
project(book_api LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

find_package(SQLite3 REQUIRED)
find_package(Threads REQUIRED)

add_library(bookapi src/store.cpp src/server.cpp)
target_include_directories(bookapi PUBLIC
  ${CMAKE_CURRENT_SOURCE_DIR}/include
  ${CMAKE_CURRENT_SOURCE_DIR}/third_party)
target_link_libraries(bookapi PUBLIC SQLite3::SQLite3 Threads::Threads)
target_compile_options(bookapi PRIVATE -Wall -Wextra)

add_executable(book_server src/main.cpp)
target_link_libraries(book_server PRIVATE bookapi)

enable_testing()
add_executable(test_bookapi tests/test_bookapi.cpp)
target_link_libraries(test_bookapi PRIVATE bookapi)
add_test(NAME bookapi COMMAND test_bookapi)
