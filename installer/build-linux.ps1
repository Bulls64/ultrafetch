# Construit les versions Linux d'Ultrafetch (x86_64 et ARM64) depuis Windows.
#
# Usage :
#   powershell -ExecutionPolicy Bypass -File installer\build-linux.ps1
#
# Résultat : dist\ultrafetch-<version>-linux-<arch>.tar.gz
#
# Prérequis, une seule fois :
#   winget install zig.zig            (zig sert d'éditeur de liens pour Linux)
#   cargo install cargo-zigbuild --locked
#
# Les binaires visent la glibc 2.17 : ils tournent sur pratiquement toute
# distribution, Raspberry Pi OS 64 bits compris.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$targets = [ordered]@{ x86_64 = 'x86_64-unknown-linux-gnu'; aarch64 = 'aarch64-unknown-linux-gnu' }

foreach ($tool in 'zig', 'cargo-zigbuild') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "$tool introuvable. Voir les prérequis en tête de ce script."
    }
}

Push-Location $root
try {
    $match = Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $match) { throw 'Version introuvable dans Cargo.toml.' }
    $version = $match.Matches[0].Groups[1].Value
    New-Item -ItemType Directory -Force -Path 'dist' | Out-Null

    foreach ($arch in $targets.Keys) {
        $triple = $targets[$arch]
        Write-Host "==> Linux $arch : compilation" -ForegroundColor Cyan
        rustup target add $triple | Out-Null
        cargo zigbuild --release --target "$triple.2.17"
        if ($LASTEXITCODE -ne 0) { throw "La compilation Linux $arch a échoué." }

        $name = "ultrafetch-$version-linux-$arch"
        $stage = Join-Path ([IO.Path]::GetTempPath()) $name
        Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Path $stage | Out-Null
        Copy-Item "target\$triple\release\ultrafetch" $stage
        # La notice d'installation (README) et la licence, que la MIT demande de
        # joindre au programme. Windows ne connaît pas le bit d'exécution :
        # « install -m 755 », indiqué dans le README, le pose à l'installation.
        Copy-Item 'README.md', 'LICENSE', 'docs\ultrafetch.1' $stage

        $archive = Join-Path $root "dist\$name.tar.gz"
        tar -C ([IO.Path]::GetTempPath()) -czf $archive $name
        if ($LASTEXITCODE -ne 0) { throw "La création de $archive a échoué." }
        Remove-Item -Recurse -Force $stage
        Write-Host "==> Prêt : $archive" -ForegroundColor Green
    }
}
finally {
    Pop-Location
}
