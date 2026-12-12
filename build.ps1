# Compile whyfiles en release puis fabrique le setup Windows (Inno Setup).
# Usage :  .\build.ps1
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

# --- Outils de compilation (MinGW pour la toolchain GNU de Rust) ---
foreach ($candidate in @("C:\w64devkit\w64devkit\bin", "$env:ProgramFiles\WinLibs\mingw64\bin")) {
    if (Test-Path (Join-Path $candidate "gcc.exe")) {
        $env:Path = "$candidate;$env:Path"
        break
    }
}
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

# Le linker GNU n'aime pas les chemins non-ASCII : on deplace target/ si besoin.
$ascii = $root -match '^[\x00-\x7F]+$'
if (-not $ascii) {
    $env:CARGO_TARGET_DIR = Join-Path $env:TEMP "whyfiles-target"
    Write-Host "Chemin du projet non-ASCII : compilation dans $env:CARGO_TARGET_DIR" -ForegroundColor Yellow
    # Les scripts Inno et le dossier dist restent dans le projet ; on copie l'exe.
}

Write-Host "Compilation release..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build a echoue" }

$exe = if ($env:CARGO_TARGET_DIR) {
    Join-Path $env:CARGO_TARGET_DIR "release\whyfiles.exe"
} else {
    Join-Path $root "target\release\whyfiles.exe"
}
if (-not (Test-Path $exe)) { throw "whyfiles.exe introuvable" }
Write-Host "Exe : $exe ($([math]::Round((Get-Item $exe).Length / 1MB, 2)) Mo)" -ForegroundColor Green

# --- Icone du setup, generee par l'application elle-meme ---
$assets = Join-Path $root "installer\assets"
New-Item -ItemType Directory -Force -Path $assets | Out-Null
Push-Location $assets
try {
    & $exe --export-icon | Out-Null
} finally {
    Pop-Location
}

# --- Copie de l'exe dans target\release si compilation externalisee ---
$stdTarget = Join-Path $root "target\release"
if ($env:CARGO_TARGET_DIR) {
    New-Item -ItemType Directory -Force -Path $stdTarget | Out-Null
    Copy-Item $exe (Join-Path $stdTarget "whyfiles.exe") -Force
    # whyfiles.iss prefere C:\wf-target : garder cette copie a jour, sinon le
    # setup embarque un ancien binaire.
    $alt = "C:\wf-target\release"
    if ((Test-Path $alt) -and ($exe -ne (Join-Path $alt "whyfiles.exe"))) {
        Copy-Item $exe (Join-Path $alt "whyfiles.exe") -Force
    }
}

# --- Setup Inno ---
$iscc = @(
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 7\ISCC.exe"),
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
    "C:\Program Files\Inno Setup 7\ISCC.exe",
    "C:\Program Files (x86)\Inno Setup 7\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe",
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1

if (-not $iscc) {
    Write-Host "Inno Setup 7 introuvable : installe-le avec 'winget install JRSoftware.InnoSetup.7'." -ForegroundColor Yellow
    Write-Host "L'exe portable est pret : $stdTarget\whyfiles.exe" -ForegroundColor Green
    exit 0
}

New-Item -ItemType Directory -Force -Path (Join-Path $root "dist") | Out-Null
Write-Host "Construction du setup Windows..." -ForegroundColor Cyan
& $iscc (Join-Path $root "installer\whyfiles.iss")
if ($LASTEXITCODE -ne 0) { throw "ISCC a echoue" }

$setup = Join-Path $root "dist\WhyFiles-Setup.exe"
if (Test-Path $setup) {
    Write-Host "Setup : $setup ($([math]::Round((Get-Item $setup).Length / 1MB, 2)) Mo)" -ForegroundColor Green
}
