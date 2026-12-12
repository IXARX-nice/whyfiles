# Construit et publie une release whyfiles sur GitHub.
# Usage :  $env:GITHUB_TOKEN = "..."  ;  .\release.ps1
# Le tag Git vX.Y.Z est la source de verite de l'OTA (voir src/update.rs).
param(
    [switch]$SkipTests,
    [switch]$Draft,
    [switch]$Force
)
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

# Le linker GNU n'aime pas les chemins non-ASCII (meme logique que build.ps1).
if ($root -notmatch '^[\x00-\x7F]+$') {
    $env:CARGO_TARGET_DIR = Join-Path $env:TEMP "whyfiles-target"
}

# --- Git et Cargo dans le PATH ---
foreach ($candidate in @("C:\Program Files\Git\cmd", "$env:LOCALAPPDATA\Programs\Git\cmd")) {
    if (Test-Path (Join-Path $candidate "git.exe")) {
        $env:Path = "$candidate;$env:Path"
        break
    }
}
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

if (-not $env:GITHUB_TOKEN) {
    throw "Definis GITHUB_TOKEN (token GitHub avec le droit 'repo'). Aucun token n'est stocke dans le depot."
}

# --- Version et coherence ---
$cargo = Get-Content (Join-Path $root "Cargo.toml") -Raw
if ($cargo -notmatch '(?m)^version\s*=\s*"([^"]+)"') { throw "version introuvable dans Cargo.toml" }
$version = $Matches[1]
$tag = "v$version"
Write-Host "Version : $version (tag $tag)" -ForegroundColor Cyan

$iss = Get-Content (Join-Path $root "installer\whyfiles.iss") -Raw
if ($iss -notmatch 'MyAppVersion\s+"([^"]+)"') { throw "MyAppVersion introuvable" }
if ($Matches[1] -ne $version) { throw "installer/whyfiles.iss : MyAppVersion=$($Matches[1]) != $version" }
if ($iss -notmatch 'VersionInfoVersion=([0-9.]+)') { throw "VersionInfoVersion introuvable" }
if ($Matches[1] -ne "$version.0") { throw "VersionInfoVersion=$($Matches[1]) != $version.0" }

$readme = Get-Content (Join-Path $root "README.md") -Raw -Encoding UTF8
if ($readme -notmatch "whyfiles\s+$([regex]::Escape($version))") {
    throw "README.md ne mentionne pas la version $version"
}

# --- Arbre Git propre ---
$status = git status --porcelain
if ($status -and -not $Force) {
    throw "L'arbre Git n'est pas propre. Commit ou utilise -Force.`n$status"
}

# --- Tests ---
if (-not $SkipTests) {
    Write-Host "Tests unitaires..." -ForegroundColor Cyan
    cargo test --release
    if ($LASTEXITCODE -ne 0) { throw "cargo test a echoue" }
}

# --- Build + setup (build.ps1 gere le chemin non-ASCII et Inno) ---
Write-Host "Construction..." -ForegroundColor Cyan
& (Join-Path $root "build.ps1")
if ($LASTEXITCODE -ne 0) { throw "build.ps1 a echoue" }

$dist = Join-Path $root "dist"
$setup = Join-Path $dist "WhyFiles-Setup.exe"
if (-not (Test-Path $setup)) { throw "dist\WhyFiles-Setup.exe introuvable" }

$exeCandidates = @(
    (Join-Path $root "target\release\whyfiles.exe"),
    (Join-Path $env:TEMP "whyfiles-target\release\whyfiles.exe"),
    "C:\wf-target\release\whyfiles.exe"
)
$exe = $exeCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $exe) { throw "whyfiles.exe release introuvable" }
$portable = Join-Path $dist "whyfiles.exe"
Copy-Item $exe $portable -Force

# --- Empreintes SHA-256 (verifiees par le client OTA) ---
function Get-Sha256([string]$path) {
    (Get-FileHash -Path $path -Algorithm SHA256).Hash.ToLowerInvariant()
}
$setupHash = Get-Sha256 $setup
$exeHash = Get-Sha256 $portable
Write-Host "SHA-256 setup    : $setupHash" -ForegroundColor Green
Write-Host "SHA-256 portable : $exeHash" -ForegroundColor Green

