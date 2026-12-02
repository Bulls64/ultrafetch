# Construit les versions Android d'Ultrafetch (ARM64 et x86_64) depuis Windows.
#
# Usage :
#   powershell -ExecutionPolicy Bypass -File installer\build-android.ps1
#
# Résultat : dist\ultrafetch-<version>-android-<arch>.tar.gz
#
# Prérequis, une seule fois : le NDK Android, l'éditeur de liens d'Android.
#   Android Studio > Settings > Languages & Frameworks > Android SDK >
#   SDK Tools > cocher « NDK (Side by side) » > Apply.
# Le script le trouve dans le SDK (%LOCALAPPDATA%\Android\Sdk\ndk\<version>),
# ou à l'endroit indiqué par la variable ANDROID_NDK_HOME.
#
# Les binaires visent Android 7.0 (API 24) et plus récent : c'est le minimum
# de Termux, où ils s'utilisent. aarch64 couvre les téléphones et tablettes,
# x86_64 l'émulateur d'Android Studio et les Chromebook Intel/AMD.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$api = 24
$targets = [ordered]@{ aarch64 = 'aarch64-linux-android'; x86_64 = 'x86_64-linux-android' }

# Le NDK le plus récent installé : variable d'environnement, sinon SDK.
function Find-Ndk {
    foreach ($var in 'ANDROID_NDK_HOME', 'ANDROID_NDK_ROOT', 'ANDROID_NDK') {
        $dir = [Environment]::GetEnvironmentVariable($var)
        if ($dir -and (Test-Path $dir)) { return $dir }
    }
    $sdks = @($env:ANDROID_HOME, $env:ANDROID_SDK_ROOT, "$env:LOCALAPPDATA\Android\Sdk") | Where-Object { $_ }
    foreach ($sdk in $sdks) {
        $ndk = Get-ChildItem -Directory (Join-Path $sdk 'ndk') -ErrorAction SilentlyContinue |
            Sort-Object { [version]($_.Name -replace '[^0-9.].*$', '') } -Descending |
            Select-Object -First 1
        if ($ndk) { return $ndk.FullName }
        if (Test-Path (Join-Path $sdk 'ndk-bundle')) { return (Join-Path $sdk 'ndk-bundle') }
    }
    return $null
}

$ndk = Find-Ndk
if (-not $ndk) {
    throw ("NDK Android introuvable. Installe-le depuis Android Studio : Settings > Languages & Frameworks > " +
        "Android SDK > SDK Tools > « NDK (Side by side) », ou indique son dossier dans ANDROID_NDK_HOME.")
}
$bin = Join-Path $ndk 'toolchains\llvm\prebuilt\windows-x86_64\bin'
if (-not (Test-Path $bin)) { throw "Le NDK trouvé ($ndk) n'a pas d'outils pour Windows dans $bin." }
Write-Host "NDK : $ndk" -ForegroundColor DarkGray

Push-Location $root
try {
    $match = Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $match) { throw 'Version introuvable dans Cargo.toml.' }
    $version = $match.Matches[0].Groups[1].Value
    New-Item -ItemType Directory -Force -Path 'dist' | Out-Null

    foreach ($arch in $targets.Keys) {
        $triple = $targets[$arch]
        # Le clang du NDK, réglé pour cette architecture et ce niveau d'API,
        # sert d'éditeur de liens ; cargo le lit dans cette variable.
        $linker = Join-Path $bin "$triple$api-clang.cmd"
        if (-not (Test-Path $linker)) { throw "Éditeur de liens introuvable : $linker" }
        $var = 'CARGO_TARGET_' + ($triple.ToUpper() -replace '-', '_') + '_LINKER'
        Set-Item "env:$var" $linker

        Write-Host "==> Android $arch : compilation" -ForegroundColor Cyan
        rustup target add $triple | Out-Null
        cargo build --release --target $triple
        if ($LASTEXITCODE -ne 0) { throw "La compilation Android $arch a échoué." }

        $name = "ultrafetch-$version-android-$arch"
        $stage = Join-Path ([IO.Path]::GetTempPath()) $name
        Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Path $stage | Out-Null
        Copy-Item "target\$triple\release\ultrafetch" $stage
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
