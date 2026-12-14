param(
  [string]$Toolchain,
  [string]$RustupHome = $env:RUSTUP_HOME,
  [string]$CargoHome = $env:CARGO_HOME,
  [switch]$SkipBuild,
  [switch]$UsePinnedHelper
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot "hash-file.ps1")

$repoRoot = Split-Path -Parent $PSScriptRoot
$helperDir = Join-Path $repoRoot "helper"
$desktopDir = Join-Path $repoRoot "apps\desktop"
$payloadDir = Join-Path $desktopDir "src-tauri\resources\helper"
$assetPolicyPath = Join-Path $desktopDir "helper-assets.json"
if (-not $Toolchain) { $Toolchain = (Get-Content (Join-Path $repoRoot "rust-toolchain") -Raw).Trim() }
if (-not $Toolchain) { throw "rust-toolchain is empty" }
$target = "x86_64-pc-windows-gnullvm"

if ($RustupHome) { $env:RUSTUP_HOME = $RustupHome }
if ($CargoHome) { $env:CARGO_HOME = $CargoHome }
$rustcExe = (& rustup which --toolchain $Toolchain rustc).Trim()
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $rustcExe)) {
  throw "Rust toolchain is unavailable: $Toolchain"
}
$toolchainBin = Split-Path -Parent $rustcExe
$cargoExe = Join-Path $toolchainBin "cargo.exe"
$targetBin = Join-Path $toolchainBin "..\lib\rustlib\$target\bin"
$targetBin = [System.IO.Path]::GetFullPath($targetBin)
if (-not (Test-Path $cargoExe)) { throw "cargo.exe is unavailable in $toolchainBin" }

$env:RUSTC = $rustcExe
$env:PATH = "$toolchainBin;$targetBin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = Join-Path $targetBin "rust-lld.exe"
if (-not (Test-Path $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER)) {
  throw "Bundled Rust linker is unavailable: $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER"
}

if (-not $SkipBuild -and -not $UsePinnedHelper) {
  Push-Location $helperDir
  try {
    # Cargo uses stderr for progress. Windows PowerShell must use the exit code
    # instead of treating every stderr record as a terminating error.
    $sidecarErrorPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
      & $cargoExe build --release
    } finally {
      $ErrorActionPreference = $sidecarErrorPreference
    }
    if ($LASTEXITCODE -ne 0) { throw "helper cargo build failed with exit code $LASTEXITCODE" }
  } finally {
    Pop-Location
  }
}

$releaseDir = Join-Path $helperDir "target\$target\release"
$helperExe = Join-Path $releaseDir "magic-corners-helper.exe"
$unwindDll = Join-Path $toolchainBin "libunwind.dll"
$stdDlls = @(Get-ChildItem -Path $toolchainBin -Filter "std-*.dll" -File)
if ($UsePinnedHelper) {
  # Use the same staged release bytes as the adapter. A second link may differ.
  $adapter = Join-Path $repoRoot 'apps\dsh-plugin'
  $pin = Get-Content -LiteralPath (Join-Path $adapter 'runtime-assets.json') -Raw -Encoding utf8 | ConvertFrom-Json
  $frozen = Join-Path $adapter 'payload'
  $appVersion = (Get-Content -LiteralPath (Join-Path $repoRoot 'package.json') -Raw -Encoding utf8 | ConvertFrom-Json).version
  if ($pin.version -cne $appVersion -or $pin.platform -cne 'win32-x64') { throw 'Wrong pinned helper version or platform' }
  $helperExe = Join-Path $frozen 'magic-corners-helper.exe'
  $unwindDll = Join-Path $frozen 'libunwind.dll'
  $stdDlls = @(Get-ChildItem -LiteralPath $frozen -Filter 'std-*.dll' -File)
  $expected = @('magic-corners-helper.exe', 'libunwind.dll', 'HELPER-LICENSE.txt') + @($stdDlls | ForEach-Object { $_.Name })
  if (Compare-Object -CaseSensitive $expected @($pin.files.name)) { throw 'Unexpected pinned helper inventory' }
  foreach ($entry in $pin.files) {
    $file = Get-Item -LiteralPath (Join-Path $frozen $entry.name)
    if ($file.Length -ne $entry.bytes -or (Get-Sha256 $file.FullName) -cne $entry.sha256) {
      throw "Pinned helper mismatch: $($file.Name)"
    }
  }
}
if (-not (Test-Path $helperExe)) { throw "Built helper is missing: $helperExe" }
if (-not (Test-Path $unwindDll)) { throw "GNU runtime is missing: $unwindDll" }
if ($stdDlls.Count -eq 0) { throw "GNU runtime is incomplete: no std-*.dll in $toolchainBin" }

New-Item -ItemType Directory -Force -Path $payloadDir | Out-Null
Get-ChildItem -Path $payloadDir -File -ErrorAction SilentlyContinue |
  Where-Object { $_.Name -ne ".gitkeep" } |
  Remove-Item -Force
Copy-Item -Force $helperExe $payloadDir
Copy-Item -Force $unwindDll $payloadDir
$stdDlls | ForEach-Object { Copy-Item -Force $_.FullName $payloadDir }

$policy = Get-Content $assetPolicyPath -Raw | ConvertFrom-Json
if ($policy.version -ne ((Get-Content (Join-Path $repoRoot "package.json") -Raw | ConvertFrom-Json).version) -or $policy.platform -ne "win32-x64") {
  throw "helper-assets.json does not match the workspace version or win32-x64 platform"
}
$payloadFiles = @(Get-ChildItem -Path $payloadDir -File |
  Where-Object { $_.Extension -in ".exe", ".dll" } |
  Sort-Object Name)
$expectedCount = 2 + $stdDlls.Count
if ($payloadFiles.Count -ne $expectedCount) {
  throw "Unexpected sidecar payload count: expected $expectedCount, found $($payloadFiles.Count)"
}

$manifestFiles = @($payloadFiles | ForEach-Object {
  [ordered]@{
    name = $_.Name
    bytes = $_.Length
    sha256 = (Get-Sha256 $_.FullName)
  }
})
if ($UsePinnedHelper) {
  foreach ($item in $manifestFiles) {
    $record = $pin.files | Where-Object { $_.name -ceq $item.name }
    if ($item.sha256 -cne $record.sha256) { throw "Staged helper mismatch: $($item.name)" }
  }
}
$manifest = [ordered]@{
  schemaVersion = 1
  helperVersion = $policy.version
  target = $target
  files = $manifestFiles
}
$manifestPath = Join-Path $payloadDir "payload-manifest.json"
$manifestJson = $manifest | ConvertTo-Json -Depth 5
[System.IO.File]::WriteAllText($manifestPath, $manifestJson, [System.Text.UTF8Encoding]::new($false))

$payloadFiles | Select-Object Name, Length, @{ Name = "SHA256"; Expression = { Get-Sha256 $_.FullName } }
Write-Output "sidecar manifest: $manifestPath"
