param(
    [Parameter(Mandatory = $true)] [string] $FFmpegDirectory,
    [Parameter(Mandatory = $true)] [string] $NsisCompiler,
    [string] $ExecutablePath,
    [string] $OutputDirectory = (Join-Path (Get-Location) 'artifacts\native')
)
$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
$ffmpeg = (Resolve-Path -LiteralPath $FFmpegDirectory).Path
$compiler = (Resolve-Path -LiteralPath $NsisCompiler).Path
foreach ($relative in @('bin\ffmpeg.exe','bin\ffprobe.exe','LICENSE','README.txt')) {
    if (!(Test-Path -LiteralPath (Join-Path $ffmpeg $relative))) { throw "FFmpeg shared build is missing $relative" }
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
$work = Join-Path $output ('build-' + [Guid]::NewGuid().ToString('N'))
$stage = Join-Path $work 'stage'
$engine = Join-Path $stage 'engines\ffmpeg'
New-Item -Path (Join-Path $engine 'bin') -ItemType Directory -Force | Out-Null
Push-Location (Join-Path $repo 'native')
try {
    if (!$ExecutablePath) {
        if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $output 'target' }
        cargo +stable-x86_64-pc-windows-msvc build --locked --release
        if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
        $ExecutablePath = Join-Path $env:CARGO_TARGET_DIR 'release\capclip.exe'
    }
    Copy-Item -LiteralPath $ExecutablePath -Destination (Join-Path $stage 'CapClip.exe')
    $metadata = cargo metadata --offline --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $nativeNotices = Join-Path $stage 'rust-licenses'
    New-Item -Path $nativeNotices -ItemType Directory -Force | Out-Null
    foreach ($package in $metadata.packages) {
        if ($null -eq $package.source) { continue }
        $packageFolder = Split-Path -Parent $package.manifest_path
        $files = Get-ChildItem -LiteralPath $packageFolder -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE|COPYRIGHT|OFL)([._-]|$)'
        if ($package.name -eq 'epaint_default_fonts') { $files = @($files) + @(Get-ChildItem -LiteralPath (Join-Path $packageFolder 'fonts') -File | Where-Object Name -Match '(?i)license|ofl|notice|copying') }
        if ($files) {
            $destination = Join-Path $nativeNotices ($package.name + '-' + $package.version)
            New-Item -Path $destination -ItemType Directory -Force | Out-Null
            $files | Copy-Item -Destination $destination
        }
    }
    $metadata.packages | ForEach-Object { "$($_.name) $($_.version) - $($_.license) - $($_.repository)" } | Set-Content -Encoding utf8 (Join-Path $nativeNotices 'DEPENDENCIES.txt')
} finally { Pop-Location }
Copy-Item -LiteralPath (Join-Path $ffmpeg 'LICENSE'),(Join-Path $ffmpeg 'README.txt') -Destination $engine
Get-ChildItem -LiteralPath (Join-Path $ffmpeg 'bin') -File | Where-Object { $_.Extension -eq '.dll' -or $_.Name -in @('ffmpeg.exe','ffprobe.exe') } | Copy-Item -Destination (Join-Path $engine 'bin')
Copy-Item -LiteralPath (Join-Path $repo 'LICENSE'),(Join-Path $repo 'THIRD-PARTY-NOTICES.md') -Destination $stage
$uninstall = Join-Path $work 'uninstall-files.nsh'
$fileLines = Get-ChildItem -LiteralPath $stage -Recurse -File | ForEach-Object { '  Delete /REBOOTOK "$INSTDIR\' + $_.FullName.Substring($stage.Length + 1) + '"' }
$dirLines = Get-ChildItem -LiteralPath $stage -Recurse -Directory | Sort-Object FullName -Descending | ForEach-Object { '  RMDir /REBOOTOK "$INSTDIR\' + $_.FullName.Substring($stage.Length + 1) + '"' }
$fileLines + $dirLines | Set-Content -LiteralPath $uninstall -Encoding utf8
$setup = Join-Path $output 'CapClip-2.0.0-Windows-x64-Setup.exe'
$icon = Join-Path $repo 'src\Filee.App\Assets\Icons\capclip.ico'
$welcome = Join-Path $PSScriptRoot 'capclip-welcome.bmp'
& $compiler "/DOUTPUT=$setup" "/DSTAGE=$stage" "/DICON=$icon" "/DWELCOME=$welcome" "/DUNINSTALL_FILES=$uninstall" (Join-Path $PSScriptRoot 'setup-native.nsi')
if ($LASTEXITCODE -ne 0) { throw 'Installer build failed.' }
Get-Item -LiteralPath $setup
