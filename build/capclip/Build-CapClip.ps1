param(
    [Parameter(Mandatory = $true)] [string] $FFmpegDirectory,
    [Parameter(Mandatory = $true)] [string] $NsisCompiler,
    [string] $Dotnet = 'dotnet',
    [string] $OutputDirectory = (Join-Path (Get-Location) 'dist-capclip')
)
$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
$ffmpegRoot = (Resolve-Path -LiteralPath $FFmpegDirectory).Path
foreach ($relative in @('bin\ffmpeg.exe','bin\ffprobe.exe','bin\ffplay.exe','LICENSE','README.txt')) {
    if (!(Test-Path -LiteralPath (Join-Path $ffmpegRoot $relative))) {
        throw "The FFmpeg shared build is missing $relative."
    }
}
$compiler = (Resolve-Path -LiteralPath $NsisCompiler).Path
$output = [IO.Path]::GetFullPath($OutputDirectory)
New-Item -Path $output -ItemType Directory -Force | Out-Null
$work = Join-Path $output ('build-' + [Guid]::NewGuid().ToString('N'))
$stage = Join-Path $work 'stage'
New-Item -Path $stage -ItemType Directory -Force | Out-Null
& $Dotnet publish (Join-Path $repo 'src\Filee.App\Filee.App.csproj') -c Release -r win-x64 --self-contained true -o $stage -p:DebugType=None -p:DebugSymbols=false -p:PublishReadyToRun=false -p:GenerateDocumentationFile=false
if ($LASTEXITCODE -ne 0) { throw 'The CapClip build failed.' }
Rename-Item -LiteralPath (Join-Path $stage 'Filee.exe') -NewName 'CapClip.exe'
$engine = Join-Path $stage 'engines\ffmpeg'
New-Item -ItemType Directory -Path $engine -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $ffmpegRoot 'bin') -Destination $engine -Recurse
Copy-Item -LiteralPath (Join-Path $ffmpegRoot 'LICENSE'),(Join-Path $ffmpegRoot 'README.txt') -Destination $engine
Copy-Item -LiteralPath (Join-Path $repo 'LICENSE'),(Join-Path $repo 'THIRD-PARTY-NOTICES.md'),(Join-Path $repo 'CAPCLIP.md') -Destination $stage
$uninstallList = Join-Path $work 'uninstall-files.nsh'
$fileLines = Get-ChildItem -LiteralPath $stage -Recurse -File | ForEach-Object {
    '  Delete /REBOOTOK "$INSTDIR\' + $_.FullName.Substring($stage.Length + 1) + '"'
}
$directoryLines = Get-ChildItem -LiteralPath $stage -Recurse -Directory | Sort-Object FullName -Descending | ForEach-Object {
    '  RMDir /REBOOTOK "$INSTDIR\' + $_.FullName.Substring($stage.Length + 1) + '"'
}
$fileLines + $directoryLines | Set-Content -LiteralPath $uninstallList -Encoding utf8
$setup = Join-Path $output 'CapClip-1.0.0-Windows-x64-Setup.exe'
$icon = Join-Path $repo 'src\Filee.App\Assets\Icons\capclip.ico'
$welcome = Join-Path $PSScriptRoot 'capclip-welcome.bmp'
& $compiler "/DOUTPUT=$setup" "/DSTAGE=$stage" "/DICON=$icon" "/DWELCOME=$welcome" "/DUNINSTALL_FILES=$uninstallList" (Join-Path $PSScriptRoot 'setup.nsi')
if ($LASTEXITCODE -ne 0) { throw 'The installer build failed.' }
Get-Item -LiteralPath $setup
