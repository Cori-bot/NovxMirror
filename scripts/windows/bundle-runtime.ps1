<#
.SYNOPSIS
    Assemble src-tauri/resources/bin/ avec uxplay-core.dll, dnssd.dll,
    les plugins GStreamer, modules GIO TLS et leur fermeture transitive de DLL UCRT64.
#>
param(
    [string]$MsysRoot = "C:\msys64",
    [string]$CoreDll = "",
    [string]$DnssdDll = ""
)

$ErrorActionPreference = 'Stop'
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$UcrtBin = Join-Path $MsysRoot 'ucrt64\bin'
$UcrtLib = Join-Path $MsysRoot 'ucrt64\lib'
$Objdump = Join-Path $UcrtBin 'objdump.exe'

if (-not $CoreDll) {
    $CoreDll = Join-Path $RepoRoot 'third_party\uxplay\build-ucrt64\uxplay-core.dll'
}
if (-not (Test-Path $CoreDll)) {
    throw "uxplay-core.dll introuvable: $CoreDll (lancez scripts/windows/build-core.ps1 d'abord)"
}

if (-not $DnssdDll) {
    $shimCandidates = @(
        (Join-Path $RepoRoot 'third_party\dnssd-shim\build-ucrt64\dnssd.dll'),
        (Join-Path $RepoRoot 'third_party\dnssd-shim\dnssd.dll'),
        (Join-Path $RepoRoot 'bin\dnssd.dll')
    )
    $DnssdDll = $shimCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $DnssdDll) {
    throw "dnssd.dll introuvable."
}

$OutDir = Join-Path $RepoRoot 'src-tauri\resources\bin'
if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Copy-Item $CoreDll (Join-Path $OutDir 'uxplay-core.dll') -Force
Copy-Item $DnssdDll (Join-Path $OutDir 'dnssd.dll') -Force

# Plugins GStreamer ciblés (Mirroring + Audio basse latence WASAPI2/DirectSound + HLS + MP4 REC)
$PluginAllowList = @(
    'libgstapp.dll',
    'libgstaudioconvert.dll',
    'libgstaudioparsers.dll',
    'libgstaudioresample.dll',
    'libgstautodetect.dll',
    'libgstcoreelements.dll',
    'libgstd3d11.dll',
    'libgstd3d12.dll',
    'libgstdirectsound.dll',
    'libgstisomp4.dll',
    'libgstlibav.dll',
    'libgstnvcodec.dll',
    'libgstplayback.dll',
    'libgsttypefindfunctions.dll',
    'libgstvideoconvertscale.dll',
    'libgstvideofilter.dll',
    'libgstvideoparsersbad.dll',
    'libgstvolume.dll',
    'libgstwasapi.dll',
    'libgstwasapi2.dll',
    'libgstadaptivedemux2.dll',
    'libgstmpegtsdemux.dll',
    'libgstsoup.dll',
    'libgstjpeg.dll'
)

$PlugDst = Join-Path $OutDir 'gstreamer-1.0'
New-Item -ItemType Directory -Force -Path $PlugDst | Out-Null

$CopiedPlugins = @()
foreach ($p in $PluginAllowList) {
    $src = Join-Path $UcrtLib "gstreamer-1.0\$p"
    if (Test-Path $src) {
        Copy-Item $src $PlugDst -Force
        $CopiedPlugins += (Join-Path $PlugDst $p)
    } else {
        Write-Warning "Plugin optionnel absent: $p"
    }
}
Write-Host "[bundle] Copié $($CopiedPlugins.Count) plugins GStreamer ciblés (ultra-léger)."

# Modules GIO TLS pour HLS HTTPS (YouTube / Safari / Photos)
$GioDst = Join-Path $OutDir 'gio\modules'
New-Item -ItemType Directory -Force -Path $GioDst | Out-Null
$CopiedGio = @()
foreach ($m in @('libgioopenssl.dll', 'libgiognutls.dll')) {
    $src = Join-Path $UcrtLib "gio\modules\$m"
    if (Test-Path $src) {
        Copy-Item $src $GioDst -Force
        $CopiedGio += (Join-Path $GioDst $m)
    }
}
Write-Host "[bundle] Copié $($CopiedGio.Count) modules GIO TLS."

# Fermeture transitive des dépendances DLL via objdump
function Get-DllImports([string]$path) {
    $out = & $Objdump -p $path 2>$null
    if ($LASTEXITCODE -ne 0) { throw "objdump a échoué sur $path" }
    $out |
        Select-String -Pattern '^\s+DLL Name:\s+(.+)$' |
        ForEach-Object { $_.Matches[0].Groups[1].Value.Trim() }
}

$queue = New-Object System.Collections.Generic.Queue[string]
$seen = New-Object System.Collections.Generic.HashSet[string]
$seeds = @((Join-Path $OutDir 'uxplay-core.dll'), (Join-Path $OutDir 'dnssd.dll')) + $CopiedPlugins + $CopiedGio

foreach ($img in $seeds) {
    foreach ($dep in (Get-DllImports $img)) { [void]$queue.Enqueue($dep) }
}
# libsoup est parfois dlopen() par libgstsoup.dll — on le seed explicitement
foreach ($extra in @('libsoup-3.0-0.dll', 'libgstriff-1.0-0.dll')) {
    if (Test-Path (Join-Path $UcrtBin $extra)) { [void]$queue.Enqueue($extra) }
}

$copiedDeps = 0
while ($queue.Count -gt 0) {
    $dll = $queue.Dequeue()
    if (-not $seen.Add($dll.ToLowerInvariant())) { continue }
    $src = Join-Path $UcrtBin $dll
    if (-not (Test-Path $src)) { continue }
    Copy-Item $src $OutDir -Force
    $copiedDeps++
    foreach ($dep in (Get-DllImports $src)) { [void]$queue.Enqueue($dep) }
}

$totalMb = (Get-ChildItem -Recurse $OutDir | Measure-Object Length -Sum).Sum / 1MB
Write-Host ("[bundle] {0} DLL runtime copiées — taille totale runtime: {1:N1} Mo" -f $copiedDeps, $totalMb)
