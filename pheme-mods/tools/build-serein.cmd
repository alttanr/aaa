@echo off
rem Builds Serein the way official Windows releases are built (release, no development data dir).
rem Usage: build-serein.cmd <serein source folder> <vcvars64.bat path> [libclang folder] [quick]
rem   quick: the Serein Mods "modfast" profile (tools\serein-profiles.toml) for trying patches
rem   fast; its exe lands in target\modfast. Leave it out for the full build that gets installed.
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
rem Faster builds than the official release profile (fat LTO, 1 codegen unit): thin LTO across
rem 16 units keeps full optimisation (opt-level 3) and costs only a few percent of speed.
rem No debug-info file either (the 278 MB serein.pdb): quicker to build, no speed cost; crash
rem reports lose file and line numbers.
rem Set SEREIN_MODS_OFFICIAL_PROFILE=1 to build exactly like official releases instead.
if not "%SEREIN_MODS_OFFICIAL_PROFILE%"=="1" (
  set "CARGO_PROFILE_RELEASE_LTO=thin"
  set "CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16"
  set "CARGO_PROFILE_RELEASE_DEBUG=false"
)
rem CMake cannot always find Visual Studio on its own; Ninja uses the compiler loaded above.
where ninja >nul 2>nul && set "CMAKE_GENERATOR=Ninja"
cd /d "%~1" || exit /b 1
rem Set SEREIN_MODS_LLD=1 to link with the lld linker that ships with Rust (faster than MSVC's
rem link.exe). Off by default: on 2026-12-07 it reported success for the large test programs
rem without writing them.
if "%SEREIN_MODS_LLD%"=="1" (
  for /f "delims=" %%s in ('rustc --print sysroot') do (
    if exist "%%s\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe" (
      set "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=%%s\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe"
    )
  )
)
set "SEREIN_MODS_PROFILE=--release"
if /i "%~4"=="quick" set "SEREIN_MODS_PROFILE=--profile modfast"
rem rust-toolchain.toml in the source picks (and rustup installs) the pinned Rust version.
rem --timings writes target\cargo-timings\cargo-timing.html: how long each crate took.
cargo --config "%~dp0serein-profiles.toml" build %SEREIN_MODS_PROFILE% --locked --timings -p serein --no-default-features
exit /b %errorlevel%
