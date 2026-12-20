cmake_minimum_required(VERSION 3.16)
project(book_api CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

find_package(Boost REQUIRED COMPONENTS system)
find_package(SQLite3 REQUIRED)

add_library(book_api_core
  src/book_store.cpp
  src/http_server.cpp)
target_include_directories(book_api_core PUBLIC src)
target_link_libraries(book_api_core PUBLIC Boost::system SQLite3::SQLite3 pthread)

add_executable(book_api src/main.cpp)
target_link_libraries(book_api PRIVATE book_api_core)

enable_testing()
add_executable(book_api_tests tests/test_books.cpp)
target_link_libraries(book_api_tests PRIVATE book_api_core)
add_test(NAME book_api_tests COMMAND book_api_tests)
