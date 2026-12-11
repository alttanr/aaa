<#
.SYNOPSIS
Builds aaa.exe as a numbered release and publishes it on GitHub, so every copy of aaa.exe
updates itself (it checks at launch and every 6 hours, downloads quietly, and swaps itself in
when it is closed).

.DESCRIPTION
1. Picks the next version, 1.YYYYMMDD.N (N counts that day's releases), from the repository's
   release tags.
2. Builds aaa.exe with that version built in (SEREIN_MODS_AAA=1, SEREIN_MODS_AAA_VERSION).
3. Copies it to -Output, keeping the one it replaces as aaa-previous.exe beside it.
4. Packs aaa-v<version>-Windows-X64.zip (aaa.exe only), keeps aaa.exe in -Archive, and makes
   aaa-v<version>-from-v<previous>.patch from the previous release's kept aaa.exe (see
   serein-mods\tools\aaa-delta). SHA256SUMS.txt lists the zip, the patch and the new aaa.exe.
5. Pushes them, with the notes, to the temporary branch `aaa-release-upload` using your normal
   git sign-in. The repository's "Publish aaa release" workflow (.github/workflows) checks the
   checksum, creates the GitHub release and deletes the branch. No GitHub CLI needed.

GitHub limits: release files may be up to 2 GiB each, but a pushed file must stay under 100 MB.
The zip is about 40-50 MB, so it fits; the script stops if it ever doesn't (use -Small then).
Never commit aaa.exe to main.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File serein-mods\tools\publish-aaa.ps1 -Notes "Vencord cards"
#>
param(
	[string]$Repo = 'alttanr/aaa',
	[string]$Source = (Join-Path $PSScriptRoot '..\..\pheme-src'),
	[string]$Output = 'G:\ai\DISCORD\pheme.exe',
	[string]$TargetDir = 'G:\ai\DISCORD\aaa-target',
	[string]$VcVars = 'C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat',
	[string]$LibClang = 'C:\MinGW\bin',
	# Release notes: plain lines; lines starting with "- " show as bullets in aaa's update log.
	[string]$Notes = '',
	# Full link-time optimisation: about 9% smaller, but about 51 minutes instead of 15.
	[switch]$Small,
	# Build and pack only; publish nothing.
	[switch]$NoPublish,
	# Bump the first x (1.(X+1).0) for big changes/proper version updates instead of the second x (1.X.(Y+1)).
	[switch]$Major,
	# Where every published aaa.exe is kept (one folder per tag) to make the next patch from.
	[string]$Archive = 'G:\ai\DISCORD\aaa-releases',
	# The patch maker (serein-mods\tools\aaa-delta, built with cargo).
	[string]$Delta = 'G:\ai\DISCORD\aaa-delta-target\release\aaa-delta.exe'
)
$ErrorActionPreference = 'Stop'
$Source = (Resolve-Path $Source).Path
$tools = $PSScriptRoot

function Say([string]$text) { Write-Host "[publish-aaa] $text" }

$remote = "https://github.com/$Repo.git"

# --- 1. Version -------------------------------------------------------------------------------
$taken = @(git ls-remote --tags $remote "v1.*" 2>$null | ForEach-Object { ($_ -split 'refs/tags/')[-1] })
if ($LASTEXITCODE -ne 0) { throw "Cannot read the release tags of $Repo." }
$semver = @($taken | ForEach-Object {
	if ($_ -match '^v1\.(\d+)\.(\d+)$' -and [int]$Matches[1] -lt 10000) {
		[PSCustomObject]@{ Minor = [int]$Matches[1]; Patch = [int]$Matches[2] }
	}
} | Sort-Object Minor, Patch)
if ($semver.Count -eq 0) {
	$version = '1.1.0'
} else {
	$latest = $semver[-1]
	if ($Major) {
		$version = "1.$($latest.Minor + 1).0"
	} else {
		$version = "1.$($latest.Minor).$($latest.Patch + 1)"
	}
}
$tag = "v$version"
Say "Version $version"

