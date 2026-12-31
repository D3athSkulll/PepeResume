# PepeResume

## Summary

PepeResume is a native desktop and terminal editor, written in Rust for Windows and Linux, for people who keep their resume in [Typst](https://typst.app) and also want a matching LaTeX version for Overleaf.

There are two programs, built on one shared library:

| Program | Use |
|---|---|
| `pepe-resume` | The main window, built with GPUI. Its code is in `gpui/` |
| `pepe-resume-tui` | The same document editing from the keyboard, in a terminal. It shows the page count and errors, but not the page itself |

Neither uses a browser or web view. Editing works offline. The internet is used only when a resume imports a Typst package that is neither built in nor already on the computer.

## New in 1.1

![Four new features: a layout panel, a layout shared by all resumes in a folder, My details, and a choice of highlights, summary or both.](docs/whats-new-1.1.png)

| Feature | What it does |
|---|---|
| Layout panel | Up to 32 settings for page, colors, font sizes and spacing. **Fit on one page** tightens a resume that is slightly too long |
| Shared layout | A change is saved in the other resumes of the folder too, with a backup. **Only this resume** keeps one separate |
| My details | Contacts, jobs, projects and skills from every resume in one file. Change one, then choose which resumes to update |
| Highlights, Summary or Both | Choose what prints under your name. The other stays in the file |

Also fixed: a line of highlights that wraps no longer ends with a loose dot.

## Features

| Feature | How it is implemented | Where |
|---|---|---|
| Form editing | Each field maps to a path in the document. A change becomes an edit operation that rewrites only that part of the `.typ` text | `gpui/src/form.rs`, `src/doc.rs` |
| Live page preview | The Typst compiler runs inside the program on a background thread. Results from outdated edits are discarded | `src/engine.rs`, `gpui/src/main.rs` |
| Click to edit | A clicked word is matched to its section, entry and field using the text positions from the compiled page. In Code mode the click goes to the word in the source | `src/pagemap.rs` |
| Drag and drop | Sections, entries, bullets and links can be reordered. New sections can be dragged onto the list or the page | `gpui/src/main.rs`, `gpui/src/form.rs` |
| Hide without deleting | A section, its heading or its dates can be left out of the page while the content stays in the file | `src/doc.rs` |
| Entry stash | Unticked projects or jobs stay in the file, marked `visible: false` or `// @stash`, and are not printed | `src/doc.rs` |
| Two code styles | Converts a resume between one data block with a renderer and inline `#section(…)` calls, in both directions | `src/doc.rs` |
| Label or icon links | One switch changes all links between underlined labels and Font Awesome icons | `src/doc.rs`, `assets/link-style.typ` |
| Code editor | Form, Split and Code modes. Highlighting uses Typst's own parser, and completion uses `typst-ide` plus the resume's own field names | `src/syntax.rs`, `src/engine.rs`, `gpui/src/code.rs` |
| LaTeX export | Reads sizes and gaps from the Typst helpers and fills a LaTeX template written for pdfLaTeX, XeLaTeX and LuaLaTeX | `src/latex.rs`, `assets/latex/template.tex` |
| LaTeX preview | Runs the installed LaTeX compiler and shows its PDF in the window | `src/files.rs`, `src/engine.rs` |
| Safe saving | Writes the resume, its PDF and `latex/Name.tex`. Replaced versions are backed up, and changes made by another program are detected | `src/save.rs`, `src/files.rs` |
| Layout settings | Up to 32 settings for page, colours, font sizes and spacing. Each is a number already in the `.typ` file, rewritten in place, so the PDF and LaTeX version follow | `src/layout.rs`, `gpui/src/layout.rs` |
| Shared layout | Resumes in one folder share the values set in the Layout panel. Any resume can keep its own | `src/hub.rs` |
| My details | Collects contacts, jobs, projects and skills from every resume into `pepe-resume.json`. A change is offered to each resume that still has the old text | `src/hub.rs`, `gpui/src/layout.rs` |
| Highlights or summary | Buttons print one, both or neither under the name. The other stays in the file, hidden | `src/doc.rs` |
| Project files | A file tree with new project, file and folder, upload, rename, and delete to a trash folder | `gpui/src/tree.rs`, `src/files.rs` |
| Reuse | Searches the other resumes in the folder and copies a section or entry into the open one | `gpui/src/dialogs.rs` |
| AI prompts and JSON import | Provides prompts to copy into any AI assistant, then turns the pasted answer into a project or a new resume. The program does not call an AI service itself | `src/prompts.rs`, `src/import.rs`, `assets/prompts/` |
| Package check | Lists the LaTeX compilers, LaTeX packages, fonts and Typst imports found on the computer | `src/files.rs` |

## Architecture

![You edit in the window or the terminal. One shared library changes only the edited part of the Typst file, and the Typst compiler and LaTeX export turn it into a page, a PDF and a .tex file.](docs/architecture.png)

1. **Edit.** The window and the terminal both send an edit to the shared library in `src/`.
2. **Change.** The library knows where every value stands in the `.typ` file and replaces only that text, so comments and hand formatting stay.
3. **Show.** The built-in Typst compiler draws the page and writes the PDF. The LaTeX export writes a matching `.tex` file.
4. **Share.** `pepe-resume.json` holds the shared layout and your details. Each resume still works without it.

[ARCHITECTURE.md](ARCHITECTURE.md) describes every file.

## Tech stack

| Technology | Purpose |
|---|---|
| Rust (2021 edition) | Both programs and the shared library |
| Typst 0.15.1 (`typst`, `typst-render`, `typst-pdf`, `typst-layout`, `typst-kit`) | Compiling, drawing pages, PDF output and fonts |
| `typst-ide` | Code completion |
| `comemo` | Limits how long Typst's cached compiler results are kept |
| GPUI 0.3 through `gpui-kit` 1.2 | The main window |
| Ratatui 0.30 | The terminal version |
| `lsp-types`, `image`, `rfd` | Completion items, page images, and the system file and folder pickers |
| `fancy-regex`, `serde_json`, `chrono` | Text matching, JSON import and settings, dates |
| LaTeX (pdfLaTeX, XeLaTeX or LuaLaTeX) | Optional, for the LaTeX preview |
| Font Awesome 7 and `typst-fontawesome` 0.6.0 | Link icons, built into the program |
| Node.js | Linux packaging, icon scripts and the LaTeX comparison checks |
| NSIS | The Windows installer |
| Docker (Ubuntu 22.04) | The Linux build environment |

There is no database or server. The only online service the code contacts is `packages.typst.org`, for missing Typst packages.

## Hard problems solved

**Editing source code through forms without damaging it**
- Problem: writing the whole file again from a data model would lose comments and hand formatting.
- Approach: a small Typst scanner keeps the start and end of every value, and edits replace only that range. Code it does not understand is kept as it is.
- Result: form edits and hand-written Typst work on the same file. `tests/core.rs` checks that each kind of section edit leaves the other sections unchanged.

**Making LaTeX match Typst's layout**
- Problem: Typst and LaTeX place lines, paragraphs and spaces differently.
- Approach: the exporter calculates baseline distances from Typst's layout rules, and the template uses fixed baselines and fixed word spaces.
- Result: one generated file is written to work with three LaTeX compilers. `test/latex.mjs` compares word positions with the Typst PDF, and `test/colour.mjs` compares ink colours.

**Converting between two code styles**
- Problem: inline code has no place for some details that the data block holds, such as section keys, project groups and unprinted fields.
- Approach: those details are written as marker comments and read back when switching again.
- Result: the styles convert in both directions. Files with custom render or contact code are refused with a message instead of being converted wrongly.

**Linking the printed page to its source**
- Problem: the page contains only positioned text, and the same word can appear in several entries.
- Approach: the program finds section headings on the page, then the last entry title before the click, and scores the matching fields using nearby text.
- Result: a click opens the matching field and places the cursor in it. `tests/print.rs` checks that sections are still found when their heading is hidden.

**Saving without losing work**
- Problem: a resume or its LaTeX file may be changed outside the program.
- Approach: a content hash detects changes to the resume, and a checksum line in the LaTeX file detects hand edits. Files are written to a temporary file and then renamed.
- Result: the user chooses which version to keep, and hand-edited LaTeX is left alone. `tests/print.rs` covers both cases.

**Building the Windows window without the Windows SDK**
- Problem: GPUI's Direct3D shaders normally need the SDK's shader compiler.
- Approach: `gpui/shaders.ps1` calls the compiler DLL that ships with Windows, and the compiled shaders are kept in the repository.
- Result: 16 precompiled shader files are used by the build through `gpui/.cargo/config.toml`.

## Facts and numbers

Counted from the source at version 1.1.0.

| Fact | Count |
|---|---|
| Rust source | About 5,200 lines: 4,000 in `src/` and 1,200 in `gpui/src/`. Excludes `tests/`, `examples/` and build scripts |
| Programs | 2, on 1 shared library |
| Automated Rust tests | 21: 7 in `tests/core.rs`, 7 in `tests/print.rs`, 5 in `tests/layout.rs`, 1 in `src/engine.rs`, 1 in `src/tui.rs` |
| LaTeX comparison scripts | 2 |
| Document edit operations | 12 |
| Section types with a form | 7, of which 6 can be added from the sidebar |
| Resume templates | 2: one-page SDE and full CV |
| AI prompts | 9, in 3 groups |
| LaTeX compilers supported | 3 |
| Themes | 4: System, Light, Dark and Pepe |
| Undo history in the window | 300 steps |
| Backups per file | 30 by default; 10 or 100 can be chosen |
| Release downloads | 4: 1 for Windows and 3 for Linux, all 64-bit x86 |

The repository contains no recorded benchmark results, so no performance figures are given. The window shows the time of each preview while it runs.

## Setup and usage

### Install

Download the file for your system from the [latest release](https://github.com/D3athSkulll/PepeResume/releases/latest).

| System | File |
|---|---|
| Windows | `PepeResume-Setup-1.1.0.exe` |
| Ubuntu 22.04 or newer, Debian 12 or newer | `pepe-resume_1.1.0_amd64.deb`, then `sudo apt install ./pepe-resume_1.1.0_amd64.deb` |
| Arch, Manjaro | `pepe-resume-1.1.0-1-x86_64.pkg.tar.zst`, then `sudo pacman -U pepe-resume-1.1.0-1-x86_64.pkg.tar.zst` |
| Other Linux | `pepe-resume-1.1.0-linux-x86_64.tar.gz`. Unpack it, then run `./install.sh` in the unpacked folder |

The Windows installer is not signed, so Windows may show an "unknown publisher" warning. Linux needs a desktop with Vulkan or OpenGL, on X11 or Wayland.

### Use

Open the program and choose the folder that holds your `.typ` resumes, or start from a template. The terminal version needs an existing resume:

```
pepe-resume-tui <folder or file.typ>
```

In the window, `Ctrl+S` saves, `Ctrl+Z` undoes, `Ctrl+K` adds a link and `Ctrl+E` switches Code mode. In the terminal, `?` shows all keys.

### Build

Needs Rust; the Linux build environment uses 1.98.0. On Windows, `windres` adds the program icon, and the build continues without it. Linux build packages are listed in `packaging/build.Dockerfile`. A LaTeX installation is needed only for the LaTeX preview.

Build the window from inside `gpui/`, because its build settings are read from there:

```
cd gpui
cargo build --release
```

The program is written to `gpui/target/release/`. Build the terminal version from the main folder; it is written to `target/release/`:

```
cargo build --release
```

### Test

```
cargo test
```

Five of the 15 tests return without checking anything unless a folder or file of resumes is given. `RESUMES=<folder>` turns on four of them, and `RESUME=<file.typ>` turns on the engine test. The terminal test also expects the author's own files (`Shivam_SDE.typ`, `Shivam_CV.typ` and `Elbert_CV_Template.typ`) in that folder, so skip it when using your own:

```
RESUMES=<folder> cargo test -- --skip edits_and_saves_from_the_keyboard                 # Linux, Git Bash
$env:RESUMES = "<folder>"; cargo test -- --skip edits_and_saves_from_the_keyboard       # PowerShell
```

The LaTeX checks and installer steps are described in [ARCHITECTURE.md](ARCHITECTURE.md). For the Windows installer, first copy `gpui/target/release/pepe-resume.exe` into `target/release/`, because the installer script expects both programs there.

## Status

- **Version:** 1.1.0, released in December 2026.
- **First commit:** December 2026. **Latest commit:** December 2026.
- **Contributors:** Shivam Deolankar is the only author in the git history.
- **Live link:** none, as this is a desktop program. Downloads are on the [releases page](https://github.com/D3athSkulll/PepeResume/releases/latest).
- **Automation:** no CI is set up. Tests and installers are run by hand.

## Credits

Pepe the Frog was created by Matt Furie and is © Matt Furie. PepeResume is a fan project and is not affiliated with him. See [CREDITS.md](CREDITS.md) for this and for the software and fonts used.

The repository has no license file for the PepeResume code.
