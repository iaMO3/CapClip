# CapClip 1.0.0

A standalone Windows video and audio clip editor by MO3, with Digital Rise branding, using the Cut a clip editor from Filee. It includes an offline file launcher, timeline editing, fast or precise cuts, music and fades, waveform preview and frame annotation. The appearance can follow Windows automatically or use a saved Light or Dark mode. English, French, Arabic, and Spanish are available in the app.

## Third-party attribution

CapClip is based on Filee v2.7.0 by Myeonggu Kim (KnifeLemon) and Filee contributors, under the MIT License. The exact upstream revision is 8524209ae09d8a4e54eaaf20e7e10623d9c463bc.

- Upstream source: https://github.com/KnifeLemon/Filee/tree/8524209ae09d8a4e54eaaf20e7e10623d9c463bc
- Original copyright and license: LICENSE
- Notices for included dependencies: THIRD-PARTY-NOTICES.md

The setup bundles the unmodified 64-bit shared FFmpeg 9.1 full build from Gyan, licensed under GPLv3. Its license and build README are installed with the executables under `engines/ffmpeg`.

- FFmpeg exact source revision identified by the build README: https://github.com/FFmpeg/FFmpeg/commit/74e4393595
- Build provider and source information: https://www.gyan.dev/ffmpeg/builds/
- FFmpeg licensing information: https://ffmpeg.org/legal.html

Include the corresponding FFmpeg source and associated build information with public binary releases. The FFmpeg binaries are invoked as separate programs. The original Filee source and license are preserved in this project.

## Windows build

The application requires .NET SDK 10 to build. A self-contained Windows x64 publish does not require users to install .NET separately.

```powershell
dotnet publish src/Filee.App/Filee.App.csproj -c Release -r win-x64 --self-contained true -o publish -p:PublishReadyToRun=false
```

Rename `publish/Filee.exe` to `publish/CapClip.exe` and place an FFmpeg Windows shared build with its DLLs, license and README in `publish/engines/ffmpeg`. The executable uses the same internal assembly name as upstream so the XAML resource paths remain compatible. The `build/capclip` folder contains the standalone setup project. To build the setup with NSIS and an FFmpeg shared build, run:

```powershell
.\build\capclip\Build-CapClip.ps1 -FFmpegDirectory "C:\path\to\ffmpeg" -NsisCompiler "C:\path\to\makensis.exe"
```
