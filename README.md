[![CapClip — Make the cut. A free Windows clip editor for creators](docs/site-assets/cover.webp)](https://iamo3.github.io/CapClip/)

# CapClip

**A free, open-source Windows clip editor for video editors, content creators, clippers, and YouTubers.** The desktop editor is built in Rust with a compact native interface and bundled FFmpeg media tools. Turn recordings into highlights with timeline trimming, precise cuts, sound controls, music, and quick local exports.

<p align="center">
  <a href="https://github.com/iaMO3/CapClip/releases/download/v2.0.0/CapClip-2.0.0-Windows-x64-Setup.exe"><img src="docs/site-assets/download.svg" width="250" alt="Download CapClip for Windows x64"></a>
</p>
<p align="center"><a href="https://iamo3.github.io/CapClip/">Product website</a> · <a href="https://iamo3.github.io/CapClip/#tour">Interactive app tour</a> · <a href="#quick-start">Quick start</a> · <a href="https://github.com/iaMO3/CapClip/releases/latest">Releases</a></p>

## A closer look

[![CapClip editor in dark mode showing video and audio tracks, preview, trimming handles, and export](docs/site-assets/editor-dark.webp)](docs/site-assets/editor-dark.webp)

<table>
  <tr><th align="left">Light mode</th><th align="left">Drag and drop launcher</th></tr>
  <tr><td width="65%"><a href="docs/site-assets/editor-light.webp"><img src="docs/site-assets/editor-light.webp" width="620" alt="CapClip editor in light mode"></a></td><td width="35%"><a href="docs/site-assets/launcher.webp"><img src="docs/site-assets/launcher.webp" width="330" alt="CapClip file launcher and appearance picker"></a></td></tr>
</table>

<details>
<summary>See multilingual editing in CapClip</summary>

[![French editor](docs/site-assets/editor-french.webp)](docs/site-assets/editor-french.webp)

[![Arabic editor with right-to-left controls](docs/site-assets/editor-arabic.webp)](docs/site-assets/editor-arabic.webp)

</details>

These are screenshots of the actual Windows application. The demo footage uses original AI-generated visuals. View the full images or [try the interactive editor](https://iamo3.github.io/CapClip/#playground).

## Quick start

1. Download the [Windows x64 setup](https://github.com/iaMO3/CapClip/releases/latest) and install CapClip. The native Rust installer includes FFmpeg and its required libraries. No .NET or Rust runtime installation is required. It is currently unsigned.
2. Launch CapClip from the Desktop or Start menu. Drag in a video or audio file or choose **Open media**.
3. Drag the start and end handles or split sections on the timeline. Preview the selection and adjust music, volume, fades, and playback speed as needed.
4. Click **Save clip** to export. By default, the clip is saved as a separate file next to the source.

Slide to the sun, monitor, or moon icon to use Light, Dark, or Automatic appearance. The preference is saved between sessions. Choose English, Français, العربية, or Español from the language slider.

## Creator toolkit

| Feature | What it does |
| --- | --- |
| **Trim and split** | Set the start and end, cut at the playhead, delete pieces and close gaps. |
| **Fast or precise cuts** | Copy compatible streams without re-encoding, or encode the clip for precise cut positions. |
| **Audio controls** | View waveforms, adjust volume and speed by piece, mute audio, and remove silent stretches. |
| **Music and fades** | Add music from local files and apply fades at the beginning or end. |
| **Frame marking** | Annotate selected frames and export marked copies as images or a PDF. |
| **Appearance** | Switch between Light, Dark, and Automatic with the icon slider. |
| **Languages** | English, French, Arabic, and Spanish. |
| **Local editing** | Open and process media on your Windows PC, with no account or upload required. |

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Space | Play or pause |
| C | Split at playhead |
| Delete | Remove selected piece or track content |
| Shift + Delete | Remove a piece and close the gap |
| Ctrl + Z / Ctrl + Y | Undo / redo |
| S / E / P | Select start, end, or playhead |
| Left / Right | Move by 0.1 seconds |
| Shift + Left / Right | Move by 1 second |
| F | Mark the displayed frame |
| Z | Zoom the timeline |
| Enter | Save clip |
| Esc | Stop playback or close |

The editor supports numerous video and audio formats through FFmpeg. Fast cuts can start at a preceding keyframe. Turn off fast mode for precise frame-based edits.

## Downloads

CapClip 2.0.0 is the native Rust edition for Windows x64. The previous [1.0.0 release](https://github.com/iaMO3/CapClip/releases/tag/v1.0.0) remains available.

- [CapClip Windows x64 installer](https://github.com/iaMO3/CapClip/releases/download/v2.0.0/CapClip-2.0.0-Windows-x64-Setup.exe)
- [FFmpeg source snapshot, build information and license](https://github.com/iaMO3/CapClip/releases/download/v2.0.0/CapClip-FFmpeg-9.1-Source.zip)
- [SHA-256 checksums](https://github.com/iaMO3/CapClip/releases/download/v2.0.0/CapClip-SHA256SUMS.txt)

## Build from source

CapClip 2.0 uses Rust, egui, and external FFmpeg processes. Install the Windows MSVC Rust toolchain and Visual Studio C++ build tools to compile it. For the Windows installer, use NSIS and the documented FFmpeg shared build.

```powershell
.\build\capclip\Build-Native.ps1 -FFmpegDirectory "C:\path\to\ffmpeg" -NsisCompiler "C:\path\to\makensis.exe"
```

See [native/README.md](native/README.md) for the native build and test instructions. The original Filee-derived 1.x implementation is retained in the repository and documented in [CAPCLIP.md](CAPCLIP.md).
## Contributing

Have a reproducible issue or a workflow improvement in mind? Open an [issue](https://github.com/iaMO3/CapClip/issues) with your Windows version, CapClip version, file format, and steps to reproduce. Please avoid uploading private recordings or logs containing personal file paths.

## Credits and licensing

CapClip is by **MO3**, with Digital Rise branding. The earlier editor and its design are derived from [Filee](https://github.com/KnifeLemon/Filee) by Myeonggu Kim (KnifeLemon) and its contributors, licensed under MIT. The original copyright and source license remain in [LICENSE](LICENSE). See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) for dependency notices.

The Windows installer bundles an unmodified Gyan FFmpeg 9.1 shared build under GPLv3. FFmpeg's build README, license, and exact source revision are linked in [CAPCLIP.md](CAPCLIP.md), and its source archive is available in the release assets. FFmpeg is invoked as an external program. The project is independent of YouTube and the other platforms creators publish to.
