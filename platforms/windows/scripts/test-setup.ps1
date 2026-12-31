<#
.SYNOPSIS
Installs, updates, moves and uninstalls Jellyfesh with its Setup as people do, and checks what is there
after each.

.DESCRIPTION
This is what CI runs after scripts/installer.ps1 (.github/workflows/ci.yml, "Setup"), all of it silent:

  1. for this user into a folder chosen with /DIR= (a path with spaces), with its Start menu shortcut.
     Jellyfesh's folder has Jellyfesh.exe and a few named folders and nothing else (docs/windows.md, "The
     app's folder"); an update into another folder moves it, and the next one stays there; uninstalled,
     nothing is left;
  2. a folder that holds other files is refused and left as it was;
  3. with -Previous, the Setup of a version that had all its files in one folder (up to v0.1.2): installed,
     its shortcuts as they are on a PC in dark mode with Jellyfesh pinned to the taskbar, and still running
     when this Setup updates it in the same folder. The running one is closed, none of its files stays, the
     shortcuts start the new one, which opens every page (scripts/smoke-test.ps1) on the library the earlier
     one made and gives the shortcuts their icon back; uninstalled, the library stays;
  4. for all users, in Program Files with the Start menu of all users, and uninstalled.

Exits 1 at the first thing that is not as it should be, after Setup's own log.

.PARAMETER Setup
Jellyfesh-<version>-Windows-Setup.exe.

.PARAMETER Previous
An earlier version's Setup, for 3. Without it 3 is left out.

