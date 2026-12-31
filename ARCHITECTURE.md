# Architecture

## Rules

- One program file that opens with a double click, on Windows and Linux. No terminal, browser or web view.
- The `.typ` file is the source of truth. An edit changes only the text it touches, and comments and hand formatting survive.
- Switching code style or link style must not move the printed lines.
- The LaTeX must look like the Typst PDF, colours included, when pasted into Overleaf unchanged.
- Nothing is overwritten without a backup.

## Architecture

```
 .typ text ──► doc.rs ──► sections, entries, look ──► gpui/src/form.rs (forms, drag and drop)
     ▲            │                                        │
     └── new text ◄── doc::apply(edit) ◄───────────────────┘
     │
     ├──► engine.rs  ──► page pictures + text positions ──► gpui/src/main.rs (preview, click to edit)
     └──► latex.rs   ──► .tex ──► pdfLaTeX ──► PDF ──► shown by the same engine
```

| File | What it does |
|---|---|
| `gpui/src/main.rs` | The window: toolbar, sections, page preview, themes, undo, and the background threads. |
| `gpui/src/form.rs`, `code.rs`, `tree.rs`, `dialogs.rs` | Forms; code colours and completion; the file tree; settings, prompts and other dialogs. |
| `gpui/src/layout.rs` | The Layout panel, My details, and the highlights or summary buttons. |
| `src/layout.rs` | The layout settings. Each one is a number already in the `.typ` file, found and rewritten in place. |
| `src/hub.rs` | The central file: shared layout, details from every resume, and changing one detail in many resumes. |
| `src/syntax.rs` | Colours and completion for Typst and LaTeX code. |
| `src/typ.rs` | Small Typst scanner. Every value keeps its position in the source, so edits can be spliced in. |
| `src/doc.rs` | The document model: opens both code styles, applies edits, switches style, switches links between labels and icons, and handles links inside text. |
| `src/latex.rs` | Writes the LaTeX version. Sizes and gaps are read from the Typst helpers and printed as named lengths. |
| `src/engine.rs` | The Typst compiler, built in. Makes the preview and the PDF, and draws existing PDFs. |
| `src/save.rs` | Saving the source, PDF and LaTeX together. Used by both programs. |
| `src/files.rs` | Lists, reads and saves files, keeps backups, runs LaTeX, and checks installed packages. |
| `src/prompts.rs`, `assets/prompts/` | The AI prompts. |
| `src/pagemap.rs` | Finds sections and clicked words on the page. |
| `src/import.rs` | Resumes as JSON, in and out. |
| `src/tui.rs` | The terminal version (`pepe-resume-tui`), built with Ratatui on the same document code. |
| `packaging/` | Installers for Windows (NSIS), Debian/Ubuntu, Arch, and other Linux systems. |
| `tests/` | `core.rs`: edits change only their target. `print.rs`: what is printed, imported and saved. `layout.rs`: the layout settings and the central file. |
| `assets/latex/template.tex` | The LaTeX preamble. `@name@` marks a value filled in by `latex.rs`. |
| `assets/link-style.typ` | The helper added to a resume when its link style is switched. |

### The two code styles

- **Data + renderer** (`assets/templates/sde.typ`): all content in `#let resume_data = (…)`, printed by `#let render(data) = {…}`.
- **Inline**: direct `#section(title: "…")[…]` calls. Marker comments such as `// — Projects — {"key":"projects"}` keep what is needed to switch back.

### The central file

`pepe-resume.json` sits beside the resumes, in the open folder or in a project folder of its own.

- `layout.shared` holds the values set while a resume follows the shared layout. Saving writes them into the other followers. `layout.own` lists the resumes with their own layout. Resumes in other folders never follow it.
- `details` holds name, contacts, education, jobs, projects and so on, collected from the resumes. Saving a resume adds what is new. Editing **My details** offers the change to each resume that still has the old text.

The `.typ` files stay complete on their own. Deleting the central file loses only the shared layout and the collected details.

### Files the program writes

| Where | What |
|---|---|
| Beside the resume | `Name.pdf` and `latex/Name.tex` on each save (both can be turned off) |
| `pepe-resume.json` | The central file |
| `.pepe-resume/backups/` | The previous versions of every file it replaced (30 unless changed in Settings) |
| `%LOCALAPPDATA%\PepeResume` or `~/.local/share/pepe-resume` | Settings and LaTeX build files |

### Project bullet style

Measured from the two main resumes and used in the AI prompts: 105 to 125 characters, past-tense verb first, 2 or 3 bold phrases, a full stop at the end, and 3 bullets per project (5 for the main one).

## Packages

- **Typst 0.15.1**, built in, with `fontawesome:0.6.0` and its fonts. The resumes use the fonts Libertinus Serif and DejaVu Sans Mono.
- **LaTeX** (only for the LaTeX preview): geometry, iftex, xcolor, libertinus-type1, DejaVuSansMono, microtype, hyperref, and fontawesome7 when icons are used. MiKTeX or TeX Live must be installed.
- **Rust**: typst, typst-render, typst-pdf, typst-layout, typst-kit, typst-ide, comemo, gpui-kit (window), ratatui (terminal), rfd (folder picker), fancy-regex, serde_json, chrono.

The **Packages** button in the program lists what is installed on the current computer.

## Build and test

```
cd gpui && cargo build --release                       # gpui/target/release/pepe-resume(.exe)
RESUMES=<folder with the .typ files> cargo test        # edits, printing, import and saving
cargo build --example tex                              # needed by the two LaTeX checks
ENGINE=pdflatex node test/latex.mjs <outdir> <a.typ>   # word positions, LaTeX against Typst
node test/colour.mjs <outdir> <a>                      # ink colours, LaTeX against Typst
cargo run --example knob -- <a.typ> [<out.typ> key=value]   # list or change layout settings
```

Installers, after a release build. For Linux, build in the container described by `packaging/build.Dockerfile`, so the program also runs on older systems:

```
makensis packaging/windows.nsi                              # dist/PepeResume-Setup-1.1.0.exe
node packaging/linux.mjs <folder with the Linux programs> dist   # .deb, .pkg.tar.zst and .tar.gz
```

On Linux, running needs a desktop with Vulkan or OpenGL, on X11 or Wayland.
