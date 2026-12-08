# Building and testing on this PC

Run builds from **PowerShell or cmd**, not Git Bash: Git Bash's coreutils `link` shadows the
MSVC linker. Long builds go in the background.

## Serein (the modded app)

```powershell
& "G:\ai\DISCORD\serein-mods\tools\build-serein.cmd" "G:\ai\DISCORD\serein-src" "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" "C:\MinGW\bin"
```

Result: `serein-src\target\release\serein.exe`. The script builds `-p serein
--no-default-features` (without that flag the app uses a separate development data folder and
the user's login would be missing), with thin LTO / 16 codegen units unless
`SEREIN_MODS_OFFICIAL_PROFILE=1`. A full rebuild takes tens of minutes; changing those profile
settings rebuilds every crate.

### Known failures

| Symptom | Fix |
|---|---|
| `linker link.exe not found` | vcvars wasn't loaded in the same cmd. Build through the script; don't put `%PATH%` on the same `cmd /c` line as `call vcvars64.bat` (it expands before vcvars runs) |
| CMake: `could not find any instance of Visual Studio` | The script sets `CMAKE_GENERATOR=Ninja` (Ninja from C:\MinGW\bin) |
| CMake: `generator Ninja does not match the generator used previously` | Delete `target\release\build\btls-sys*` and rebuild |
| bindgen / libclang errors | `LIBCLANG_PATH=C:\MinGW\bin` (third script argument) |
| `rustup` toolchain missing | `rust-toolchain.toml` pins it; `rustup toolchain install <ver> --profile minimal -t wasm32-unknown-unknown` |

## Refresh the patch (after any source change)

```bash
cd /g/ai/DISCORD/serein-src
# include the new files in the diff
git add -N crates/ui/src/mods.rs crates/client-core/src/mods_bridge.rs crates/discord-api/src/mods.rs apps/desktop/src/mods_net.rs
git diff HEAD --output=../serein-mods/patches/0001-serein-mods.patch
cp ../serein-mods/patches/0001-serein-mods.patch ../serein-mods/backups/0001-serein-mods.patch.bak
```

- `HEAD`, because `git apply --3way` stages what it applied and a plain `git diff` would drop it.
- `--output`, because PowerShell's `>` can write UTF-16 or a BOM, which `git apply` rejects.
- While new code is untested, write it to `../serein-mods/wip/0001-serein-mods-wip.patch`
  instead, so `patches\` keeps the version that builds.
- Hooks in upstream files must stay small (a few lines each); the new mod files make up the
  rest of the patch. If `--stat` shows thousands of changed lines in upstream files, line
  endings flipped. The repo needs `core.autocrlf=true` (the
  index stores LF, the checkout is CRLF), which the updater sets; don't change it.

Check it applies to a clean tag in a throwaway worktree:
`git worktree add --detach ../.patchcheck <tag>`, then `git -C ../.patchcheck apply --check <patch>`,
then `git worktree remove --force ../.patchcheck`.

## Plugins

```powershell
cmd /d /c "call `"<vcvars64.bat>`" >nul && cd /d G:\ai\DISCORD\serein-mods\plugins && python generate.py && cargo fmt --all && cargo build --release --target wasm32-unknown-unknown && cargo clippy --release --target wasm32-unknown-unknown -- -D warnings"
```

Pack each one (ids with `-` become `_` in the wasm name):

```bash
python -I ../../serein-src/extensions/pack.py <id>/manifest.json target/wasm32-unknown-unknown/release/<id_>.wasm packages/<id>.serein-extension
```

Validate: `catalog.validate(bytes)` from `serein-src/extensions/catalog.py` for every package.

## Host-runtime tests

`plugins/tests/vencord_toggles.rs` loads each package through Serein's real package parser and
Wasm runtime and checks the tweaks, panels and saved settings. Copy it to
`serein-src/crates/extensions/tests/`, set `TOGGLE_PACKAGES` to `serein-mods\plugins\packages`, and run
`cargo test -p extensions --test vencord_toggles` (inside vcvars). It also passes against an
unmodified Serein checkout, which proves Vencord Tweaks degrades safely on the official build.
Delete the copied test file before regenerating the patch so it doesn't end up in it.

## Installing a plugin update into Serein

Settings > Extensions > **Import package…** → pick the `.serein-extension` → turn on each
permission switch → **Enable**. If you drive this with computer use, zoom in to check the
switches really turned on before you click Enable. They sit further right than they look.
