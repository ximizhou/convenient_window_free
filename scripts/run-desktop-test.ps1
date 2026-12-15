# Cargo's test executables do not inherit Tauri's Common Controls v6 manifest.
param([Parameter(Mandatory=$true, Position=0)][string]$Executable)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
if ((Split-Path $exe -Leaf) -notmatch '^convenient_window(_lib)?-[a-f0-9]+\.exe$') {
  throw "Unexpected desktop test binary: $exe"
}
$meta = cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-pc-windows-msvc
if ($LASTEXITCODE) { throw 'Could not locate locked tauri-build' }
$packages = @(($meta | ConvertFrom-Json).packages | Where-Object name -eq 'tauri-build')
if ($packages.Count -ne 1) { throw 'Expected one tauri-build version' }
$manifest = Join-Path (Split-Path $packages[0].manifest_path) 'src/windows-app-manifest.xml'
& mt.exe '-nologo' '-manifest' $manifest ('-outputresource:' + $exe + ';#1')
if ($LASTEXITCODE) { throw 'Cannot embed the Tauri manifest in the desktop test executable' }
& $exe @args
exit $LASTEXITCODE
