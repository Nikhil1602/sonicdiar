# Dot-source in PowerShell before building on Windows:  . tools\dev\env-windows.ps1
# The PowerShell twin of env-windows.sh (Git Bash); keep the two in step.
#
# 1. Toolchain: whisper.cpp is built with Visual Studio. Where rustup's default host is
#    windows-gnu, "1.94" in rust-toolchain.toml selects the GNU toolchain, whose build asks
#    CMake for "MinGW Makefiles" and fails. The MSVC toolchain is selected for this window.
# 2. CMake: Visual Studio's bundled CMake if none is on PATH.
# 3. libclang for bindgen: LIBCLANG_PATH, unless it is already set.
# 4. Optimization flags: see env-windows.sh.
# 5. GPU builds (--features vulkan):  . tools\dev\env-windows.ps1 gpu
#    MSBuild cannot write a path longer than 260 characters, and whisper.cpp builds its shader
#    tool about 230 characters below the target directory, so the build fails with
#    "FTK1011: could not create the new file tracking log file" in a project folder of
#    ordinary depth. With `gpu`, the build goes to a short folder at the root of the drive.
if (-not $env:RUSTUP_TOOLCHAIN) {
    $rustHost = (& rustc -vV 2>$null | Select-String '^host:' | Out-String)
    if ($rustHost -match 'windows-gnu') { $env:RUSTUP_TOOLCHAIN = '1.94-x86_64-pc-windows-msvc' }
}
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
    foreach ($v in '18', '2022') {
        $d = "C:\Program Files\Microsoft Visual Studio\$v\Community\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin"
        if (Test-Path "$d\cmake.exe") { $env:PATH = "$d;$env:PATH"; break }
    }
}
if (-not $env:LIBCLANG_PATH) { $env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin' }
$env:CMAKE_C_FLAGS_RELEASE = '-O2 -Ob2 -DNDEBUG -nologo -MD -Brepro -W0'
$env:CMAKE_CXX_FLAGS_RELEASE = '-O2 -Ob2 -DNDEBUG -utf-8 -nologo -MD -Brepro -W0'

if ($args -contains 'gpu' -and -not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = (Split-Path -Qualifier (Get-Location).Path) + '\sdt'
}

$cmake = Get-Command cmake -ErrorAction SilentlyContinue
Write-Host ('Rust toolchain: ' + $(if ($env:RUSTUP_TOOLCHAIN) { $env:RUSTUP_TOOLCHAIN } else { 'as rustup selects' }))
Write-Host ('CMake:          ' + $(if ($cmake) { $cmake.Source } else { 'NOT FOUND: install CMake, or the C++ CMake tools of Visual Studio' }))
Write-Host ('libclang:       ' + $(if (Test-Path (Join-Path $env:LIBCLANG_PATH 'libclang.dll')) { $env:LIBCLANG_PATH } else { "NOT FOUND in $env:LIBCLANG_PATH: set LIBCLANG_PATH to the folder with libclang.dll" }))
Write-Host ('Build folder:   ' + $(if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target (for --features vulkan, source this script with: gpu)' }))
