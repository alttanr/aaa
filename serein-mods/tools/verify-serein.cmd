@echo off
rem Serein Mods: checks the patched source without installing anything.
rem   1. cargo check of the app: compile errors in about a minute.
rem   2. The unit tests, built like the main build (release, thin LTO, 16 codegen units, no
rem      debug info), so they share its compiled dependencies.
rem Usage: verify-serein.cmd <serein source folder> <vcvars64.bat path> [libclang folder]
rem Set SEREIN_MODS_TEST_CRATES to test only some crates, e.g. "ui client-core".
rem Set SEREIN_MODS_QUICK_TESTS=1 to test in the "modfast" profile instead (no LTO, incremental).
rem Set SEREIN_MODS_LLD=1 to link with Rust's lld (see build-serein.cmd).
setlocal
call "%~2" >nul 2>nul
if errorlevel 1 (
  echo Could not load the Visual Studio build environment from "%~2"
  exit /b 1
)
if not "%~3"=="" (
  set "LIBCLANG_PATH=%~3"
  set "PATH=%PATH%;%~3"
)
set "CARGO_PROFILE_RELEASE_LTO=thin"
set "CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16"
set "CARGO_PROFILE_RELEASE_DEBUG=false"
where ninja >nul 2>nul && set "CMAKE_GENERATOR=Ninja"
cd /d "%~1" || exit /b 1
if "%SEREIN_MODS_LLD%"=="1" (
  for /f "delims=" %%s in ('rustc --print sysroot') do (
    if exist "%%s\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe" (
      set "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=%%s\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe"
    )
  )
)
set "SEREIN_MODS_PROFILE=--release"
if "%SEREIN_MODS_QUICK_TESTS%"=="1" set "SEREIN_MODS_PROFILE=--profile modfast"
set "CRATES=%SEREIN_MODS_TEST_CRATES%"
if "%CRATES%"=="" set "CRATES=model discord-protocol discord-api client-core local-store ui"
set "PKGS="
for %%c in (%CRATES%) do call set "PKGS=%%PKGS%% -p %%c"
echo ===== CHECK (app)
cargo --config "%~dp0serein-profiles.toml" check %SEREIN_MODS_PROFILE% --locked -p serein --no-default-features
if errorlevel 1 exit /b 1
echo ===== TESTS (%CRATES%)
cargo --config "%~dp0serein-profiles.toml" test %SEREIN_MODS_PROFILE% --locked --no-fail-fast %PKGS%
exit /b %errorlevel%