# --- 2. Build ---------------------------------------------------------------------------------
$env:SEREIN_MODS_AAA = '1'
$env:SEREIN_MODS_AAA_VERSION = $version
$env:SEREIN_MODS_UPDATE_REPO = $Repo
$env:CARGO_TARGET_DIR = $TargetDir
if ($Small) { $env:SEREIN_MODS_OFFICIAL_PROFILE = '1' } else { Remove-Item Env:SEREIN_MODS_OFFICIAL_PROFILE -ErrorAction SilentlyContinue }
$log = Join-Path $env:TEMP "publish-aaa-$version.log"
Say "Building (log: $log)"
$start = Get-Date
cmd /d /c "call `"$tools\build-serein.cmd`" `"$Source`" `"$VcVars`" `"$LibClang`" > `"$log`" 2>&1"
if ($LASTEXITCODE -ne 0) { throw "The build failed (exit $LASTEXITCODE). See $log" }
$built = Join-Path $TargetDir 'release\serein.exe'
if (-not (Test-Path $built) -or (Get-Item $built).LastWriteTime -lt $start) { throw "No new build at $built. See $log" }
Say ("Built in {0:N0} minutes" -f ((Get-Date) - $start).TotalMinutes)

# --- 3. Local copy ----------------------------------------------------------------------------
$running = Get-Process | Where-Object { $_.Path -eq $Output }
if ($running) {
	# A running pheme.exe cannot be replaced; leave it alone and put the new one beside it.
	$beside = Join-Path (Split-Path $Output) 'pheme-new.exe'
	Copy-Item $built $beside -Force
	Say "pheme.exe is running, so the new build is at $beside. Close pheme and swap them by hand once."
} else {
	if (Test-Path $Output) { Copy-Item $Output (Join-Path (Split-Path $Output) 'pheme-previous.exe') -Force }
	Copy-Item $built $Output -Force
}

# --- 4. Pack ----------------------------------------------------------------------------------
$out = Join-Path (Split-Path $Output) "pheme-release-$version"
New-Item -ItemType Directory -Force $out | Out-Null
$stage = Join-Path $out 'stage'
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $built (Join-Path $stage 'pheme.exe') -Force
$zipName = "pheme-$version.zip"
$zip = Join-Path $out $zipName
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage 'pheme.exe') -DestinationPath $zip -CompressionLevel Optimal
$compatStage = Join-Path $out 'stage-compat'
New-Item -ItemType Directory -Force $compatStage | Out-Null
Copy-Item $built (Join-Path $compatStage 'aaa.exe') -Force
$compatZipName = "aaa-$tag-Windows-X64.zip"
$compatZip = Join-Path $out $compatZipName
if (Test-Path $compatZip) { Remove-Item $compatZip -Force }
Compress-Archive -Path (Join-Path $compatStage 'aaa.exe') -DestinationPath $compatZip -CompressionLevel Optimal
Remove-Item $compatStage -Recurse -Force
Remove-Item $stage -Recurse -Force
$sha = { param($path) (Get-FileHash $path -Algorithm SHA256).Hash.ToLowerInvariant() }
$builtHash = & $sha $built
$lines = @(
	"$(& $sha $zip)  $zipName",
	"$(& $sha $compatZip)  $compatZipName",
	"$builtHash  pheme-$tag-Windows-X64.exe",
	"$builtHash  aaa-$tag-Windows-X64.exe"
)
$mb = (Get-Item $zip).Length / 1MB
Say ("Packed {0} ({1:N1} MB)" -f $zipName, $mb)
if ((Get-Item $zip).Length -ge 95MB) { throw 'The zip is too close to GitHub''s 100 MB push limit. Rebuild with -Small.' }

# Every release's pheme.exe is kept, so the next release can ship a patch from it.
$kept = Join-Path $Archive $tag
New-Item -ItemType Directory -Force $kept | Out-Null
Copy-Item $built (Join-Path $kept 'pheme.exe') -Force
# Patch from the newest earlier release, when its exe is still here.
$patches = @()
$previous = @(git ls-remote --tags $remote 'v1.*' 2>$null | ForEach-Object { ($_ -split 'refs/tags/')[-1] } |
	Where-Object { $_ -match '^v1\.\d+\.\d+$' -and $_ -ne $tag } |
	Sort-Object { if ([int](($_ -split '\.')[1]) -lt 10000) { 1 } else { 0 } }, { [version]($_.Substring(1)) } -Descending) | Select-Object -First 1
