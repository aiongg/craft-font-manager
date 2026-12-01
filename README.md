<img src="assets/icon.png" alt="FontCraft icon" width="128" align="right">

# FontCraft

A free font manager for **Windows, macOS and Linux**. Keep the fonts you own in your own folders,
preview them, sort them into collections, and switch them on only when you need them. Active fonts show up
in Word, Photoshop, Affinity and every other app, so you don't have to install your whole font collection
on the system.

Every feature is included for everyone. There's no account, no subscription and no ads.

![FontCraft library](docs/screenshots/library.png)

## Download

Get the newest version from the **[Releases page](../../releases/latest)**:

| Your computer | File |
|---|---|
| Windows 10 / 11 | `FontCraft-Windows-x64.exe` (or the `.zip`) |
| Mac with Apple chip (M1 and newer) | `FontCraft-macOS-AppleSilicon.zip` |
| Mac with Intel chip | `FontCraft-macOS-Intel.zip` |
| Linux | `FontCraft-Linux-x64.tar.gz` |

* **Mac:** unzip the file and move FontCraft to Applications. The first time, right-click it and choose *Open*.
* **Windows:** if SmartScreen warns about an unknown app, click *More info* › *Run anyway*.
* **Linux:** unpack the file and run `./install.sh` to add FontCraft to your app menu.

FontCraft tells you when a newer version is out. You can turn this off in Settings.

FontCraft doesn't include any font files. It shows the fonts already on your computer, the folders you add,
and the free fonts you choose to download from Google Fonts, Fontshare or Font Squirrel.

## What it can do

### Your library, switched on and off with one click
Add any folders with fonts; sub-folders appear as a tree. FontCraft watches them, so fonts you copy in show up
within seconds and deleted ones disappear. Click the dot next to a font, folder, collection or tag to activate it.
A filled dot means the font can be used in every app.

### Network folders
Add a shared folder from a server, a NAS or another computer (*Add › Add network folder…*): `\\server\fonts`, a
mapped drive, or `smb://server/fonts` on macOS and Linux. Its fonts are switched on like any others. When the
network is away, FontCraft remembers which of them were active and switches them on again when it's back.

### Deleting fonts
Right-click a font › *Delete…* (or select several and press Delete). FontCraft always asks first:

* **Online fonts** are deactivated and their local copy is deleted; activating them again downloads them again.
* **Fonts in your folders** are deleted for good (not to the Recycle Bin or Trash), so FontCraft asks if you're sure.
* **System fonts** can be **moved** into one of your FontCraft folders instead of being deleted. Fonts the system
  needs itself are marked and left out by default, and FontCraft explains the risks on Windows, macOS and Linux.
  Your system asks for administrator permission where needed.

### Every script
Each font is previewed in a script it can really show: a font without Latin letters shows a sentence in Greek,
Cyrillic, Armenian, Georgian, Devanagari, Thai, Chinese, Japanese, Korean… or, for historic and special scripts
(hieroglyphs, runes, cuneiform, constructed scripts), about 40 of its own glyphs. A font made for a script
("Noto Sans Armenian", "Noto Sans Runic") shows that script. The **script menu** above the list shows only the fonts
that have a chosen script, each previewed in it – also in Google Fonts.

![Fonts for Armenian, Devanagari and Egyptian hieroglyphs, each in its own script](docs/screenshots/scripts.png)

### Right-to-left scripts
Arabic, Hebrew, Persian, Urdu and other right-to-left scripts are written from right to left with properly joined
letters – also your own text from the preview field, and in printed PDFs. Fonts with Latin letters show your sample
text like any other font; the **RTL** switch above the list shows every font's right-to-left script first, with
everything set from the right. Fonts without Latin letters always show their own script.

![The RTL switch: Arabic fonts in their script, Latin fonts aligned right](docs/screenshots/rtl.png)

### Search finds collections, tags and folders too
While you type, the best matching collections, tags and folders appear above the fonts – one click opens them.

