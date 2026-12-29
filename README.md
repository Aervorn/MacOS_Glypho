<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="Design/Glypho-icon-dark.svg" />
    <img src="Design/Glypho-icon.svg" width="128" alt="Glypho icon" />
  </picture>
</p>

<h1 align="center">Glypho</h1>

<p align="center">
  <a href="https://github.com/Aervorn/MacOS_Glypho/releases/latest"><img src="https://img.shields.io/github/v/release/Aervorn/MacOS_Glypho?label=version&color=2DD4BF" alt="Latest version" /></a>
  <img src="https://img.shields.io/badge/macOS-14%2B-0F1B2D?logo=apple&logoColor=white" alt="macOS 14+" />
  <img src="https://img.shields.io/badge/Apple%20Silicon%20%26%20Intel-universal-2563EB" alt="Universal app" />
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-14B8A6" alt="MIT License" /></a>
</p>

<p align="center">
  🇬🇧 English · <a href="README.fr.md">🇫🇷 Français</a>
</p>

---

Glypho is an icon manager for macOS.

Drop your SVG, PNG, ICO or ICNS files into it, sort them with tags, find any of them in a second, preview them on a light, dark or transparent background, and export them in the format you need — PNG at any size, multi-size ICO for Windows, ICNS for macOS. Your library is a plain folder you choose: the icon files stay readable in the Finder, and the library can live on iCloud Drive to follow you from Mac to Mac.