$previousExe = if ($previous) {
	$p = Join-Path (Join-Path $Archive $previous) 'pheme.exe'
	if (Test-Path $p) { $p } else { Join-Path (Join-Path $Archive $previous) 'aaa.exe' }
}
if ($previousExe -and (Test-Path $previousExe)) {
	$patchName = "pheme-$tag-from-$previous.patch"
	$patch = Join-Path $out $patchName
	Say "Making a patch from $previous"
	& $Delta make $previousExe $built $patch
	if ($LASTEXITCODE -ne 0) { throw 'Making the patch failed.' }
	if ((Get-Item $patch).Length -lt (Get-Item $zip).Length) {
		$patches += $patch
		$lines += "$(& $sha $patch)  $patchName"
		$compatPatchName = "aaa-$tag-from-$previous.patch"
		$compatPatch = Join-Path $out $compatPatchName
		Copy-Item $patch $compatPatch -Force
		$patches += $compatPatch
		$lines += "$(& $sha $compatPatch)  $compatPatchName"
	} else {
		Say 'The patch is no smaller than the zip; publishing the zips only.'
		Remove-Item $patch
	}
	# Serein Mods: going back. A reverse patch rebuilds the previous pheme.exe from this one;
	# its own checksum and the previous exe's are listed here, so the app can check both.
	$backName = "pheme-$previous-from-$tag.patch"
	$back = Join-Path $out $backName
	Say "Making a patch back to $previous"
	& $Delta make $built $previousExe $back
	if ($LASTEXITCODE -ne 0) { throw 'Making the reverse patch failed.' }
	if ((Get-Item $back).Length -lt (Get-Item $zip).Length) {
		$patches += $back
		$lines += "$(& $sha $back)  $backName"
		$lines += "$(& $sha $previousExe)  pheme-$previous-Windows-X64.exe"
	} else {
		Remove-Item $back
	}
} elseif ($previous) {
	Say "No local copy of $previous (looked in $Archive); publishing the zips only."
}
$sums = Join-Path $out 'SHA256SUMS.txt'
[IO.File]::WriteAllText($sums, ($lines -join "`n") + "`n")

# --- 5. Publish -------------------------------------------------------------------------------
if ($NoPublish) { Say "Not published (-NoPublish). Files: $out"; return }
$body = if ($Notes) { $Notes } else { "- pheme $version" }
$upload = Join-Path $out 'upload'
if (Test-Path $upload) { Remove-Item $upload -Recurse -Force }
New-Item -ItemType Directory -Force $upload | Out-Null
Copy-Item $zip, $compatZip, $sums $upload
foreach ($p in $patches) { Copy-Item $p $upload }
# GitHub runs a pushed branch's own workflow files, so the upload carries the release workflow.
$workflows = Join-Path $upload '.github\workflows'
New-Item -ItemType Directory -Force $workflows | Out-Null
# Written with Unix line endings: the checkout may have Windows ones, which break bash steps.
$workflow = [IO.File]::ReadAllText((Join-Path $tools '..\..\.github\workflows\publish-aaa.yml'))
[IO.File]::WriteAllText((Join-Path $workflows 'publish-aaa.yml'), ($workflow -replace "`r`n", "`n"))
[IO.File]::WriteAllText((Join-Path $upload 'notes.md'), $body + "`n")
[IO.File]::WriteAllText((Join-Path $upload 'tag.txt'), $tag)
git -C $upload init -q
git -C $upload config core.autocrlf false
git -C $upload add -A
git -C $upload -c user.name=aaa-publisher -c user.email=aaa-publisher@users.noreply.github.com commit -q -m "aaa $version"
git -C $upload push -q --force $remote HEAD:refs/heads/aaa-release-upload
if ($LASTEXITCODE -ne 0) { throw 'Pushing the release upload failed.' }
Remove-Item $upload -Recurse -Force
Say "Uploaded. GitHub is creating the release..."
$deadline = (Get-Date).AddMinutes(10)
while ((Get-Date) -lt $deadline) {
	Start-Sleep -Seconds 15
	try {
		$release = Invoke-RestMethod "https://api.github.com/repos/$Repo/releases/tags/$tag" -Headers @{ 'User-Agent' = 'aaa-publisher' }
		if ($release.assets.Count -ge 2) {
			Say "Published ${tag}: $($release.html_url)"
			Say 'Every aaa.exe picks it up at its next launch or 6-hour check.'
			return
		}
	} catch {}
}
Say "Not published yet after 10 minutes; check the Actions tab: https://github.com/$Repo/actions"
