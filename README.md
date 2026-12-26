<h1 align="center">
  <a href="https://iamo3.github.io/CapClip/"><img src="docs/site-assets/cover.webp" width="1120" alt="CapClip by MO3 — Make the cut. A Windows video and audio editor with a preview, trim handles and a three-track timeline."></a>
</h1>

<p align="center">
  <strong>Cut highlights from your recordings on Windows.</strong><br>
  Trim a YouTube take, cut a stream highlight or pick out a sound bite.<br>
  CapClip works offline and saves each clip beside the original file.
</p>

<p align="center">
  <a href="https://github.com/iaMO3/CapClip/releases/download/v1.0.0/CapClip-1.0.0-Windows-x64-Setup.exe"><img src="docs/site-assets/download.svg" width="250" alt="Download CapClip 1.0.0 for Windows x64"></a>
</p>

<p align="center">
  <a href="https://github.com/iaMO3/CapClip/releases/tag/v1.0.0"><strong>v1.0.0</strong></a> &nbsp;·&nbsp; Windows x64 &nbsp;·&nbsp; 66 MiB &nbsp;·&nbsp; <a href="LICENSE">MIT License</a> &nbsp;·&nbsp; By <a href="https://github.com/iaMO3">MO3</a>
</p>

<p align="center">
  <a href="https://iamo3.github.io/CapClip/">Website</a> &nbsp;·&nbsp;
  <a href="https://iamo3.github.io/CapClip/#playground">Try the editor</a> &nbsp;·&nbsp;
  <a href="#first-time-setup">Quick start</a> &nbsp;·&nbsp;
  <a href="#editing-tools">Features</a> &nbsp;·&nbsp;
  <a href="#keyboard-shortcuts">Shortcuts</a> &nbsp;·&nbsp;
  <a href="#build-from-source">Build from source</a>
</p>

## A 16-second recording, trimmed to 5.7 seconds

In the example below, the blue handles mark **0:01.7** and **0:07.4**. The preview shows the last frame of the selection. Use the three tracks below to split the video, adjust the original audio and add music.

<p align="center">
  <a href="docs/site-assets/editor-dark.webp"><img src="docs/site-assets/editor-dark.webp" width="440" alt="Dark mode showing a 5.7-second selection from a 16-second racing clip."></a>
  <a href="docs/site-assets/editor-light.webp"><img src="docs/site-assets/editor-light.webp" width="440" alt="Light mode showing the full recording, video thumbnails and audio waveform."></a>
</p>

<p align="center">
  Select either screenshot to enlarge it.<br>
  <a href="https://iamo3.github.io/CapClip/#playground"><strong>Try the interactive demo</strong></a> to trim, split and preview sample footage. The demo simulates saving.
</p>

## First-time setup

<table>
  <tr>
    <td width="45%" valign="middle">
      <a href="docs/site-assets/launcher.webp"><img src="docs/site-assets/launcher.webp" width="390" alt="CapClip launcher with a drop area, Open media button and theme and language sliders."></a>
    </td>
    <td width="55%" valign="middle">
      <h3>One Windows installer</h3>
      <p>The setup includes the Rust editor, FFmpeg, FFprobe and the required media libraries. You can start editing offline right away.</p>
      <p><a href="https://github.com/iaMO3/CapClip/releases/download/v1.0.0/CapClip-1.0.0-Windows-x64-Setup.exe"><strong>Download the Windows x64 setup &rarr;</strong></a></p>
      <p><small>The installer is unsigned. Close CapClip before upgrading.</small></p>
    </td>
  </tr>
</table>

1. **Open a recording.** Launch CapClip from the desktop or Start menu. Drop a file onto the launcher or select **Open media**.
2. **Choose the highlight.** Drag the start and end handles on the filmstrip. Press **Space** to preview the selection.
3. **Cut out a section.** Place the playhead at each end of the section and press **C** at each point. Select the middle piece on **V1** and press **Shift + Delete** to close the gap.
4. **Save the clip.** Select **Save clip** or press **Enter**. A file named like `Highlight reel_clip.mp4` appears beside the original. CapClip adds a number if that name is already in use.

## Editing tools

<p align="center">
  <a href="https://iamo3.github.io/CapClip/#playground"><img src="docs/site-assets/filmstrip.webp" width="900" alt="Four frames from the sample recording, from the starting line to the finish."></a>
</p>

| Tool | How to use it |
| --- | --- |
| **Video · V1** | Drag a piece’s edge to trim it. Hold Ctrl or Shift while clicking pieces, or drag across them to select several at once. Use the 15, 30 or 60 second presets on longer recordings. |
| **Original audio · A1** | Select a piece to change its volume or playback speed. Press Delete on A1 to toggle mute. Use **Remove silence** to cut quiet stretches from a recording. |
| **Music · A2** | Select **Music** to add local audio files. Reorder songs, adjust the volume, drag the track to choose its start time and loop the playlist. |
| **Fades** | Turn on **Fade in** or **Fade out** for a gradual transition at either end of the clip. |
| **Marked frames** | Press **F** to draw, highlight, label or number a frame. Add a note and save the image. Open **Marked frames** to revisit a moment or export the collection as PNGs or a PDF. |
| **Multiple files** | Open several files together. Save each clip or choose **Skip** to move to the next recording. |

