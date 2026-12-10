<#
.SYNOPSIS
  Serein Mods updater: builds the newest Serein release with your mods and installs it.

.DESCRIPTION
  1. Asks GitHub which Serein release is newest (read-only; nothing is uploaded).
  2. Checks that release's source out in ..\serein-src and applies patches\*.patch.
  3. Builds it the way official Windows releases are built (same data folder and login).
  4. Waits for Serein to close, backs up the current serein.exe and installs the new one.

  If a patch no longer fits a new release, or the build fails, nothing is installed and
  your current Serein keeps working. The log says which step failed.

.EXAMPLE
  .\Update-Serein.ps1            # update to the newest release if it isn't installed yet
  .\Update-Serein.ps1 -Force     # rebuild and reinstall the current release
  .\Update-Serein.ps1 -Force -Quick  # faster build for trying patches (no LTO, a few % slower)
  .\Update-Serein.ps1 -Restore   # put the official Serein back
#>
[CmdletBinding()]
param(
	# Build this release tag (for example v1.0.0-nightly.20261205.116) instead of the newest.
	[string]$Tag,
	# Rebuild even when this release is already installed with mods.
	[switch]$Force,
	# Build only; don't install.
	[switch]$NoInstall,
	# Put back the official serein.exe saved before the first modded install.
	[switch]$Restore,
	# Only follow full releases, skipping nightlies.
	[switch]$Stable,
	# Build with the faster "modfast" profile (tools\serein-profiles.toml: no LTO, incremental)
	# for trying patches; it runs a few percent slower than the normal build.
	[switch]$Quick
)

$ErrorActionPreference = 'Stop'
$Mods = $PSScriptRoot
$Src = Join-Path (Split-Path $Mods -Parent) 'pheme-src'
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Serein'
$InstalledExe = Join-Path $InstallDir 'serein.exe'
$StateFile = Join-Path $Mods 'state.json'
$Backups = Join-Path $Mods 'backups'
$Logs = Join-Path $Mods 'logs'
$OfficialBackup = Join-Path $Backups 'serein-official.exe'

function Say([string]$Message) { Write-Host "[Serein Mods] $Message" }
function Stop-With([string]$Message) {
	Write-Host "[Serein Mods] $Message" -ForegroundColor Red
	exit 1
}

function Get-SereinProcess {
	Get-Process -Name serein -ErrorAction SilentlyContinue |
		Where-Object { $_.Path -and $_.Path -like "$InstallDir*" }
}

function Wait-SereinClosed {
	if (-not (Get-SereinProcess)) { return $false }
	Say 'Serein is open. Close it (including from the tray) to finish installing. Waiting...'
	while (Get-SereinProcess) { Start-Sleep -Seconds 3 }
	return $true
}

function Find-VcVars {
	$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
	if (Test-Path $vswhere) {
		$path = & $vswhere -latest -products * -property installationPath 2>$null | Select-Object -First 1
		if ($path) {
			$candidate = Join-Path $path 'VC\Auxiliary\Build\vcvars64.bat'
			if (Test-Path $candidate) { return $candidate }
		}
	}
	foreach ($root in @("$env:ProgramFiles\Microsoft Visual Studio", "${env:ProgramFiles(x86)}\Microsoft Visual Studio")) {
		if (-not (Test-Path $root)) { continue }
		$found = Get-ChildItem $root -Filter vcvars64.bat -Recurse -Depth 6 -ErrorAction SilentlyContinue |
			Select-Object -First 1
		if ($found) { return $found.FullName }
	}
	return $null
}

function Find-LibClang {
	foreach ($dir in @($env:LIBCLANG_PATH, "$env:ProgramFiles\LLVM\bin", 'C:\MinGW\bin')) {
		if ($dir -and (Test-Path (Join-Path $dir 'libclang.dll'))) { return $dir }
	}
	return $null
}

# Windows PowerShell turns a native command's stderr into errors when it is redirected, and git
# reports ordinary progress there, so judge git by its exit code only.
function Invoke-Git {
	$saved = $ErrorActionPreference
	$ErrorActionPreference = 'Continue'
	try {
		& git @args 2>&1 | ForEach-Object { "$_" } | Write-Verbose
		return $LASTEXITCODE
	} finally {
		$ErrorActionPreference = $saved
	}
}

function Get-State {
	if (Test-Path $StateFile) { return Get-Content $StateFile -Raw | ConvertFrom-Json }
	return $null
}

New-Item -ItemType Directory -Force -Path $Backups, $Logs | Out-Null

# One run at a time: two runs would reset and build the same source folder under each other.
$lock = New-Object System.Threading.Mutex($false, 'Local\SereinModsUpdater')
if (-not $lock.WaitOne(0)) {
	Stop-With 'Another Serein Mods update is already running. Let it finish first.'
}

# --- Restore the official build -------------------------------------------------------------
if ($Restore) {
	if (-not (Test-Path $OfficialBackup)) { Stop-With 'No official serein.exe was saved, so there is nothing to restore.' }
	$wasOpen = Wait-SereinClosed
	Copy-Item $OfficialBackup $InstalledExe -Force
	Remove-Item $StateFile -ErrorAction SilentlyContinue
	Say 'The official Serein is back. Its in-app updater works again.'
	if ($wasOpen) { Start-Process $InstalledExe }
	exit 0
}

