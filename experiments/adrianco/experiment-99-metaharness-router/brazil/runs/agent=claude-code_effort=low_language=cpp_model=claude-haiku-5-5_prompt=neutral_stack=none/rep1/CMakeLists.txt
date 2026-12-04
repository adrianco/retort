cmake_minimum_required(VERSION 3.16)
project(brazilian_soccer_mcp LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
  set(CMAKE_BUILD_TYPE Release CACHE STRING "Build type" FORCE)
endif()

add_library(soccer_core
  src/json.cpp
  src/csv.cpp
  src/text_utils.cpp
  src/dataset.cpp
  src/queries.cpp
  src/tools.cpp
  src/mcp_server.cpp
)
target_include_directories(soccer_core PUBLIC src)
target_compile_options(soccer_core PRIVATE $<$<CXX_COMPILER_ID:AppleClang,Clang,GNU>:-Wall -Wextra -Wpedantic>)

add_executable(brazilian-soccer-mcp src/main.cpp)
target_link_libraries(brazilian-soccer-mcp PRIVATE soccer_core)

enable_testing()
add_executable(soccer_tests
  tests/bdd.hpp
  tests/test_runner.cpp
  tests/test_parsing.cpp
  tests/test_queries.cpp
  tests/test_tools.cpp
  tests/test_server.cpp
  tests/test_data_files.cpp
)
target_link_libraries(soccer_tests PRIVATE soccer_core)
target_compile_definitions(soccer_tests PRIVATE SOCCER_DATA_DIR="${CMAKE_CURRENT_SOURCE_DIR}/data/kaggle")
add_test(NAME soccer_tests COMMAND soccer_tests)
