# Upgrade test for Windows, the twin of upgrade_test.sh: install the released v0.1.4, then run the new setup the
# way v0.1.4's updater does. It uses the real user profile and overwrites romhop's settings and token there, so
# outside CI it needs -Force; run it only in a throwaway VM.
# Usage: upgrade_test.ps1 -Old OLD.exe -New NEW.exe -Version NEW_VERSION
param(
    [Parameter(Mandatory)][string]$Old,
    [Parameter(Mandatory)][string]$New,
    [Parameter(Mandatory)][string]$Version,
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
if (-not $env:CI -and -not $Force) { throw 'this overwrites the romhop settings and token of this user; pass -Force' }

$installDir = "$env:LOCALAPPDATA\Programs\romhop"
$exe = "$installDir\romhop.exe"
$com = "$installDir\romhop.com"
$data = "$env:LOCALAPPDATA\romhop\romhop"
$token = 'rmm_upgrade_test'

function Fail($message) { throw "upgrade test: $message" }

function Start-Program($file, [string[]]$arguments) {
    $options = @{ FilePath = $file; PassThru = $true }
    if ($arguments) { $options.ArgumentList = $arguments }
    $process = Start-Process @options
    # Without a cached handle the exit code is lost.
    $null = $process.Handle
    $process
}

function Invoke-Program($file, [string[]]$arguments) {
    $process = Start-Program $file $arguments
    if (-not $process.WaitForExit(180000)) { $process.Kill(); Fail "$file $arguments did not end" }
    if ($process.ExitCode -ne 0) { Fail "$file $arguments exited with $($process.ExitCode)" }
}

function Wait-Until($seconds, [scriptblock]$condition) {
    for ($i = 0; $i -lt $seconds; $i++) {
        if (& $condition) { return $true }
        Start-Sleep 1
    }
    $false
}

# Path and checksum of the user's files.
function Get-UserFiles {
    $files = "$data\settings.ini", "$data\mapping_cache.json", "$data\platform_names.json", "$data\Cache\covers\1.img"
    (Get-FileHash $files | ForEach-Object { "$($_.Hash) $($_.Path)" }) -join "`n"
}

$silent = '/VERYSILENT', '/NORESTART', '/SUPPRESSMSGBOXES'
try {
    Write-Host '== install v0.1.4'
    Invoke-Program $Old $silent
    if (-not (Test-Path "$installDir\_internal")) { Fail 'no PyInstaller folder after installing v0.1.4' }

    Write-Host '== write settings, token and caches'
    $roms = New-Item -ItemType Directory -Force "$env:TEMP\romhop-upgrade-roms"
    # Nothing listens on port 1.
    Invoke-Program $exe @('login', '--url', 'http://127.0.0.1:1', '--token', $token)
    Invoke-Program $exe @('config', 'set', 'roms_root', $roms.FullName)
    New-Item -ItemType Directory -Force "$data\Cache\covers" | Out-Null
    Set-Content "$data\mapping_cache.json" '{}'
    Set-Content "$data\platform_names.json" '{"snes": "Super Nintendo"}'
    Set-Content "$data\Cache\covers\1.img" 'cover'

    Write-Host '== start v0.1.4: it runs during a real update'
    $oldApp = Start-Program $exe
    Start-Sleep 10
    if ($oldApp.HasExited) { Fail "v0.1.4 did not keep running (exit code $($oldApp.ExitCode))" }
    $before = Get-UserFiles

    Write-Host '== upgrade'
    Invoke-Program $New $silent
    if ($oldApp.HasExited) { Fail 'the setup closed v0.1.4, which waits for it' }
    $started = Get-Process romhop -ErrorAction SilentlyContinue | Where-Object Path -eq $exe |
        Where-Object StartTime -gt $oldApp.StartTime.AddSeconds(9)
    if ($started) { Fail 'the upgrade started the app' }
    if ((Get-UserFiles) -ne $before) { Fail 'the upgrade changed settings or caches' }
    $installed = & $com --version
    if ($installed -ne "romhop $Version") { Fail "installed: $installed, expected $Version" }

    Write-Host '== the new version reads the old settings and token'
    $shown = (& $com config show) -join "`n"
    Write-Host $shown
    if (-not $shown.Contains('http://127.0.0.1:1') -or -not $shown.Contains($roms.FullName)) {
        Fail 'the new version does not read the old settings'
    }
    $server = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $server.Start()
    & $com config set romm_url "http://127.0.0.1:$($server.LocalEndpoint.Port)"
    $request = Start-Program $com @('download', 'zelda')
    if (-not (Wait-Until 30 { $server.Pending() })) { Fail 'the new version did not contact the server: no token?' }
    $client = $server.AcceptTcpClient()
    $reader = [IO.StreamReader]::new($client.GetStream())
    $headers = while ($line = $reader.ReadLine()) { $line }
    $client.Close()
    $server.Stop()
    if (-not $request.WaitForExit(60000)) { $request.Kill() }
    if ($headers -notcontains "Authorization: Bearer $token") { Fail 'the new version did not send the old token' }

    Write-Host '== the first start removes what v0.1.4 left'
    $oldApp.Kill()
    $oldApp.WaitForExit()
    $newApp = Start-Program $exe
    $clean = Wait-Until 60 { -not (Test-Path "$installDir\_internal") -and -not (Test-Path "$installDir\*.old") }
    if (-not $clean) { Get-ChildItem $installDir; Fail 'old program files left' }
    if ($newApp.HasExited) { Fail "the new version did not keep running (exit code $($newApp.ExitCode))" }

    Write-Host 'upgrade test passed'
}
finally {
    Get-Process romhop -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$installDir\*" } | Stop-Process -Force
}
