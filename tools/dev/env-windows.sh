# Source in Git Bash before building sd-asr (whisper.cpp) on Windows:  . tools/dev/env-windows.sh
# (PowerShell:  . tools\dev\env-windows.ps1)
#
# 1. CMake: Visual Studio's bundled CMake if none is on PATH.
# 2. libclang for bindgen: set LIBCLANG_PATH to a directory containing libclang.dll (LLVM, or
#    `pip install --target <dir> libclang` and use <dir>/clang/native).
# 3. Optimization: the `cmake` crate replaces CMake's release flags on MSVC with flags that lack
#    /O2, which made whisper.cpp ~9x slower (measured, docs/m3-report.md). whisper-rs-sys
#    forwards CMAKE_* variables, so the release flags are set explicitly. Dash-style flags are
#    used because Git Bash rewrites /O2 into a path.
# 4. GPU builds (--features vulkan):  . tools/dev/env-windows.sh gpu
#    MSBuild cannot write a path longer than 260 characters, and whisper.cpp builds its shader
#    tool about 230 characters below the target directory, so the build fails with
#    "FTK1011: could not create the new file tracking log file" in a project folder of
#    ordinary depth. With `gpu`, the build goes to a short folder at the root of the drive.
if ! command -v cmake >/dev/null 2>&1; then
    for v in 18 2022; do
        d="/c/Program Files/Microsoft Visual Studio/$v/Community/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin"
        [ -x "$d/cmake.exe" ] && export PATH="$d:$PATH" && break
    done
fi
: "${LIBCLANG_PATH:=C:\Program Files\LLVM\bin}"
export LIBCLANG_PATH
export CMAKE_C_FLAGS_RELEASE="-O2 -Ob2 -DNDEBUG -nologo -MD -Brepro -W0"
export CMAKE_CXX_FLAGS_RELEASE="-O2 -Ob2 -DNDEBUG -utf-8 -nologo -MD -Brepro -W0"
if [ "${1:-}" = gpu ] && [ -z "${CARGO_TARGET_DIR:-}" ]; then
    export CARGO_TARGET_DIR="$(pwd -W 2>/dev/null | cut -c1-2)\\sdt"
fi
