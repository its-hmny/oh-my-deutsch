# Builds the Windows installer and a portable zip, on 64-bit Windows:
#   dist\oh-my-deutsch-<version>-windows-x64-setup.exe     Inno Setup installer (desktop\packaging\windows)
#   dist\oh-my-deutsch-<version>-windows-x64-portable.zip  the .exe and its license, nothing to install
# Needs Inno Setup 6 (ISCC.exe): `winget install JRSoftware.InnoSetup` or `choco install innosetup`.
# Nothing is signed: docs/INSTALL.md explains the SmartScreen prompt this causes.
$ErrorActionPreference = 'Stop'
# Run from the repository root: the workspace's target\ and the packages' dist\ are there.
Set-Location (Join-Path $PSScriptRoot '..\..')

$version = ((cargo pkgid --package oh-my-deutsch) -split '[#@]')[-1]
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$exe = "$target\release\oh-my-deutsch.exe"

cargo build --release --locked --package oh-my-deutsch
if ($LASTEXITCODE) { exit $LASTEXITCODE }

# The C runtime is linked in (.cargo/config.toml), so the .exe must not need the Visual C++
# Redistributable. dumpbin comes with the Build Tools; skip the check where it isn't found.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$dumpbin = if (Test-Path $vswhere) {
    & $vswhere -latest -products * -find 'VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
}
if ($dumpbin) {
    $dependents = & $dumpbin /nologo /dependents $exe
    $dependents | Write-Host
    if ($dependents -match '(?i)(vcruntime|msvcp)\d*\.dll') {
        throw "$exe needs the Visual C++ runtime DLLs; check the crt-static setting in .cargo/config.toml."
    }
} else {
    Write-Warning 'dumpbin not found; not checking the .exe''s DLL imports.'
}

$iscc = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) not found; install it first.' }

New-Item -ItemType Directory -Force dist | Out-Null
$dist = (Resolve-Path dist).Path
& $iscc /Q "/DAppVersion=$version" "/DSourceExe=$((Resolve-Path $exe).Path)" "/DOutputDir=$dist" desktop\packaging\windows\oh-my-deutsch.iss
if ($LASTEXITCODE) { exit $LASTEXITCODE }

$portable = 'dist\windows-portable'
Remove-Item -Recurse -Force $portable -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $portable | Out-Null
Copy-Item $exe "$portable\oh-my-deutsch.exe"
Copy-Item LICENSE "$portable\LICENSE.txt"
$zip = "dist\oh-my-deutsch-$version-windows-x64-portable.zip"
Compress-Archive -Path "$portable\*" -DestinationPath $zip -Force
Remove-Item -Recurse -Force $portable

Write-Host "Built dist\oh-my-deutsch-$version-windows-x64-setup.exe and $zip"