# --- Notes de version extraites du README ---
$notes = ""
$pattern = "(?ms)^## [^\r\n]*$([regex]::Escape($version))[^\r\n]*\r?\n(.*?)(?=^## |\z)"
if ($readme -match $pattern) { $notes = $Matches[1].Trim() }
if (-not $notes) { $notes = "whyfiles $version" }

# --- Manifeste local (utile pour un miroir / diagnostic) ---
$latest = [ordered]@{
    version      = $version
    tag          = $tag
    published_at = (Get-Date).ToUniversalTime().ToString("o")
    setup_sha256 = $setupHash
    setup_size   = (Get-Item $setup).Length
    exe_sha256   = $exeHash
    exe_size     = (Get-Item $portable).Length
    notes        = $notes
}
$latestPath = Join-Path $dist "latest.json"
$latest | ConvertTo-Json -Depth 4 | Set-Content -Path $latestPath -Encoding UTF8

# --- Tag Git ---
$existing = git tag --list $tag
if ($existing -and -not $Force) {
    throw "Le tag $tag existe deja."
}
if (-not $existing) {
    git tag -a $tag -m "whyfiles $version"
    if ($LASTEXITCODE -ne 0) { throw "git tag a echoue" }
}
# Push authentifie par le token, sans le stocker dans le remote.
$remoteUrl = "https://$($env:GITHUB_TOKEN)@github.com/IXARX-nice/whyfiles.git"
git push $remoteUrl HEAD:main
if ($LASTEXITCODE -ne 0) { throw "git push de main a echoue" }
git push $remoteUrl $tag
if ($LASTEXITCODE -ne 0) { throw "git push du tag a echoue" }

# --- Release GitHub ---
$headers = @{
    Authorization          = "Bearer $env:GITHUB_TOKEN"
    Accept                 = "application/vnd.github+json"
    "X-GitHub-Api-Version" = "2022-11-28"
}
$payload = @{
    tag_name   = $tag
    name       = "whyfiles $version"
    body       = $notes
    draft      = [bool]$Draft
    prerelease = $false
} | ConvertTo-Json -Depth 4
$bodyBytes = [System.Text.Encoding]::UTF8.GetBytes($payload)
$release = $null
try {
    $release = Invoke-RestMethod -Method Post `
        -Uri "https://api.github.com/repos/IXARX-nice/whyfiles/releases" `
        -Headers $headers -Body $bodyBytes -ContentType "application/json; charset=utf-8"
} catch {
    # Une release peut deja exister si le script est relance : on la reutilise.
    $code = $_.Exception.Response.StatusCode.value__
    if ($code -eq 422) {
        $release = Invoke-RestMethod `
            -Uri "https://api.github.com/repos/IXARX-nice/whyfiles/releases/tags/$tag" `
            -Headers $headers
    } else {
        throw
    }
}

# --- Upload des assets ---
$uploadBase = "https://uploads.github.com/repos/IXARX-nice/whyfiles/releases/$($release.id)/assets"
$existingNames = @($release.assets | ForEach-Object { $_.name })
foreach ($asset in @(
        @{ Path = $setup; Name = "WhyFiles-Setup.exe"; Type = "application/octet-stream" },
        @{ Path = $portable; Name = "whyfiles.exe"; Type = "application/octet-stream" },
        @{ Path = $latestPath; Name = "latest.json"; Type = "application/json" }
    )) {
    if ($existingNames -contains $asset.Name) {
        Write-Host "$($asset.Name) deja present, ignore." -ForegroundColor Yellow
        continue
    }
    $url = "${uploadBase}?name=$($asset.Name)"
    Write-Host "Envoi de $($asset.Name)..." -ForegroundColor Cyan
    Invoke-RestMethod -Method Post -Uri $url -Headers $headers `
        -InFile $asset.Path -ContentType $asset.Type | Out-Null
}

Write-Host "Release publiee : $($release.html_url)" -ForegroundColor Green
