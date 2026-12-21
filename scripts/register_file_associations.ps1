<#
.SYNOPSIS
    Registers (or unregisters) per-user Windows Explorer file associations
    for Mapveil Level Design formats (.mvproj, .mvw, .mvlevel, .mvl, .mvt, .mve, .mvn).

.DESCRIPTION
    Writes entries under HKCU:\Software\Classes so no administrator rights are required.
    Double-clicking any associated file opens Mapveil directly to the matching workspace.
    Colored icon files are read from assets\file_icons\<ext>.ico when present.

.EXAMPLE
    .\scripts\register_file_associations.ps1 -ExePath "D:\path\to\mv_app.exe"
    .\scripts\register_file_associations.ps1 -Unregister
#>
param(
    [string]$ExePath = "",
    [switch]$Unregister
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$iconDir = Join-Path $repoRoot "assets\file_icons"

$formats = @(
    @{ Ext = ".mvproj";  ProgId = "Mapveil.Project"; Label = "Mapveil Project";  Icon = "mvproj.ico"  },
    @{ Ext = ".mvw";     ProgId = "Mapveil.World";   Label = "Mapveil World";    Icon = "mvw.ico"     },
    @{ Ext = ".mvlevel"; ProgId = "Mapveil.Level";   Label = "Mapveil Level";    Icon = "mvlevel.ico" },
    @{ Ext = ".mvl";     ProgId = "Mapveil.Layer";   Label = "Mapveil Layer";    Icon = "mvl.ico"     },
    @{ Ext = ".mvt";     ProgId = "Mapveil.Tileset"; Label = "Mapveil Tileset";  Icon = "mvt.ico"     },
    @{ Ext = ".mve";     ProgId = "Mapveil.Entity";  Label = "Mapveil Entity";   Icon = "mve.ico"     },
    @{ Ext = ".mvn";     ProgId = "Mapveil.Enum";    Label = "Mapveil Enum";     Icon = "mvn.ico"     }
)

if ($Unregister) {
    foreach ($f in $formats) {
        $extKey = "HKCU:\Software\Classes\$($f.Ext)"
        $progKey = "HKCU:\Software\Classes\$($f.ProgId)"
        if (Test-Path $extKey) { Remove-Item -Path $extKey -Recurse -Force }
        if (Test-Path $progKey) { Remove-Item -Path $progKey -Recurse -Force }
        Write-Host "Unregistered $($f.Ext)"
    }
    exit 0
}

if ([string]::IsNullOrWhiteSpace($ExePath)) {
    $candidates = @(
        (Join-Path $repoRoot "target\release\mv_app.exe"),
        (Join-Path $repoRoot "target\debug\mv_app.exe")
    )
    $ExePath = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}

if ([string]::IsNullOrWhiteSpace($ExePath) -or -not (Test-Path $ExePath)) {
    throw "Could not locate mv_app.exe. Pass -ExePath <path-to-mv_app.exe>."
}

$resolvedExe = (Resolve-Path $ExePath).Path

foreach ($f in $formats) {
    $extKey = "HKCU:\Software\Classes\$($f.Ext)"
    $progKey = "HKCU:\Software\Classes\$($f.ProgId)"
    $iconKey = "$progKey\DefaultIcon"
    $cmdKey = "$progKey\shell\open\command"

    New-Item -Path $extKey -Force | Out-Null
    Set-ItemProperty -Path $extKey -Name "(default)" -Value $f.ProgId

    New-Item -Path $progKey -Force | Out-Null
    Set-ItemProperty -Path $progKey -Name "(default)" -Value $f.Label

    $icoPath = Join-Path $iconDir $f.Icon
    $defaultIcon = if (Test-Path $icoPath) { "$icoPath,0" } else { "$resolvedExe,0" }
    New-Item -Path $iconKey -Force | Out-Null
    Set-ItemProperty -Path $iconKey -Name "(default)" -Value $defaultIcon

    New-Item -Path $cmdKey -Force | Out-Null
    Set-ItemProperty -Path $cmdKey -Name "(default)" -Value "`"$resolvedExe`" `"%1`""

    Write-Host "Registered $($f.Ext) -> $($f.ProgId) (icon: $defaultIcon)"
}

Write-Host "Done. Restart Explorer or refresh icons if Windows caches old ones."
