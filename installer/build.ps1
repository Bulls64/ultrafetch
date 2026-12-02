# Construit Ultrafetch puis ses installateurs Windows.
#
# Usage, depuis n'importe où :
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1              # x64 et ARM64
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1 -Arch x64    # une seule
#
# Résultat : dist\ultrafetch-<version>-windows-<arch>-setup.exe (installateur)
# et dist\ultrafetch-<version>-windows-<arch>.zip (version portable)
# Prérequis : Rust (rustup), Inno Setup 6 (winget install JRSoftware.InnoSetup)
# et, pour ARM64, l'éditeur de liens ARM64 de MSVC : composant
# Microsoft.VisualStudio.Component.VC.Tools.ARM64, nommé « MSVC Build Tools for
# ARM64/ARM64EC (Latest) » dans VS 2026 et « MSVC v143 - VS 2022 C++ ARM64/ARM64EC
# build tools (Latest) » dans VS 2022. Le script vérifie sa présence avant de compiler.

param(
    [ValidateSet('all', 'x64', 'arm64')]
    [string]$Arch = 'all'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

# Vérifie qu'une installation de Visual Studio (ou des Build Tools) fournit
# l'éditeur de liens ARM64. Sinon, explique comment l'ajouter et renvoie $false.
# Si vswhere est absent, on laisse cargo essayer et donner son propre message.
function Test-Arm64Linker {
    $installer = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer"
    $vswhere = Join-Path $installer 'vswhere.exe'
    if (-not (Test-Path $vswhere)) { return $true }

    $component = 'Microsoft.VisualStudio.Component.VC.Tools.ARM64'
    $ok = & $vswhere -products * -requires $component -property installationPath
    if ($ok) { return $true }

    $vs = & $vswhere -products * -requires 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' `
        -latest -property installationPath
    $lines = @(
        "L'éditeur de liens ARM64 de MSVC n'est pas installé : la version ARM64 est ignorée.",
        "Pour l'ajouter, ouvre Visual Studio Installer > Modifier > Composants individuels et coche",
        "« MSVC Build Tools for ARM64/ARM64EC (Latest) » (VS 2026) ou",
        "« MSVC v143 - VS 2022 C++ ARM64/ARM64EC build tools (Latest) » (VS 2022)."
    )
    if ($vs) {
        $lines += "Ou, dans un terminal administrateur :"
        $lines += "  & `"$installer\setup.exe`" modify --installPath `"$vs`" --add $component --passive --norestart"
    }
    Write-Warning ($lines -join [Environment]::NewLine)
    return $false
}
$triples = [ordered]@{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }
$wanted = if ($Arch -eq 'all') { @($triples.Keys) } else { @($Arch) }

Push-Location $root
try {
    # La version vient de Cargo.toml : une seule source de vérité.
    $match = Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $match) { throw 'Version introuvable dans Cargo.toml.' }
    $version = $match.Matches[0].Groups[1].Value

    $candidates = @(
        (Get-Command 'iscc.exe' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1),
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    )
    $iscc = $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if (-not $iscc) {
        throw 'ISCC.exe introuvable. Installe Inno Setup 6 : winget install JRSoftware.InnoSetup'
    }

    $failed = @()
    foreach ($a in $wanted) {
        $triple = $triples[$a]
        if ($a -eq 'arm64' -and -not (Test-Arm64Linker)) {
            $failed += $a
            continue
        }
        Write-Host "==> $a : compilation ($triple)" -ForegroundColor Cyan
        rustup target add $triple | Out-Null
        cargo build --release --target $triple
        if ($LASTEXITCODE -ne 0) {
            $failed += $a
            continue
        }

        # Version portable, sans installateur (Scoop, ou une simple copie) :
        # le programme, le README et la licence.
        New-Item -ItemType Directory -Force 'dist' | Out-Null
        $zip = Join-Path $root "dist\ultrafetch-$version-windows-$a.zip"
        Compress-Archive -Force -Path "target\$triple\release\ultrafetch.exe", 'README.md', 'LICENSE' -DestinationPath $zip

        Write-Host "==> $a : installateur $version" -ForegroundColor Cyan
        & $iscc "/DAppVersion=$version" "/DArch=$a" 'installer\ultrafetch.iss'
        if ($LASTEXITCODE -ne 0) { $failed += $a; continue }
        Write-Host ("==> Prêt : " + (Join-Path $root "dist\ultrafetch-$version-windows-$a-setup.exe")) -ForegroundColor Green
    }

    if ($failed) { throw ("Échec pour : " + ($failed -join ', ')) }
}
finally {
    Pop-Location
}