.PARAMETER WorkDir
Where the folders and logs go. Default: jellyfesh-setup in RUNNER_TEMP or the temporary folder.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Setup,

    [string] $Previous,

    [string] $WorkDir
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Setup = (Resolve-Path $Setup).Path
if (-not $WorkDir) {
    $temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
    $WorkDir = Join-Path $temp 'jellyfesh-setup'
}
if (Test-Path $WorkDir) { Remove-Item $WorkDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null

$StartMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Jellyfesh.lnk'
$Desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Jellyfesh.lnk'
$Pinned = Join-Path $env:APPDATA 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Jellyfesh.lnk'
$Entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{9AC75CB1-82E8-4F40-B9EB-72E1AB627A4E}_is1'
$Shell = New-Object -ComObject WScript.Shell
$script:Runs = 0

# Runs a Setup silently and returns its exit code; its log is <WorkDir>\setup-<n>.log.
function Invoke-Setup([string] $File, [string[]] $Arguments) {
    $script:Runs++
    $script:Log = Join-Path $WorkDir "setup-$script:Runs.log"
    $all = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$script:Log`"") + $Arguments
    return (Start-Process $File -ArgumentList $all -Wait -PassThru).ExitCode
}

# Stops with what is wrong, after the last Setup's log.
function Stop-With([string] $What) {
    if (Test-Path $script:Log) { Get-Content $script:Log | ForEach-Object { Write-Host "   $_" } }
    throw $What
}

# Jellyfesh in $Folder as Setup leaves it: its executable, its folders and nothing else.
function Assert-Installed([string] $Folder) {
    if (-not (Test-Path (Join-Path $Folder 'Jellyfesh.exe'))) { Stop-With "no Jellyfesh.exe in $Folder" }
    $there = @(Get-ChildItem $Folder -Force | ForEach-Object Name)
    $unexpected = @($there | Where-Object { $_ -notin 'Jellyfesh.exe', 'App', 'Licences', 'Plugins', 'Uninstall' })
    if ($unexpected.Count -gt 0) { Stop-With "$Folder also holds $($unexpected -join ', ')" }
    foreach ($needed in 'App\Jellyfesh.dll', 'App\App.manifest', 'Licences\Third-Party Notices.txt', 'Uninstall\unins000.exe') {
        if (-not (Test-Path (Join-Path $Folder $needed))) { Stop-With "$Folder lacks $needed" }
    }
    $installed = Get-ItemProperty $Entry -ErrorAction SilentlyContinue
    if ($installed) {
        if ($installed.InstallLocation.TrimEnd('\') -ne $Folder) { Stop-With "Installed apps has Jellyfesh in $($installed.InstallLocation)" }
        if ($installed.UninstallString.Trim('"') -ne (Join-Path $Folder 'Uninstall\unins000.exe')) { Stop-With "Installed apps uninstalls with $($installed.UninstallString)" }
        if (-not (Test-Path $installed.DisplayIcon)) { Stop-With "Installed apps has no icon at $($installed.DisplayIcon)" }
    }
}

# A shortcut starts Jellyfesh in $Folder; with -Icon, its picture is there too.
function Assert-Shortcut([string] $Link, [string] $Folder, [switch] $Icon) {
    if (-not (Test-Path $Link)) { Stop-With "no shortcut at $Link" }
    $shortcut = $Shell.CreateShortcut($Link)
    if ($shortcut.TargetPath -ne (Join-Path $Folder 'Jellyfesh.exe')) { Stop-With "$Link leads to $($shortcut.TargetPath)" }
    $picture = $shortcut.IconLocation -replace ',-?\d+$', ''
    if ($Icon -and $picture -and -not (Test-Path $picture)) { Stop-With "$Link has no icon at $picture" }
}

# Uninstalls as Settings does; nothing of Jellyfesh's folder is left.
function Invoke-Uninstall([string] $Folder) {
    Start-Process (Join-Path $Folder 'Uninstall\unins000.exe') -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait | Out-Null
    # The uninstaller goes on in a copy of itself: wait until the folder has gone.
    for ($i = 0; $i -lt 120 -and (Test-Path $Folder); $i++) { Start-Sleep -Seconds 1 }
    if (Test-Path $Folder) { throw "the uninstaller left in ${Folder}: $((Get-ChildItem $Folder -Recurse | ForEach-Object FullName) -join ', ')" }
    Start-Sleep -Seconds 3
}

Write-Host '== a chosen folder, for this user' -ForegroundColor Cyan
$chosen = Join-Path $WorkDir 'Chosen Folder\Jellyfesh'
$code = Invoke-Setup $Setup @('/CURRENTUSER', "/DIR=`"$chosen`"")
if ($code -ne 0) { Stop-With "Setup into $chosen exited with $code" }
Assert-Installed $chosen
Assert-Shortcut $StartMenu $chosen -Icon
Write-Host "   $chosen`: $((Get-ChildItem $chosen | ForEach-Object Name) -join ', ')"

# An update into another folder moves Jellyfesh: the earlier folder goes, and the Start menu shortcut and
# Installed apps lead to the new one. One without /DIR= stays in the folder Jellyfesh is in.
$moved = Join-Path $WorkDir 'Moved Folder\Jellyfesh'
$code = Invoke-Setup $Setup @('/CURRENTUSER', "/DIR=`"$moved`"")
if ($code -ne 0) { Stop-With "the update into $moved exited with $code" }
Assert-Installed $moved
if (Test-Path $chosen) { Stop-With "the update into $moved left the earlier folder $chosen" }
Assert-Shortcut $StartMenu $moved -Icon
$code = Invoke-Setup $Setup @('/CURRENTUSER')
if ($code -ne 0) { Stop-With "the update in place exited with $code" }
Assert-Installed $moved
Write-Host '   an update into another folder moved it, and the next one stayed there'
Invoke-Uninstall $moved
if (Test-Path $StartMenu) { throw "the uninstaller left $StartMenu" }

Write-Host '== a folder that holds other files' -ForegroundColor Cyan
$busy = Join-Path $WorkDir 'Busy Folder'
New-Item -ItemType Directory -Force $busy | Out-Null
Set-Content (Join-Path $busy 'keep.txt') 'not Jellyfesh'
$code = Invoke-Setup $Setup @('/CURRENTUSER', "/DIR=`"$busy`"")
if ($code -eq 0 -or @(Get-ChildItem $busy -Recurse).Count -ne 1) { Stop-With "Setup installed into a folder that holds other files (exit code $code)" }
Write-Host "   refused (exit code $code) and left as it was"

if ($Previous) {
    $Previous = (Resolve-Path $Previous).Path
    Write-Host "== an update over $(Split-Path $Previous -Leaf), in its folder and while it runs" -ForegroundColor Cyan
    $folder = Join-Path $WorkDir 'Music & More\Jellyfesh'
    $code = Invoke-Setup $Previous @('/CURRENTUSER', "/DIR=`"$folder`"")
    if ($code -ne 0) { Stop-With "$Previous exited with $code" }
    $before = @(Get-ChildItem $folder)
    Write-Host "   before: $($before.Count) files and folders in $folder"

    # As the app leaves them in dark mode, where its icon is Steel; Explorer copies the Start menu's shortcut
    # when somebody pins Jellyfesh to the taskbar.
    New-Item -ItemType Directory -Force (Split-Path $Pinned) | Out-Null
    foreach ($link in $StartMenu, $Desktop, $Pinned) {
        $shortcut = $Shell.CreateShortcut($link)
        $shortcut.TargetPath = Join-Path $folder 'Jellyfesh.exe'
        $shortcut.IconLocation = "$(Join-Path $folder 'Assets\Icons\steel.ico'),0"
        $shortcut.Save()
        Assert-Shortcut $link $folder -Icon
    }

    $running = Start-Process (Join-Path $folder 'Jellyfesh.exe') -PassThru
    for ($i = 0; $i -lt 60 -and -not $running.HasExited -and $running.MainWindowHandle -eq 0; $i++) { Start-Sleep -Seconds 1; $running.Refresh() }
    if ($running.HasExited -or $running.MainWindowHandle -eq 0) { throw 'the earlier Jellyfesh opened no window' }
    Start-Sleep -Seconds 5
    $data = Join-Path $env:APPDATA 'Jellyfesh'
    $kept = @(Get-ChildItem $data -Recurse -File | ForEach-Object FullName)
    if ($kept.Count -eq 0) { throw "the earlier Jellyfesh wrote nothing in $data" }

    $code = Invoke-Setup $Setup @('/CURRENTUSER')
    if ($code -ne 0) { Stop-With "the update over $(Split-Path $Previous -Leaf) exited with $code" }
    if (-not $running.HasExited) { Stop-With 'the earlier Jellyfesh still runs after the update' }
    Assert-Installed $folder
    # A database's journal goes when the app is closed.
    $gone = @($kept | Where-Object { $_ -notmatch '-(wal|shm|journal)$' -and -not (Test-Path -LiteralPath $_) })
    if ($gone.Count -gt 0) { Stop-With "the update removed $($gone -join ', ')" }
    foreach ($link in $StartMenu, $Desktop, $Pinned) { Assert-Shortcut $link $folder }
    Write-Host "   after: $((Get-ChildItem $folder | ForEach-Object Name) -join ', ')"

    # From its shortcut's target, on the library and settings the earlier one made.
    & (Join-Path $PSScriptRoot 'smoke-test.ps1') -App $folder -DefaultFolders -InPlaceOnly -WorkDir (Join-Path $WorkDir 'smoke')
    if ($LASTEXITCODE -ne 0) { throw 'the updated Jellyfesh did not open every page' }
    foreach ($link in $StartMenu, $Desktop, $Pinned) { Assert-Shortcut $link $folder -Icon }
    Write-Host '   the shortcuts start it and have their icon'

    Invoke-Uninstall $folder
    foreach ($link in $Desktop, $Pinned) { Remove-Item $link -Force -ErrorAction SilentlyContinue }
    if (-not (Test-Path $data)) { throw "the uninstaller removed $data" }
    Write-Host "   uninstalled; the settings and library stayed in $data"
}

Write-Host '== for all users' -ForegroundColor Cyan
$code = Invoke-Setup $Setup @('/ALLUSERS')
$everyone = Join-Path $env:ProgramFiles 'Jellyfesh'
if ($code -ne 0) { Stop-With "Setup for all users exited with $code" }
Assert-Installed $everyone
Assert-Shortcut (Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'Jellyfesh.lnk') $everyone -Icon
Invoke-Uninstall $everyone
Write-Host "   in $everyone, and uninstalled"

Write-Host 'Setup: everything as it should be' -ForegroundColor Green