Glypho is a [Tauri](https://tauri.app) app (Rust core, React interface), available in English and French, with a light, dark or system appearance.

> [!NOTE]
> **Built with the help of AI.** Glypho is a personal project I built with [Claude](https://claude.ai), Anthropic's AI assistant: my skills alone wouldn't have been enough to code it entirely by myself. I decided what the app should do, made the design choices and test every version; Claude wrote a large part of the code. Just being upfront about it.

## 📸 Screenshots

<p align="center">
  <img src="docs/home_grid_en.png" width="800" alt="Glypho main window" />
</p>

| | |
|:---:|:---:|
| <img src="docs/preview_en.png" width="400" alt="Quick Look" /> | <img src="docs/quick_search_en.png" width="400" alt="Quick search panel" /> |
| <img src="docs/export_en.png" width="400" alt="Export dialog" /> | <img src="docs/online_search_en.png" width="400" alt="Online search" /> |
| <img src="docs/statistics_en.png" width="400" alt="Collection statistics" /> |  |

## ✨ Features

### 📥 Import

- **Drag and drop** files — or whole folders, subfolders included — onto the window, or use **Import** (⌘O).
- Formats: **SVG**, **PNG**, **ICO**, **ICNS**, **JPEG**, **GIF**, **WebP**, **BMP** and **TIFF**. The format is recognized from the file's content, not only from its extension.
- **Search online** (⌥⌘O, or the globe in the header) and import several results at once, with their author, license and source page:
  - **[macOSicons](https://macosicons.com)**: macOS-style app icons, as ICNS (free personal key required, 50 searches a month);
  - **[selfh.st/icons](https://selfh.st/icons/)** and **[Dashboard Icons](https://github.com/homarr-labs/dashboard-icons)**: logos of services and self-hosted software, with their light and dark variants;
  - **[Iconify](https://iconify.design)**: 200,000+ open-source SVG icons, in the color of your choice.
- **From a web address** (⇧⌘O): one address per line; each one is kept as the icon's source.
- **Favicons** (File › Download Favicons…, or the link button in the header): type one or several sites, one per line (`github.com`, `https://www.apple.com`…). Glypho finds each site's icon in its home page — SVG first, then the largest size — and keeps the site as the icon's source.
- **Paste** (⌘V) files copied in the Finder, an image, SVG code or an address.
- **Progress bar**: imports, favicon downloads and size optimizations show their progress and can be **cancelled**; what is already done is kept.
- **Duplicates are skipped**: a file whose content is already in the library is not imported twice, whatever its name.
- **Near-duplicates**: after an import (or with the toolbar button, or File › Find Duplicates), Glypho spots icons with the same drawing — another size or format — and offers to **merge** them (two icons are grouped only if they really look alike, never by chaining): the one you keep receives the tags, favorite and information of the others, which go to the Trash. “Not duplicates” is remembered.
- **SVG information**: the title, description, author, license and source written in the file fill in the empty fields; the title also names a file with a generic name (`icon.svg`…).
- Importing while a tag is selected gives the new icons that tag straight away.

### 🗂️ Organize with tags

- **Tags** appear as folders in the sidebar, each with its own color and, if you like, a **symbol**: an emoji, a Lucide icon or an icon from your own library. An icon can have **as many tags as you like**, so it can sit in several folders at once.
- **Drag icons onto a tag** (or onto Favorites) in the sidebar, or use the inspector and the right-click menu.
- **Reorder tags** by dragging them in the sidebar, and drop a tag onto another to build **sub-categories** (or right-click › New Sub-tag). A tag also shows the icons of its sub-tags.
- The **Tags** and **Formats** sections can be collapsed, as can any tag with sub-tags, and the sidebar can be hidden (⌃⌘S).
- **Rename** an icon (↩ or right-click): several icons can share the same name (“VS Code”, “VS Code”…), since the files themselves have random names.
- **Select with a frame**: click and drag on the background of the grid to draw a selection frame (⇧ or ⌘ to add to the selection).
- **Favorites**, **Recently added** (7 days), **Untagged**, and one entry per **format** (SVG, PNG, ICO, ICNS, other images).
- **Delete** moves the files to the **Trash**: you can always get them back from the Finder.

### 🔎 Search

- Instant search (⌘F) in the name, tags, author, license, source, notes, format and dimensions (`512x512`).
- Case and accents are ignored; several words narrow the results down.
- Sort by date added, name, format or dimensions, ascending or descending.

### 🧠 Smart collections

Type a search, then click the **bookmark** in the header (or File › Save Search as Smart Collection…): it stays in the sidebar and **keeps itself up to date**. The collection also remembers the view you started from (a tag, favorites, a format…). Right-click to edit or delete it; your icons are not affected.

### ⚡ Quick search

**⌥⇧Space**, from any app, opens a Spotlight-like search panel without bringing Glypho to the front.

- **Drag** an icon to Figma, Xcode or the Finder, in its original format or as SVG, PNG (pick a size), ICO or ICNS (Tab switches format).
- **↩** copies the icon, **⌘↩** shows it in Glypho, **Esc** closes the panel.
- Change the shortcut (or turn the feature off) in Settings.

> [!NOTE]
> The destination always gets a copy: the file in your library is neither moved nor modified. While quick search is on, closing the window keeps Glypho running; ⌘Q quits it.

### 🖱️ Drag to other apps

**Drag one or several icons out of the window**, to the Finder, Figma, Xcode… The destination receives copies in their original format; your library does not change.

### 👁️ Preview

- Adjustable **thumbnail grid** (slider, ⌘+ / ⌘−). SVG files stay sharp at every size; small bitmap icons are shown with crisp pixels instead of being blurred.
- **Inspector** with a large preview on a **checkerboard**, **light** or **dark** background — handy for checking an icon on both appearances.
- **Quick Look** (Space or double-click): a large preview plus the icon at 16, 32, 64 and 128 px; ← → move to the neighbouring icons.
- For ICO and ICNS files, the inspector lists every size the file contains.

### 📊 Statistics

**Statistics**, at the bottom of the sidebar: number of icons, total and average size, breakdown by format, share of vector files, organization (tags, author, license), most used tags and largest files.

### 🏷️ Metadata

Each icon keeps its **author**, **license** (with common suggestions: MIT, Apache-2.0, CC0, CC BY…), **source** address (opens in your browser), **creation date** and free **notes**, along with the file information: format, dimensions, sizes contained, file size and date added. Everything is searchable. Select several icons to edit these properties **all at once** — a field you change applies to every selected icon, the others stay as they are.

### 🗜️ Optimize size

Some icons weigh several megabytes for no reason. **File › Optimize Size…** (or the button in the header, or right-click) shrinks oversized images (512, 1024 or 2048 px at most), recompresses PNGs and cleans up SVGs (comments, metadata). A file is replaced only if it becomes at least 5 % lighter, and the original goes to the **Trash**. With nothing selected, the whole library is optimized. GIF, ICO and ICNS files are left untouched.

### 🔄 Convert and export

Select one or more icons, then **Export** (⌘E) and pick the formats:

| Format | What you get |
|---|---|
| **SVG** | The original file for SVG icons. For bitmap icons, an SVG that embeds the image, or a tracing of it if it is monochrome and you ask for it |
| **PNG** | Any of 16, 24, 32, 48, 64, 128, 256, 512, 1024 px, or the original size |
| **ICO** | One Windows icon with every size from 16 to 256 px |
| **ICNS** | One macOS icon with every size from 16 to 1024 px, Retina included |

SVG icons are rendered directly at each size (sharp, never upscaled from a small bitmap). Non-square images are centered on a transparent square. Existing files are **never overwritten**: a number is added to the name.

> [!IMPORTANT]
> Exported as SVG, a bitmap image (PNG, ICO…) is **embedded** inside the SVG file. The **Vectorize monochrome images** option traces single-colour pictograms into real paths; the result is an approximation, and multi-colour images stay embedded. Use the original SVG whenever you have one.

**Export as Pack** (⇧⌘E, or right-click icons or a tag) creates a ready-to-use folder with, as you choose:

- an **SVG sprite** (one `<symbol>` per icon, single-color icons in `currentColor`);
- an **Xcode asset catalog** (`.xcassets`), as vector SVG or PNG @1x/@2x/@3x;
- **React components** (TypeScript with `currentColor` or original colors, or JavaScript), with an `index`.

**Copy** (⌘C) puts the selected icons on the clipboard as files, PNG and SVG at once: paste them into the Finder, Figma, Keynote… You can also copy just the **SVG code** (right-click › Copy SVG code), or show the file in the Finder.

### 🎨 Appearance and languages

- **System** (follows macOS, including when it switches during the day), **Light** or **Dark** appearance, with a sun / moon button in the header to switch quickly, seven color themes (macOS accent color by default) and a choice of interface font.
- Interface in **English** and **French**, including the menu bar and the release notes of updates.
- **⌘,** opens the settings; the window remembers its size and position.

## 📁 Your library

When you first open Glypho, it asks for the folder that will hold your library. Pick an empty folder to start a new one, or a folder that already contains a Glypho library. If the folder already has an `Icons` subfolder with other images, Glypho asks for confirmation before adding them and renaming their files.

```
My icons/
├── Icons/              ← your icon files (random names, like 3f9c0a1b52d4.svg)
│   ├── 3f9c0a1b52d4.svg
│   ├── a81e07c4d9b6.png
│   └── …
└── .glypho/            ← Glypho's information (hidden)
    ├── library.json
    ├── tags.json
    └── icons/<id>.json ← tags and metadata, one small file per icon
```

> [!NOTE]
> Files have **random names** so that several icons can share the same name. The name you see in Glypho is stored in each icon's information file. Libraries created by an earlier version are converted automatically when opened.

> [!TIP]
> **Put the library on iCloud Drive** to use it on several Macs. Each icon has its own information file, so two Macs editing different icons never touch the same file. Changes made on another Mac (tags, names, information) are picked up when you come back to Glypho.

Files you add to or remove from the `Icons` folder in the Finder are picked up when you switch back to Glypho. You can change the library folder at any time (File › Change Library Folder…, or Settings › Library).

## 🧩 Compatibility

**macOS 14 (Sonoma) or later**, on Apple Silicon and Intel Macs. On macOS 26, the app icon follows the light and dark appearance of the Dock.

## 🔒 Privacy

Glypho collects nothing and sends nothing about you: no account, no analytics, no tracking. The only network requests are the check for a new version on GitHub (which you can turn off in Settings › Updates) and the ones you trigger: online search (sent to the service you pick), import from an address and favicon downloads. Your icons stay in the folder you chose; Glypho's own settings are in `~/Library/Application Support/io.github.aervorn.glypho/` and its thumbnail cache in `~/Library/Caches/io.github.aervorn.glypho/`.

## 📥 Installation

1. Download `Glypho-x.y.z.dmg` from the [latest release](https://github.com/Aervorn/MacOS_Glypho/releases/latest).
2. Open it and drag **Glypho** onto the **Applications** folder.
3. Launch Glypho from your Applications folder.

> [!WARNING]
> **Glypho isn't notarized by Apple.** It's signed with the author's own certificate, not with a paid Apple Developer account, so macOS blocks it the first time it's opened. This is expected; you only need to allow it once:
>
> 1. Open Glypho: macOS says it can't verify it. Click **Done**.
> 2. Open **System Settings › Privacy & Security** and scroll down to the **Security** section.
> 3. Next to the message about Glypho, click **Open Anyway**, then confirm with your password.
>
> On macOS 14 (Sonoma) you can instead Control-click the app and choose **Open**.
>
> If you prefer the Terminal: `xattr -dr com.apple.quarantine /Applications/Glypho.app`
>
> You can check that the download is genuine by comparing its SHA-256 checksum (`shasum -a 256 Glypho-x.y.z.dmg`) with the one given in the release notes.

## 🔄 Updating

Glypho checks for a new version each time it opens, then every 24 hours. No window opens by itself: the **Updates** row at the bottom of the sidebar shows a dot and the new version number. Click it to read what's new **in the language you chose**, then **Install and restart**.

To check yourself, click that row, use the Glypho menu › **Check for Updates…**, or **Check now** in Settings › Updates, where you can also turn off the automatic check.

> [!NOTE]
> Nothing is installed without your consent. Updates are signed, and Glypho refuses any file that wasn't signed by the author.

## ⌨️ Keyboard shortcuts

| Shortcut | Action |
|---|---|
| ⌘O | Import icons |
| ⌥⌘O | Search icons online |
| ⇧⌘O | Import from a web address |
| ⌘C / ⌘V | Copy the selected icons / paste icons |
| ⌘E | Export the selection |
| ⇧⌘E | Export as pack |
| ⌘F | Search |
| ⌥⇧Space | Quick search, from any app (customizable) |
| ⌘A | Select all |
| ⇧⌘N | New tag |
| ⌘+ / ⌘− | Larger / smaller thumbnails |
| ⌃⌘S | Show or hide the sidebar |
| ⌘, | Settings |
| Space | Quick Look |
| ↩ | Rename |
| ⌫ | Move to Trash |
| ← → ↑ ↓ | Move in the grid (⇧ to extend the selection) |
| ⌘-click / ⇧-click | Add to the selection / select a range |

## 📝 Changelog

### 0.4.1
- Fix: in the online search, clicking **Change key** then **Cancel** erased the macOSicons key. It is now kept until you save another one.
- New: a **Delete key** link removes the macOSicons key from Glypho, after a confirmation.

### 0.4.0
- **Updates**: Glypho now checks each time it opens, then every 24 hours, even after the Mac has been asleep. Your previous choice about automatic checks is kept.
- **Updates**: the sidebar row shows the progress of the download, and Settings show the date of the last check.
- Improvement: **Check for Updates…** is now right below **About Glypho** in the menu.
- **Security**: the interface can only load its own code, and only talks to the app itself. Online icon previews still come straight from their sites.

### 0.3.1
- New: in Settings, **Appearance** and **Language** are picked in one click. The first choice is called **System** in both: it follows macOS (French, otherwise English for the language).
- New: choosing a library folder that already contains images in `Icons` asks for **confirmation**, because their files would be renamed.
- Fix with iCloud Drive: tags, names and information changed on another Mac could be overwritten. They are now picked up when you come back to Glypho and before every change.
- Fix: the right-click menu and dragging also acted on icons selected in another view, which you couldn't see; they could end up in the Trash with the others.
- Fix: a field edited in the inspector was lost when you clicked straight on another icon.
- Fix: **Optimize Size** no longer touches animated PNG and WebP files (they lost their animation) and keeps the color profile of images.
- Fix: some light and dark variants from **Dashboard Icons** could not be imported.
- Fix: icons copied with ⌘C and pasted in the Finder carry their own name instead of a random one.
- Fix: text in SVGs disappeared from pack exports, and photos taken in portrait were shown lying down.
- Fix: Glypho could freeze when you came back to its window during an import, and the progress bar could stay on screen after the end.
- Improvement: update error messages are translated, tag symbols have a name in French, and the windows provided by macOS follow the language of the Mac.
- Limitation: some errors keep a technical detail in English in parentheses.

### 0.3.0
- A **shared look** with my other apps (Navloom, Nuvora, Flux, Vestora): same buttons, windows, About box, menus and colors.
- **Settings** and the **sidebar footer** follow the same layout as the other apps.
- **Updates**: the sidebar row shows a dot when a new version exists, and **update notes** show in the language of the app.

### 0.2.1
- Fixed the loss of tags and information with iCloud Drive: when an icon's file had not arrived yet, its tags, name and information were erased.
- An icon deleted in the Finder and then put back gets its tags and information again.

### 0.2.0
- Download the favicons of one or several websites (File › Download Favicons…, or the new header button).
- New **Optimize Size** function (menu, header button and right-click): shrinks oversized images, recompresses PNGs and cleans up SVGs; originals go to the Trash.
- Progress bar with a Cancel button for imports, favicon downloads and optimization (importing a folder of 250 icons no longer looks like a crash).
- Library files now have random names, so several icons can share the same name; the file name is no longer shown in the inspector. Existing libraries are converted when opened.
- Fixed the near-duplicate search, which could group unrelated icons together: a finer fingerprint and strict grouping.
- Fixed the white frame around some icons: better detection of icons that have their own background, and a discreet neutral gray plate instead of a near-white one.
- Select icons by dragging a frame on the grid.
- Edit author, license, source, creation date and notes of several icons at once.

### 0.1.0
- First version: a library in a folder of your choice (iCloud Drive welcome), import by drag and drop of files and folders (SVG, PNG, ICO, ICNS, JPEG, GIF, WebP, BMP, TIFF) with duplicate detection, multiple tags shown as sidebar folders (reorderable, with sub-tags), collection statistics, instant search, quick search panel with a global shortcut and drag to Figma, Xcode or the Finder (from the grid too), smart collections (saved searches), reading of the information embedded in SVGs, optional vectorization of monochrome images, preview on checkerboard / light / dark backgrounds and Quick Look, metadata (author, license, source, date, notes), export to SVG, PNG (16 to 1024 px), ICO and ICNS, English and French, light / dark / automatic appearance, signed automatic updates.

## 🛠️ Building from source

Requirements: macOS 14 or later, [Rust](https://rustup.rs) (stable), Node.js and [pnpm](https://pnpm.io), and Xcode 26 to compile the light / dark Dock icon (with an older Xcode, remove `icons/AppIcon.icon` from `bundle.icon` in `src-tauri/tauri.conf.json`).

```bash
git clone https://github.com/Aervorn/MacOS_Glypho.git
cd MacOS_Glypho
pnpm install
pnpm tauri dev      # runs the app in development
```

`cargo test -p glypho-core` runs the tests of the Rust core, `pnpm test` the interface tests, and `pnpm check:i18n` checks that both languages have the same texts and that every error is translated, `pnpm lint:css` that the styles use the shared `aervorn-ui` variables. `pnpm tauri build` builds the app; no Apple developer account or certificate is needed.

```
crates/glypho-core/  Rust core without Tauri: library, formats, conversion and export
src-tauri/           Tauri shell: commands, menus, thumbnails, updater, bundle
src/                 React interface (components, locales fr / en)
Design/              app icon (make_icon.py, Icon Composer layers) and DMG background
scripts/             make-dmg.sh (release), make-test-dmg.sh, setup-updater-key.sh, check-i18n.mjs
```

To build a DMG like the published ones, `scripts/make-dmg.sh` builds the universal app, checks its signature, and creates the disk image and `latest.json` (Tauri updates). It needs [create-dmg](https://github.com/create-dmg/create-dmg), a signing certificate whose name is set at the top of the script, and the Tauri update key (its public key is in `src-tauri/tauri.conf.json`; to sign with your own key, run `scripts/setup-updater-key.sh` with `TAURI_SIGNING_PRIVATE_KEY_PATH` set).

## 🤝 Contributing & issues

Bug reports, ideas and pull requests are welcome!

- **An icon that doesn't import or export properly?** [Open an issue](https://github.com/Aervorn/MacOS_Glypho/issues/new) with the file (if you can share it), your macOS version, what you expected and what happened.
- **An idea?** Open an issue to discuss it first.
- **A pull request?** Keep it focused on one change. The interface texts are in `src/locales/fr.json` and `src/locales/en.json`: any new text must exist in both.

## ⚠️ Disclaimer

Glypho is provided **“as is”, without any warranty**. The author can't be held responsible for any data loss or other damage. Use it at your own risk.

Icons you import keep their own licenses: check that you're allowed to use and redistribute them. Brand logos remain the property of their owners.

## 📄 License

Glypho is released under the [MIT License](LICENSE). It relies on [resvg](https://github.com/linebender/resvg) for SVG rendering and [image-rs](https://github.com/image-rs/image), [ico](https://github.com/mdsteele/rust-ico) and [icns](https://github.com/mdsteele/rust-icns) for bitmap formats, and [visioncortex](https://github.com/visioncortex/visioncortex) for vectorization.
