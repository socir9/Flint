cmake_minimum_required(VERSION 3.21)
project(orbitchat_network_helpers C)

include(FetchContent)

option(ORBITCHAT_BUILD_NATIVE_TESTS "Build native network helper unit tests" OFF)

set(BUILD_CLI_CLIENT OFF CACHE BOOL "Do not ship the upstream test CLI" FORCE)
set(BUILD_SERVER OFF CACHE BOOL "Do not build the protocol test server" FORCE)
set(BUILD_TESTS OFF CACHE BOOL "Do not build upstream test targets here" FORCE)
set(ENABLE_NATPMP_SUPPORT ON CACHE BOOL "Enable standards-based NAT-PMP fallback" FORCE)

FetchContent_Declare(
  pcpnatpmp
  GIT_REPOSITORY https://github.com/libpcpnatpmp/libpcpnatpmp.git
  GIT_TAG 866d283da99f5e98eecff702a8df63e2ae57ffca
  GIT_SHALLOW FALSE
)
FetchContent_MakeAvailable(pcpnatpmp)

FetchContent_Declare(
  miniupnp
  GIT_REPOSITORY https://github.com/miniupnp/miniupnp.git
  GIT_TAG bf4215a7574f88aa55859db9db00e3ae58cf42d6
  GIT_SHALLOW FALSE
  SOURCE_SUBDIR miniupnpc
)
set(UPNPC_BUILD_STATIC ON CACHE BOOL "Build the static MiniUPnP client" FORCE)
set(UPNPC_BUILD_SHARED OFF CACHE BOOL "Avoid a shared host helper dependency" FORCE)
set(UPNPC_BUILD_TESTS OFF CACHE BOOL "Use repo tests instead" FORCE)
set(UPNPC_BUILD_SAMPLE OFF CACHE BOOL "Do not install sample clients" FORCE)
set(UPNPC_NO_INSTALL ON CACHE BOOL "Keep the helper install tree self-contained" FORCE)
FetchContent_MakeAvailable(miniupnp)

add_library(orbitchat_network_validation STATIC src/network_validation.c)
target_compile_features(orbitchat_network_validation PRIVATE c_std_11)
target_compile_options(orbitchat_network_validation PRIVATE -Wall -Wextra -Werror)
target_include_directories(orbitchat_network_validation PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src")

add_library(orbitchat_upnp_mapping STATIC src/upnp_mapping.c)
target_compile_features(orbitchat_upnp_mapping PRIVATE c_std_11)
target_compile_options(orbitchat_upnp_mapping PRIVATE -Wall -Wextra -Werror)
target_link_libraries(orbitchat_upnp_mapping PUBLIC orbitchat_network_validation)
target_include_directories(orbitchat_upnp_mapping PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src")

add_executable(orbitchat-pcpctl src/pcpctl.c)
target_compile_features(orbitchat-pcpctl PRIVATE c_std_11)
target_compile_options(orbitchat-pcpctl PRIVATE -Wall -Wextra -Werror)
target_include_directories(orbitchat-pcpctl PRIVATE
  "${pcpnatpmp_SOURCE_DIR}/lib/src"
  "${pcpnatpmp_SOURCE_DIR}/lib/src/net"
)
target_link_libraries(orbitchat-pcpctl PRIVATE pcpnatpmp orbitchat_network_validation)

add_executable(orbitchat-upnpctl src/upnpctl.c)
target_compile_features(orbitchat-upnpctl PRIVATE c_std_11)
target_compile_options(orbitchat-upnpctl PRIVATE -Wall -Wextra -Werror)
target_link_libraries(orbitchat-upnpctl PRIVATE libminiupnpc-static orbitchat_upnp_mapping)

install(TARGETS orbitchat-pcpctl orbitchat-upnpctl RUNTIME DESTINATION bin)

if(ORBITCHAT_BUILD_NATIVE_TESTS)
  enable_testing()
  add_executable(orbitchat-native-tests tests/native_helpers_test.c)
  target_compile_features(orbitchat-native-tests PRIVATE c_std_11)
  target_compile_options(orbitchat-native-tests PRIVATE -Wall -Wextra -Werror)
  target_link_libraries(orbitchat-native-tests PRIVATE orbitchat_upnp_mapping)
  add_test(NAME orbitchat-native-tests COMMAND orbitchat-native-tests)
endif()
