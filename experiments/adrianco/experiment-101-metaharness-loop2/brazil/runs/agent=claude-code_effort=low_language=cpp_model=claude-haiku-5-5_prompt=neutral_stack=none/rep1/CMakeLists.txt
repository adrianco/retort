cmake_minimum_required(VERSION 3.16)
project(brazilian_soccer_mcp LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
  set(CMAKE_BUILD_TYPE Release CACHE STRING "Build type" FORCE)
endif()

add_compile_options(-Wall -Wextra -Wpedantic)

add_library(soccer_core STATIC
  src/json.cpp
  src/csv.cpp
  src/text.cpp
  src/team.cpp
  src/dataset.cpp
  src/query.cpp
  src/report.cpp
  src/nl.cpp
  src/tools.cpp
  src/mcp_server.cpp
)
target_include_directories(soccer_core PUBLIC src)

add_executable(brazilian_soccer_mcp src/main.cpp)
target_link_libraries(brazilian_soccer_mcp PRIVATE soccer_core)

enable_testing()
add_executable(soccer_tests tests/test_main.cpp)
target_link_libraries(soccer_tests PRIVATE soccer_core)
target_compile_definitions(soccer_tests PRIVATE
  SOCCER_DATA_DIR="${CMAKE_SOURCE_DIR}/data/kaggle"
  SOCCER_FIXTURE_DIR="${CMAKE_SOURCE_DIR}/tests/fixtures")
add_test(NAME soccer_tests COMMAND soccer_tests)
