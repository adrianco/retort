cmake_minimum_required(VERSION 3.16)
project(brazilian_soccer_mcp LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
  set(CMAKE_BUILD_TYPE Release CACHE STRING "Build type" FORCE)
endif()

if(CMAKE_CXX_COMPILER_ID MATCHES "Clang|GNU")
  add_compile_options(-Wall -Wextra -Wpedantic)
endif()

# Core library: CSV/JSON/text helpers, dataset loading, queries, MCP dispatch.
add_library(bsmcp_core
  src/json.cpp
  src/csv.cpp
  src/text.cpp
  src/loaders.cpp
  src/queries.cpp
  src/tools.cpp
  src/mcp_server.cpp
)
target_include_directories(bsmcp_core PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/src)

add_executable(bsmcp_server src/main.cpp)
target_link_libraries(bsmcp_server PRIVATE bsmcp_core)

enable_testing()
add_executable(bsmcp_tests
  tests/test_main.cpp
  tests/test_json_csv_text.cpp
  tests/test_dataset_queries.cpp
  tests/test_mcp.cpp
)
target_include_directories(bsmcp_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/tests)
target_compile_definitions(bsmcp_tests PRIVATE BSMCP_SOURCE_DIR="${CMAKE_CURRENT_SOURCE_DIR}")
target_link_libraries(bsmcp_tests PRIVATE bsmcp_core)
add_test(NAME bsmcp_tests COMMAND bsmcp_tests)
