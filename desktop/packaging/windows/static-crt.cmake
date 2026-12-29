# Toolchain file for llama.cpp's CMake build on Windows (MSVC), passed by .cargo/config.toml.
#
# llama.cpp's CMake policies pick the C runtime through CMAKE_MSVC_RUNTIME_LIBRARY (CMP0091),
# whose default is the DLL runtime (/MD). That wins over the /MT that llama-cpp-sys-2 passes
# in the compiler flags for LLAMA_STATIC_CRT, so the objects came out /MD and the .exe, linked
# against the static runtime (+crt-static), failed with unresolved __imp_ symbols. This picks
# the static, non-debug runtime that Rust links in every profile.
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded")
