# Third-party notices

CapClip is MIT-licensed. Its design originates from [Filee](https://github.com/KnifeLemon/Filee/tree/8524209ae09d8a4e54eaaf20e7e10623d9c463bc) by Myeonggu Kim (KnifeLemon) and Filee contributors. The original copyright and permission notice are retained in [LICENSE](LICENSE).

## Rust dependencies

The native edition uses Rust libraries including eframe/egui, image, rodio, rfd, serde and winreg. Versions are pinned in [native/Cargo.lock](native/Cargo.lock). The installer includes a dependency inventory and copies of the applicable license files in its rust-licenses directory. This includes the font notices supplied with egui. Windows system fonts are loaded from the operating system when available.

## FFmpeg

The installer bundles an unmodified Gyan FFmpeg 9.1 Windows x64 shared build under GPLv3. CapClip invokes FFmpeg and FFprobe as separate programs.

- [FFmpeg license](third-party/ffmpeg/LICENSE)
- [Build information](third-party/ffmpeg/BUILD-README.txt)
- [Source revision](https://github.com/FFmpeg/FFmpeg/commit/74e4393595)
- [Corresponding source archive](https://github.com/iaMO3/CapClip/raw/refs/heads/main/third-party/ffmpeg/CapClip-FFmpeg-9.1-Source.zip)

## Website

The website uses [Inter](docs/site-assets/Inter-LICENSE.txt) under the SIL Open Font License. See [demo asset information](docs/site-assets/DEMO-ASSETS.md) for the preview media.