## Fast or precise exports

- **Fast, no re-encoding** copies compatible streams for a single unmodified segment. The cut can start at an earlier keyframe.
- **Precise** re-encodes the selection as MP4 for video or M4A for audio. Choose it when the cut needs to start on a specific frame. CapClip uses this mode automatically when edits such as fades, speed changes or added music require encoding.

## Appearance and languages

Choose the **sun**, **monitor** or **moon** for Light, Automatic or Dark mode. Automatic follows your Windows appearance. The language slider switches between English, French, Arabic and Spanish.

<p align="center">
  <a href="docs/site-assets/editor-french.webp"><img src="docs/site-assets/editor-french.webp" width="440" alt="CapClip in French with localized timeline and export controls."></a>
  <a href="docs/site-assets/editor-arabic.webp"><img src="docs/site-assets/editor-arabic.webp" width="440" alt="CapClip in Arabic with right-to-left controls and a chronological timeline."></a>
</p>

<p align="center"><a href="https://iamo3.github.io/CapClip/#tour">Explore the interface &rarr;</a></p>

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| <kbd>Space</kbd> | Play or pause |
| <kbd>S</kbd> / <kbd>E</kbd> / <kbd>P</kbd> | Select the start, end or playhead |
| <kbd>←</kbd> / <kbd>→</kbd> | Move the selected handle by 0.1 seconds. Hold Shift for 1 second. |
| <kbd>C</kbd> | Split at the playhead |
| <kbd>Ctrl</kbd> + <kbd>A</kbd> | Select all pieces |
| <kbd>Delete</kbd> | Leave a gap on V1, toggle mute on A1 or remove music on A2 |
| <kbd>Shift</kbd> + <kbd>Delete</kbd> | Remove a video piece and close the gap |
| <kbd>Ctrl</kbd> + <kbd>Z</kbd> / <kbd>Ctrl</kbd> + <kbd>Y</kbd> | Undo or redo |
| <kbd>Z</kbd> | Zoom the timeline |
| <kbd>F</kbd> | Mark a video frame |
| <kbd>Enter</kbd> | Save the clip |
| <kbd>Esc</kbd> | Stop playback or return to the launcher |

## Troubleshooting

<details>
<summary><strong>Why does my clip start a little early?</strong></summary>

Fast cuts can begin on a preceding keyframe. Select **Fast, no re-encoding** to switch to **Precise**, then save again.

</details>

<details>
<summary><strong>Where did my clip go?</strong></summary>

Open the folder containing the original recording. Look for the original filename with `_clip` added. If saving fails, check that you can write to that folder and that the drive has enough space.

</details>

<details>
<summary><strong>How do I report a problem?</strong></summary>

[Open an issue](https://github.com/iaMO3/CapClip/issues) with your CapClip version, Windows version, media format and the steps that led to the problem. Use a sample clip and redact personal file paths.

</details>

## Build from source

The [Rust desktop app](native/) uses egui for the interface and FFmpeg for media processing. The [website](docs/) is served through GitHub Pages. See the [build and test guide](native/README.md) for the media test fixtures.

Install the Windows MSVC Rust toolchain and Visual Studio C++ build tools. From the repository root in PowerShell:

```powershell
cargo +stable-x86_64-pc-windows-msvc build --manifest-path native/Cargo.toml --release --locked
cargo +stable-x86_64-pc-windows-msvc test --manifest-path native/Cargo.toml --release --locked
```

To package the app, point the [installer script](build/capclip/Build-Native.ps1) at NSIS and a Windows shared build of FFmpeg with its DLLs, license and README.

```powershell
.\build\capclip\Build-Native.ps1 -FFmpegDirectory "C:\path\to\ffmpeg" -NsisCompiler "C:\path\to\makensis.exe"
```

## License and credits

CapClip is open source under the [MIT License](LICENSE). Its design derives from [Filee](https://github.com/KnifeLemon/Filee) by Myeonggu Kim (KnifeLemon) and contributors. The installer bundles Gyan’s FFmpeg 9.1 shared build as a separate program under GPLv3. [Third-party notices](THIRD-PARTY-NOTICES.md) · [FFmpeg build information](third-party/ffmpeg/BUILD-README.txt) · [FFmpeg license](third-party/ffmpeg/LICENSE) · [Corresponding source](third-party/ffmpeg/CapClip-FFmpeg-9.1-Source.zip)

<p align="center">CapClip by <a href="https://github.com/iaMO3"><strong>MO3</strong></a></p>
