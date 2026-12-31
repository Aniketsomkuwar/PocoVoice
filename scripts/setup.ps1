# Build PocoVoice and install the default models.
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\setup.ps1 -Models en-es-it-pt,tinyasr.blood,hi-mr-ur
param(
    [string[]]$Models = @("en-es-it-pt", "tinyasr.blood"),
    [switch]$SkipModels,
    [switch]$DebugBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

# Make cargo available if it is not on PATH in this shell.
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }
}
# The GNU Rust toolchain needs MinGW's dlltool/gcc for crates like windows-sys.
if (-not (Get-Command dlltool -ErrorAction SilentlyContinue)) {
    $mingwBin = Join-Path $env:USERPROFILE ".cargo\mingw64\bin"
    if (Test-Path $mingwBin) { $env:PATH = "$mingwBin;$env:PATH" }
}

Push-Location $root
try {
    if ($DebugBuild) {
        cmd /c "cargo build"
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
        $exe = Join-Path $root "target\debug\pocovoice.exe"
    } else {
        cmd /c "cargo build --release"
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }
        $exe = Join-Path $root "target\release\pocovoice.exe"
    }
    if (-not $SkipModels) {
        foreach ($m in $Models) {
            & $exe models install $m
            if ($LASTEXITCODE -ne 0) { throw "Failed to install model '$m'" }
        }
    }
    Write-Host ""
    Write-Host "Built: $exe"
    Write-Host "Run:   & `"$exe`""
    Write-Host "Switch model while running with Ctrl+Alt+M, or: & `"$exe`" models use <ID>"
}
finally {
    Pop-Location
}
