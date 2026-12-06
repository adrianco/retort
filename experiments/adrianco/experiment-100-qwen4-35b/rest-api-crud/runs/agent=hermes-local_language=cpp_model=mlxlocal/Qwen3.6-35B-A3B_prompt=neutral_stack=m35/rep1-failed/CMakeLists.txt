cmake_minimum_required(VERSION 3.16)
project(book_api LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(PkgConfig REQUIRED)
pkg_check_modules(SQLITE3 REQUIRED sqlite3)
pkg_check_modules(FMT REQUIRED fmt)

find_path(JSON_C_INCLUDE_DIR json-c/json.h
    PATHS /opt/homebrew/include /usr/local/include /usr/include
)
find_library(JSON_C_LIBRARY NAMES json-c
    PATHS /opt/homebrew/lib /usr/local/lib /usr/lib
)

find_path(CURL_INCLUDE_DIR curl/curl.h
    PATHS /opt/homebrew/include /usr/local/include /usr/include
)
find_library(CURL_LIBRARY NAMES curl
    PATHS /opt/homebrew/lib /usr/local/lib /usr/lib
)

find_path(MICROHTTPD_INCLUDE_DIR microhttpd.h
    PATHS /opt/homebrew/include /usr/local/include /usr/include
)
find_library(MICROHTTPD_LIBRARY NAMES microhttpd
    PATHS /opt/homebrew/lib /usr/local/lib /usr/lib
)

include_directories(${JSON_C_INCLUDE_DIR} ${CURL_INCLUDE_DIR} ${MICROHTTPD_INCLUDE_DIR} ${SQLITE3_INCLUDE_DIRS} ${FMT_INCLUDE_DIRS})

add_executable(book_api
    src/main.cpp
    src/app.cpp
    src/book.cpp
    src/book.h
    src/app.h
)

target_link_libraries(book_api
    ${SQLITE3_LIBRARIES}
    ${JSON_C_LIBRARY}
    ${MICROHTTPD_LIBRARY}
    /opt/homebrew/lib/libfmt.dylib
)

# Test executable
add_executable(book_api_tests
    tests/test_book_api.cpp
    src/book.cpp
    src/book.h
    src/app.cpp
    src/app.h
)

target_link_libraries(book_api_tests
    ${SQLITE3_LIBRARIES}
    ${JSON_C_LIBRARY}
    ${MICROHTTPD_LIBRARY}
    /opt/homebrew/lib/libfmt.dylib
    ${CURL_LIBRARY}
)
