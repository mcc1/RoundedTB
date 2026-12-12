# Packs the Rust build into an MSIX bundle with the Windows SDK tools
# (makepri, makeappx, signtool). Expects `cargo build --release --workspace`
# to have run in rust\ already.
#
#   .github\scripts\Build-Package.ps1 -OutDir out
#   .github\scripts\Build-Package.ps1 -OutDir out -PfxPath RoundedTB.pfx -PfxPassword $pw
#
# Without a certificate the bundle is left unsigned: good for checking that
# packing works, not installable.
param(
    [Parameter(Mandatory)] [string] $OutDir,
    [string] $PfxPath = '',
    [string] $PfxPassword = '',
    # Where the two release exes are.
    [string] $BinDir = '',
    [string] $Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
)

$ErrorActionPreference = 'Stop'
if (-not $BinDir) { $BinDir = Join-Path $Root 'rust\target\release' }

function Find-SdkTool([string] $Name) {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $found = Get-ChildItem -Path $kits -Directory -Filter '10.*' |
        Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "x64\$Name" } |
        Where-Object { Test-Path $_ } |
        Select-Object -First 1
    if (-not $found) { throw "$Name not found under $kits" }
    $found
}

function Invoke-Tool([string] $Exe, [string[]] $Arguments) {
    & $Exe @Arguments | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path $Exe -Leaf) failed with exit code $LASTEXITCODE" }
}

$makepri = Find-SdkTool 'makepri.exe'
$makeappx = Find-SdkTool 'makeappx.exe'

$manifestSource = Join-Path $Root 'packaging\Package.appxmanifest'
$manifestText = [IO.File]::ReadAllText($manifestSource)
if ($manifestText -notmatch '<Identity[^>]*\sVersion="([\d.]+)"') { throw 'No version in the manifest' }
$version = $Matches[1]

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$layout = Join-Path $OutDir 'layout'
$packages = Join-Path $OutDir 'packages'
foreach ($dir in $layout, $packages) {
    if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
}

# What goes in the package: the two programs, the manifest, the tile images.
foreach ($exe in 'roundedtb.exe', 'roundedtb-settings.exe') {
    $source = Join-Path $BinDir $exe
    if (-not (Test-Path $source)) { throw "$source is missing; build the Rust workspace in release mode first" }
    Copy-Item $source $layout
}
Copy-Item $manifestSource (Join-Path $layout 'AppxManifest.xml')
New-Item -ItemType Directory -Force -Path (Join-Path $layout 'Images') | Out-Null
Get-ChildItem (Join-Path $Root 'packaging\Images') -Filter '*.png' |
    Where-Object Name -NotLike '*.backup.png' |
    Copy-Item -Destination (Join-Path $layout 'Images')

# The manifest names "Images\StoreLogo.png"; the files are per scale
# (StoreLogo.scale-100.png ...). resources.pri is the index that maps one to
# the other.
$priConfig = Join-Path $OutDir 'priconfig.xml'
Invoke-Tool $makepri @('createconfig', '/cf', $priConfig, '/dq', 'en-US', '/pv', '10.0.0', '/o')
Invoke-Tool $makepri @('new', '/pr', $layout, '/cf', $priConfig, '/mn', (Join-Path $layout 'AppxManifest.xml'), '/of', (Join-Path $layout 'resources.pri'), '/o')

function Sign([string] $File) {
    $signtool = Find-SdkTool 'signtool.exe'
    Invoke-Tool $signtool @('sign', '/fd', 'SHA256', '/f', $PfxPath, '/p', $PfxPassword, $File)
}

$msix = Join-Path $packages "RoundedTB_${version}_x64.msix"
Invoke-Tool $makeappx @('pack', '/d', $layout, '/p', $msix, '/o')
# The package inside a bundle must be signed before it is bundled.
if ($PfxPath) { Sign $msix }

$bundle = Join-Path $OutDir "RoundedTB.Package_${version}_x64.msixbundle"
Invoke-Tool $makeappx @('bundle', '/d', $packages, '/p', $bundle, '/bv', $version, '/o')
if ($PfxPath) { Sign $bundle } else { Write-Host 'No certificate given: the bundle is unsigned.' }

Write-Host "Bundle: $bundle"
