cmake_minimum_required(VERSION 3.13)
project(example C)

find_package(dtl 7 REQUIRED)
find_package(dtl 9 QUIET)
if(dtl_FOUND)
  message(FATAL_ERROR "version 9 should not be found")
endif()
find_package(dtl REQUIRED)

add_executable(shared example.c)
target_link_libraries(shared dtl::dtl)
add_executable(static example.c)
target_link_libraries(static dtl::static)
