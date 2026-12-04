cmake_minimum_required(VERSION 3.16)
project(book_service LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

include(FetchContent)
set(FETCHCONTENT_QUIET OFF)

# Header-only HTTP server.
FetchContent_Declare(
    httplib
    GIT_REPOSITORY https://github.com/yhirose/cpp-httplib.git
    GIT_TAG v0.18.3
    GIT_SHALLOW TRUE
)
set(HTTPLIB_COMPILE OFF CACHE BOOL "" FORCE)
set(HTTPLIB_REQUIRE_OPENSSL OFF CACHE BOOL "" FORCE)
set(HTTPLIB_REQUIRE_ZLIB OFF CACHE BOOL "" FORCE)
set(HTTPLIB_REQUIRE_BROTLI OFF CACHE BOOL "" FORCE)
set(HTTPLIB_INSTALL OFF CACHE BOOL "" FORCE)

# JSON library.
FetchContent_Declare(
    nlohmann_json
    URL https://github.com/nlohmann/json/releases/download/v3.11.3/json.tar.xz
)
set(JSON_BuildTests OFF CACHE BOOL "" FORCE)
set(JSON_Install OFF CACHE BOOL "" FORCE)

FetchContent_MakeAvailable(httplib nlohmann_json)

find_package(SQLite3 REQUIRED)

# Shared library code used by both the service and the tests.
add_library(book_core
    src/book.cpp
    src/repository.cpp
    src/app.cpp
)
target_include_directories(book_core PUBLIC src)
target_link_libraries(book_core PUBLIC
    httplib::httplib
    nlohmann_json::nlohmann_json
    SQLite3::SQLite3
)
if(WIN32)
    target_link_libraries(book_core PUBLIC ws2_32)
endif()

add_executable(book_service src/main.cpp)
target_link_libraries(book_service PRIVATE book_core)

enable_testing()
add_executable(book_tests tests/tests.cpp)
target_link_libraries(book_tests PRIVATE book_core)
add_test(NAME book_tests COMMAND book_tests)