![Searching "hand" finds the #handwritten tag and its fonts](docs/screenshots/search.png)

### Print a font: one-page specimen and glyph overview
The **Print** tab of a font makes one A4 page: the name large, a waterfall from 6 to 72 pt (every size exactly that
size), the characters, running text and your sample text. Choose what goes on it, then print or save a PDF. The
Glyphs tab prints every glyph of a style at 12 pt (or the size you choose) with its code, on as many pages as needed.

![The Print tab](docs/screenshots/print-sheet.png)

<img src="docs/screenshots/specimen.png" alt="A printed specimen page" width="420">

### Smart filters and printing collections
Save searches as smart filters ("Languages contains Arabic", "Category is Sans Serif", "Activation is Activated"…).
Right-click a collection, tag or smart filter and choose **Print…** for a PDF of all its fonts with your preview
text, size and colours – print it from your PDF app or save it.

### Collections and tags
Drag fonts onto a collection or tag in the sidebar. Collections can be exported to a folder, printed as a specimen
and exported as CSS. FontCraft also adds tags by itself (serif, sans, script, mono, heavy, condensed, high-contrast…).

![Collections](docs/screenshots/collections.png)

### Google Fonts
Browse about 1,900 free families with live previews and filter them by category. Click the dot to download and
activate a family.

![Google Fonts](docs/screenshots/google-fonts.png)

### Fontshare, Font Squirrel and STIX
Three more free sources sit next to Google under *Providers*:

* **Fontshare** – about 100 high-quality families from the Indian Type Foundry, free for personal and commercial
  use. Live previews, filters and one-click download and activation, just like Google Fonts.
* **Font Squirrel** – about 1,000 hand-picked families that are free for commercial use. Font Squirrel only hands
  its files to a web browser, so clicking the dot opens the download in your browser; FontCraft notices the file in
  your Downloads folder, adds the family and activates it. Previews appear once a family is in your library.
* **STIX** – STIX Two, the open fonts for science and mathematics: STIX Two Text in eight styles and STIX Two Math,
  downloaded straight from the STIX project (SIL Open Font License).

![Fontshare](docs/screenshots/fontshare.png)

Adobe Fonts is not included: its fonts can only be switched on through Adobe's own Creative Cloud app.

### Super search
Find fonts by how they look: contrast, proportion, x-height and weight, measured from the letters themselves.

![Super search](docs/screenshots/super-search.png)

### Font finder: which font is in this picture?
Drop, open or paste (Ctrl+V) a picture with text: a screenshot, a photo of a poster, a logo. FontCraft finds the
letters, reads them, and compares their shapes with **every font in your library, on your computer and on Google
Fonts**, closest first. Activate a match with one click, or get a Google family straight into your library.

* Drag a box around the text you care about; click a letter to leave it out.
* Fix misread letters by typing the text you see. Joined-up script works best this way, because whole words are then compared.
* Everything happens on your computer and the picture is never uploaded. For Google Fonts, FontCraft fetches just the
  letters of each family once (a few KB each), then it works offline.
* You can also open a picture with FontCraft ("Open with…"), or start it with `--finder`.

![Font finder](docs/screenshots/font-finder.png)

### Every glyph
See every character, grouped by Unicode block, with search. Double-click a glyph to copy it. A right-click
copies its code or HTML entity.

![Glyphs](docs/screenshots/glyphs.png)

### Playground
Try a font on a sample page, with a second font for the body text. Tune sizes, line height and width, then copy
the CSS or save it together with the font files.

![Playground](docs/screenshots/playground.png)

### Tile view, alignment, waterfall and themes
A list or a tile view (tiles of equal size that fill the window's width), six ways to align the preview text
(left, centre, right and three kinds of justified), a waterfall of sizes, a type tester, sliders for variable fonts, and six colour themes
(Classic, Dark, Sand, Light, Midnight, Sepia).

![Grid view in the light theme](docs/screenshots/grid-light.png)

### Clean Application Font Caches
When a font is missing from a program's font menu, shows up twice or looks wrong: clear the font caches of Adobe
apps, Microsoft Office, QuarkXPress, Affinity and the Craft apps from the FontCraft menu. Only caches are deleted –
never fonts or documents.

![Clean Application Font Caches](docs/screenshots/cache-cleaner.png)

### And also
* **Auto-activation:** drop a Photoshop, Illustrator, InDesign, PDF, SVG, Word or PowerPoint file onto the window,
  or watch project folders. The fonts the document uses are switched on, and missing ones can come from Google Fonts.
* **Sync:** keep collections, tags and favorites (and the fonts in your collections) in step across computers
  through Dropbox, Google Drive, OneDrive or iCloud Drive.
* **Web fonts:** .woff2 and .woff files are previewed and switched on like any other font (FontCraft installs the
  unpacked .otf/.ttf for you).
* **Search:** type several words to match names, styles, designers, foundries and tags. The × clears the search.
  Matching collections, tags and folders show up above the fonts.
* **Print sheet:** the Print tab of a font makes a one-page specimen – a waterfall at exact sizes, the characters,
  running text and your sample text.
* **Clean Application Font Caches…** (FontCraft menu): clear the font caches of Adobe apps, Microsoft Office,
  QuarkXPress, Affinity and the Craft apps when their font menus are out of date. Fonts and documents are never touched.
* **Keyboard shortcuts:** Ctrl+Shift+A / Ctrl+Shift+D (⌘⇧A / ⌘⇧D on a Mac) activate and deactivate the selected
  fonts; F1 shows the full list (Settings › Keyboard shortcuts), with the key names of your keyboard.
* **Adjustable panels:** drag the edge of the sidebar or the font details to the width you like.
* **Autostart** when you sign in (Windows, macOS, Linux), and **hide to the system tray** when closing (Windows only).
* Group styles into families your own way (right-click › *Change family name…*).

## How activation works

| System | What FontCraft does |
|---|---|
| Windows | places the font in your personal font folder and font list while it is active – a link when it's on the same drive, a copy from other drives – and loads it (no admin rights) |
| macOS | places a link to the file in your user's `Library/Fonts` |
| Linux | places a link in `~/.local/share/fonts/FontCraft` and refreshes the font cache |

Because the file's place is known to the system, "Package" in Illustrator, InDesign and similar apps can copy
activated fonts into the package, just like installed ones.

Some apps (for example older Adobe versions) only see newly activated fonts after you restart them.

## Building from source

Install [Rust](https://rustup.rs), then:

```sh
cargo build --release
```

On Linux you also need the usual window libraries, for example
`sudo apt install libxkbcommon-dev libwayland-dev libgl1-mesa-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`.

Releases are built automatically by GitHub Actions (`.github/workflows/release.yml`).
See [PUBLISHING.md](PUBLISHING.md) for how to make a new release.

The screenshots show free fonts from Google Fonts and Fontshare. What changed in each version is in
[CHANGELOG.md](CHANGELOG.md).

## License

MIT. See [LICENSE](LICENSE).
