# PepeResume

A desktop editor for resumes written in [Typst](https://typst.app), with a matching LaTeX version for Overleaf. It runs natively on Windows and Linux, with no browser and no internet connection needed.

## What it does

- Edit with forms, or switch to **Code** and work beside the live page, with Typst highlighting and completion. Click any word on the page to jump to it.
- Add and reorder sections by dragging. Hide a section, its heading or its dates without deleting anything.
- Keep a stash of projects in one file and tick the ones to print.
- Turn any words into a link, and switch all links between labels and icons.
- Save the PDF and a LaTeX file that looks the same with pdfLaTeX, XeLaTeX and LuaLaTeX.
- Reuse sections and entries from your other resumes, or add a project with ready-made AI prompts.
- Every file it replaces is backed up first.

## Programs

| Program | Use |
|---|---|
| `pepe-resume` | The main window, built with GPUI. Its code is in `gpui/` |
| `pepe-resume-tui` | The same editor for the keyboard, in a terminal |

## Install

Download the file for your system from the [latest release](https://github.com/D3athSkulll/PepeResume/releases/latest).

| System | File |
|---|---|
| Windows | `PepeResume-Setup-1.0.0.exe` |
| Ubuntu 22.04 or newer, Debian 12 or newer | `pepe-resume_1.0.0_amd64.deb`, then `sudo apt install ./pepe-resume_1.0.0_amd64.deb` |
| Arch, Manjaro | `pepe-resume-1.0.0-1-x86_64.pkg.tar.zst`, then `sudo pacman -U pepe-resume-1.0.0-1-x86_64.pkg.tar.zst` |
| Other Linux | `pepe-resume-1.0.0-linux-x86_64.tar.gz`, then run `./install.sh` |

The Windows installer is not signed, so Windows may show an "unknown publisher" warning.

## Credits

Pepe the Frog was created by Matt Furie and is © Matt Furie. PepeResume is a fan project and is not affiliated with him. See [CREDITS.md](CREDITS.md) for this and for the software and fonts used.

## Build

Needs Rust. LaTeX is only needed for the LaTeX preview.

```
cd gpui && cargo build --release                                       # the window
cargo build --release                                                  # the terminal version, from the main folder
RESUMES=<folder with your .typ files> cargo test                       # the checks
```

Installers and the architecture are described in [ARCHITECTURE.md](ARCHITECTURE.md).
