<#
.SYNOPSIS
    Compile le shim dnssd.dll (embedded mDNS) puis uxplay-core.dll
    (Release, NO_MARCH_NATIVE=ON, sans dépendance Apple Bonjour SDK) via MSYS2 UCRT64.
#>
param(
    [string]$MsysRoot = "C:\msys64"
)

$ErrorActionPreference = 'Stop'
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Bash = Join-Path $MsysRoot 'usr\bin\bash.exe'

if (-not (Test-Path $Bash)) {
    throw "MSYS2 introuvable dans $MsysRoot. Installez-le avec: winget install -e --id MSYS2.MSYS2"
}

$ShimDir = Join-Path $RepoRoot 'third_party\dnssd-shim'
if (-not (Test-Path (Join-Path $ShimDir 'dnssd_shim.c'))) {
    Write-Host "[novx] Clonage du shim open-source Recluse/AirPlay-DNS-SD-Shim..."
    git clone --depth 1 https://github.com/Recluse/AirPlay-DNS-SD-Shim.git $ShimDir
    if ($LASTEXITCODE -ne 0) { throw "Échec git clone AirPlay-DNS-SD-Shim" }
}

# Génère le header minimal dns_sd.h attendu par third_party/uxplay/lib/dnssd.c sous WIN32
$SdkInc = Join-Path $ShimDir 'sdk\Include'
$SdkLib = Join-Path $ShimDir 'sdk\Lib\x64'
New-Item -ItemType Directory -Force -Path $SdkInc, $SdkLib | Out-Null
@'
#ifndef NOVX_MINIMAL_DNS_SD_H
#define NOVX_MINIMAL_DNS_SD_H
#include <stdint.h>
typedef union _TXTRecordRef_t {
    char PrivateData[16];
    char *ForceNaturalAlignment;
} TXTRecordRef;
#endif
'@ | Set-Content -Encoding ASCII (Join-Path $SdkInc 'dns_sd.h')

$RepoUnix = ($RepoRoot -replace '\\', '/') -replace '^([A-Za-z]):', { '/' + $_.Groups[1].Value.ToLower() }
$SdkWin = (Join-Path $ShimDir 'sdk') -replace '\\', '/'

# Sur les runners GitHub windows-latest, PATH hérite de C:/Program Files/CMake et
# C:/mingw64, qui volent cmake/cc avant MSYS2 UCRT64 → PkgConfig introuvable.
# On force un PATH UCRT64 pur + chemins absolus pour cmake/pkg-config/gcc.
Write-Host "[novx] 1/2 Compilation dnssd.dll + dnssd.lib (embedded mDNS shim)..."
$shimScript = @"
set -euo pipefail
export MSYSTEM=UCRT64
export PATH="/ucrt64/bin:/usr/bin"
cd "$RepoUnix/third_party/dnssd-shim"
/ucrt64/bin/gcc.exe -O2 -Wall -shared -o dnssd.dll dnssd_shim.c -lws2_32 -liphlpapi -Wl,--out-implib,sdk/Lib/x64/dnssd.lib
ls -lh dnssd.dll sdk/Lib/x64/dnssd.lib
"@ -replace "`r`n", "`n"
$shimScript | & $Bash -s
if ($LASTEXITCODE -ne 0) { throw "Échec compilation dnssd.dll (exit $LASTEXITCODE)" }

Write-Host "[novx] 2/2 Compilation uxplay-core.dll (Release + NO_MARCH_NATIVE=ON)..."
$coreScript = @"
set -euo pipefail
export MSYSTEM=UCRT64
export PATH="/ucrt64/bin:/usr/bin"
export BONJOUR_SDK_HOME="$SdkWin"
export PKG_CONFIG_PATH="/ucrt64/lib/pkgconfig"
export CC="/ucrt64/bin/gcc.exe"
export CXX="/ucrt64/bin/g++.exe"
if [ -x /ucrt64/bin/pkg-config.exe ]; then
  export PKG_CONFIG_EXECUTABLE="/ucrt64/bin/pkg-config.exe"
elif [ -x /ucrt64/bin/pkgconf.exe ]; then
  export PKG_CONFIG_EXECUTABLE="/ucrt64/bin/pkgconf.exe"
else
  echo "ERREUR: pkg-config/pkgconf introuvable dans /ucrt64/bin" >&2
  ls -la /ucrt64/bin/pkg* 2>/dev/null || true
  exit 1
fi
cd "$RepoUnix/third_party/uxplay"
rm -rf build-ucrt64
/ucrt64/bin/cmake.exe -S . -B build-ucrt64 -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DBUILD_CORE_DLL=ON \
  -DNO_MARCH_NATIVE=ON \
  -DCMAKE_C_COMPILER=/ucrt64/bin/gcc.exe \
  -DCMAKE_CXX_COMPILER=/ucrt64/bin/g++.exe \
  -DPKG_CONFIG_EXECUTABLE="`$PKG_CONFIG_EXECUTABLE" \
  -DCMAKE_C_FLAGS_RELEASE="-O2 -DNDEBUG" \
  -DCMAKE_CXX_FLAGS_RELEASE="-O2 -DNDEBUG"
/ucrt64/bin/ninja.exe -C build-ucrt64 uxplay-core
ls -lh build-ucrt64/uxplay-core.dll
if grep -q -- "-march=native" build-ucrt64/build.ninja; then
  echo "ERREUR: -march=native detecte dans build.ninja !" >&2
  exit 1
fi
/ucrt64/bin/objdump.exe -p build-ucrt64/uxplay-core.dll | grep -E "airplay_core_(create|start|set_audio_offset_ms|start_recording|stop_recording|grab_frame_rgba)"
"@ -replace "`r`n", "`n"

$coreScript | & $Bash -s
if ($LASTEXITCODE -ne 0) { throw "Échec compilation uxplay-core.dll (exit $LASTEXITCODE)" }

Write-Host "[novx] Build moteur Windows terminé avec succès."
