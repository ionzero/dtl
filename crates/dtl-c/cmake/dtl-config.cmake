# find_package(dtl) gives two targets:
#   dtl::dtl     the shared library
#   dtl::static  the static library
if(TARGET dtl::dtl)
  return()
endif()

get_filename_component(_dtl_lib "${CMAKE_CURRENT_LIST_DIR}/../.." ABSOLUTE)
get_filename_component(_dtl_include "${_dtl_lib}/../include" ABSOLUTE)

if(APPLE)
  set(_dtl_shared "${_dtl_lib}/libdtl.dylib")
else()
  set(_dtl_shared "${_dtl_lib}/libdtl.so")
endif()

add_library(dtl::dtl SHARED IMPORTED)
set_target_properties(dtl::dtl PROPERTIES
  IMPORTED_LOCATION "${_dtl_shared}"
  INTERFACE_INCLUDE_DIRECTORIES "${_dtl_include}")

find_package(Threads REQUIRED)
add_library(dtl::static STATIC IMPORTED)
set_target_properties(dtl::static PROPERTIES
  IMPORTED_LOCATION "${_dtl_lib}/libdtl.a"
  INTERFACE_INCLUDE_DIRECTORIES "${_dtl_include}"
  INTERFACE_LINK_LIBRARIES "Threads::Threads;${CMAKE_DL_LIBS};m")
