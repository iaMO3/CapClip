# CapClip Native

CapClip 2.0 is a Windows x64 editor written in Rust, using egui for the desktop interface and FFmpeg for media decoding and exporting. Media stays on your computer.

## Build

Install Rust's Windows MSVC toolchain and the Visual Studio C++ build tools, then run:

```powershell
cargo +stable-x86_64-pc-windows-msvc build --locked --release
```

The application looks for `engines/ffmpeg/bin/ffmpeg.exe` and `ffprobe.exe` beside the executable. If these files are absent it searches the Windows PATH. A distributable shared FFmpeg build and NSIS are required for packaging; from the repository root:

```powershell
.\build\capclip\Build-Native.ps1 -FFmpegDirectory "C:\path\to\ffmpeg" -NsisCompiler "C:\path\to\makensis.exe"
```

The setup includes the executable, the FFmpeg tools and compatible DLLs, and the relevant notices. It does not require .NET or a separate Rust install on the user's computer.

## Tests

```powershell
cargo +stable-x86_64-pc-windows-msvc test --locked
```

To also exercise the media pipeline, set CAPCLIP_TEST_MEDIA to an MP4 file at least three seconds long and CAPCLIP_TEST_ENGINE to the folder containing FFmpeg and FFprobe.

CapClip is distributed under the repository's MIT license. FFmpeg is a separate executable with its own license and corresponding source archive. The original Filee-derived editor remains in the repository for the 1.x releases.
