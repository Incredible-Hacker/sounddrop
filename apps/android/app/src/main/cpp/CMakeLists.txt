cmake_minimum_required(VERSION 3.22.1)
project(sounddrop_aaudio LANGUAGES CXX)

add_library(sounddrop_aaudio SHARED
    sounddrop_aaudio.cpp
)

find_library(log-lib log)
find_library(aaudio-lib aaudio)

target_link_libraries(sounddrop_aaudio
    ${aaudio-lib}
    ${log-lib}
)