# --- Which release ---------------------------------------------------------------------------
if (-not $Tag) {
	Say 'Checking for the newest Serein release...'
	$releases = Invoke-RestMethod -Uri 'https://api.github.com/repos/ViceVerse-cz/Serein/releases?per_page=20' `
		-Headers @{ 'User-Agent' = 'serein-mods-updater'; 'Accept' = 'application/vnd.github+json' }
	$release = $releases | Where-Object { -not $_.draft -and (-not $Stable -or -not $_.prerelease) } |
		Select-Object -First 1
	if (-not $release) { Stop-With 'GitHub listed no usable Serein release.' }
	$Tag = $release.tag_name
}
$state = Get-State
if ($state -and $state.tag -eq $Tag -and -not $Force) {
	Say "Serein $Tag with your mods is already installed. Nothing to do (use -Force to rebuild)."
	exit 0
}
Say "Building Serein $Tag with your mods."

# --- Source and patches ----------------------------------------------------------------------
if (-not (Test-Path (Join-Path $Src '.git'))) {
	Say 'Downloading Serein source (first run)...'
	if ((Invoke-Git clone --quiet --filter=blob:none --no-checkout https://github.com/ViceVerse-cz/Serein $Src) -ne 0) {
		Stop-With 'Could not download the Serein source.'
	}
}

# Back to the untouched release: drops the previous release's patched files (staged or not).
function Reset-Source {
	(Invoke-Git -C $Src reset --hard --quiet) -bor
		(Invoke-Git -C $Src checkout --quiet --force $Tag) -bor
		(Invoke-Git -C $Src clean -fdq -e target)
}

# The patch is stored with LF endings and applied to a CRLF checkout; pin the conversion so
# a different global git setting can't turn every line into a change.
Invoke-Git -C $Src config core.autocrlf true | Out-Null
if ((Invoke-Git -C $Src fetch --quiet --force origin "refs/tags/${Tag}:refs/tags/${Tag}") -ne 0) {
	Stop-With "Could not fetch Serein $Tag."
}
if ((Reset-Source) -ne 0) { Stop-With "Could not check out Serein $Tag." }

foreach ($patch in Get-ChildItem (Join-Path $Mods 'patches') -Filter *.patch | Sort-Object Name) {
	# A fix Serein has since shipped itself applies in reverse: skip it instead of failing.
	if ((Invoke-Git -C $Src apply --reverse --check --whitespace=nowarn $patch.FullName) -eq 0) {
		Say "$($patch.Name) is already part of Serein $Tag; skipping it (you can delete it)."
		continue
	}
	if ((Invoke-Git -C $Src apply --3way --whitespace=nowarn $patch.FullName) -ne 0) {
		Reset-Source | Out-Null
		$hint = if ($patch.Name -like '0001-*') {
			'The patch needs updating for this release.'
		} else {
			'If this release fixed the same problem its own way, delete this patch; otherwise it needs updating.'
		}
		Stop-With ("$($patch.Name) no longer fits Serein $Tag (Serein changed the code it hooks into). " +
			"Nothing was installed; your current Serein still works. $hint")
	}
	Say "Applied $($patch.Name)"
}

# --- Build ------------------------------------------------------------------------------------
$vcvars = Find-VcVars
if (-not $vcvars) { Stop-With 'Visual Studio C++ build tools were not found.' }
$libclang = Find-LibClang
if (-not $libclang) { Stop-With 'libclang.dll was not found. Install LLVM or set LIBCLANG_PATH.' }
$log = Join-Path $Logs "build-$Tag.log"
Say "Compiling (a first build takes a long time, later ones are faster). Log: $log"
$ErrorActionPreference = 'Continue'
$mode = if ($Quick) { 'quick' } else { '' }
& cmd.exe /d /c "call `"$Mods\tools\build-serein.cmd`" `"$Src`" `"$vcvars`" `"$libclang`" $mode > `"$log`" 2>&1"
$code = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
$built = Join-Path $Src $(if ($Quick) { 'target\modfast\serein.exe' } else { 'target\release\serein.exe' })
if ($code -ne 0 -or -not (Test-Path $built)) {
	Stop-With "The build failed, so nothing was installed; your current Serein still works. See $log"
}
Say 'Build finished.'
if ($NoInstall) {
	Say "Built: $built (not installed because of -NoInstall)."
	exit 0
}

# --- Install ----------------------------------------------------------------------------------
if (-not (Test-Path $InstalledExe)) { Stop-With "Serein isn't installed at $InstallDir." }
$wasOpen = Wait-SereinClosed
if (-not $state -and -not (Test-Path $OfficialBackup)) {
	# First modded install: keep the official build so -Restore can bring it back.
	Copy-Item $InstalledExe $OfficialBackup
	Say "Saved the official serein.exe to $OfficialBackup"
}
Copy-Item $InstalledExe (Join-Path $Backups 'serein-previous.exe') -Force
Copy-Item $built $InstalledExe -Force
@{ tag = $Tag; installed_at = (Get-Date).ToString('s') } | ConvertTo-Json |
	Set-Content -Path $StateFile -Encoding UTF8
Say "Installed Serein $Tag with your mods."
if ($wasOpen) { Start-Process $InstalledExe }

