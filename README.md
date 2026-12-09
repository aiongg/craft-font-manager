# FontCraft

The fonts of the Craft App Suite in one place: every font the suite's apps can use, and the font
collections to add to them. A native Rust app on the craft-libs framework, MIT OR Apache-2.0.

## What it does

- **Library**: your own font folders, read where they are; nothing is copied. Add a folder with
  Add Folder or by dropping it on the window; the library lists its fonts by family and watches it
  for changes. The sidebar has the library's views:
  - **Folders**: each library folder and the folders inside it.
  - **Collections**: named sets of families, each with a colour.
  - **Tags**: labels you put on families. Families also get automatic tags from their design
    (serif, sans, mono, light, condensed, high contrast and others).
  - **Favourites**: families you starred, from a card's star or the family's menu.
  - **Smart filters**: saved searches by name, designer, class, tag, script, format, number of
    styles or date added, which stay up to date as the library changes.

  Drag families onto a collection, a tag or Favourites in the sidebar to add them there.
  **Search** finds families by name in the view shown, and names the collections, tags, smart
  filters and folders that match. Families show as a **list** of full sample lines or as **tiles**
  with a few letters each; a family's **styles list** shows each style with its state and a switch
  to activate it; set the sample text, size and order in the toolbar. Find (Cmd or Ctrl+F)
  goes to the search field.
- **Browse**: the Google Fonts and Noto collections, from indexes built into the app, so browsing
  and searching work offline. Search by name, and filter by category, language (by its English
  name or its own name), script, source and install state. Set the sample text and size.
- **Installed**: the fonts installed on the computer show in the library beside your folders'
  fonts, and every family names where it comes from: its folder, the system, or the collection
  it was downloaded from. The sidebar's Sources list each collection with how many of its
  families are installed, the system's fonts, and Your Folders. Installed fonts are always
  available, so activation leaves them alone.
- **Details**: every style of a family in its own face, its designer, licence, scripts and
  languages, with Install and Remove for each style.
- **Install and remove** with progress. Installed fonts go to the suite's font store, a folder
  every Craft app reads:

  | Platform | Folder |
  |---|---|
  | macOS | `~/Library/Application Support/Craft Fonts` |
  | Windows | `%LOCALAPPDATA%\Craft Fonts` |
  | Linux and the BSDs | `$XDG_DATA_HOME/craft-fonts` (`~/.local/share/craft-fonts`) |

  A family can also be made available to every other program on the computer.

The app follows the theme, mode and sizes chosen in any Craft app, and shows its interface in the
system's language where it has translations (English otherwise).

## Looking at a family

The details pane beside the library has a tab for each way to look at the selected family. A tab
shows only for families it applies to.

| Tab | Shows |
|---|---|
| Styles | Every style in its own face, with a switch to activate it |
| Info | What the files say: names, designer, licence, scripts, languages, colour tables, problems found |
| Glyphs | Every character and glyph. Search by character, code point or glyph name; double-click or Enter copies a character, and a cell's menu copies its character or code point |
| Waterfall | The sample at sizes from 8 to 120 points |
| Tester | Text you type, set in the font, at the size and alignment you choose |
| Variable | The axes of a variable style as sliders, its named instances, and Reset |

The preview tabs share one style choice, the axis positions set in Variable, and the OpenType
features turned on with the Features button, so each tab shows the same in-between style.

The preview toolbar over the families sets the text and size of every sample. Its Samples menu
offers preset texts, and its script menu shows each family in a chosen script's sentence.

**Compare** (in the toolbar, or the menu of a selection) puts two to six families on one sheet, in rows
or in columns, with the same text, size and features. Each member has its own style and, for a
variable style, its own axes. **Guides** draws the baseline, x-height and cap-height across each
member. A member without a feature that is turned on says so under its name ("No Small
capitals").

Colour fonts draw in colour when their glyphs are COLR, sbix or CBDT. SVG glyphs are not drawn;
such a font shows its outline glyphs, and Info names the SVG table as not shown. A font with
bitmap glyphs only and no outlines, as some emoji fonts are, is not listed.

## Activation

Activating a font makes it available to every program on the computer, from the file where it
is. Nothing in your folders is copied, moved or deleted. Activate or deactivate a family, a
selection, a collection, a tag or a folder from a tile's button, a context menu or Cmd or Ctrl+Shift+A. Active
fonts stay active when the app quits, unless you turn on "Deactivate all fonts when the app quits"
in Settings (the Settings button on the rail at the window's edge, or Cmd or Ctrl+,).

- **macOS**: fonts are on until you log out. The app turns them back on when it starts.
- **Windows**: fonts are active for your user and stay on. A file of an active font can't be
  moved or renamed until the font is deactivated.
- **Linux**: the app links the files in `~/.local/share/fonts/fontcraft`. Programs that
  are already running may need a restart. Flatpak and Snap programs may not see the fonts.

Damaged fonts are never activated. A font that would replace a font of the system is not
activated either, unless you choose "Activate anyway" in the dialog that asks. A folder that is
not connected keeps its active fonts waiting, and the library says so.

To deactivate everything without opening the app, for example in an uninstaller, run
`fontcraft --deactivate-all`.

## Network use

Font downloads are allowed by default, and nothing is downloaded at startup. Turn off "Allow font
downloads" to stop them. The setting belongs to the suite's font store, so it holds for every
Craft app, and a choice you make is kept. Files come from the preview service below, else from
each collection's repositories at the commit its index records, through jsDelivr (raw GitHub as
the fallback), and each is checked against the index's size and sha256 before it is used.

A font preview service draws samples of fonts you haven't installed. The app uses the suite's font
mirror, `https://fonts.artcraft.build`, unless `CRAFT_FONT_PREVIEW_URL=https://…` or the setting in
a Craft app names another service. The app fetches small preview subsets of the fonts on screen
without asking, unless the suite's font store settings turn previews off.

## Building

```sh
cargo run -p fontcraft --release
```

The interface is craft-libs' Fonts panel (`craft-font-manager` crate); this repository is the app
around it. Optional build inputs, absolute paths to local checkouts:

| Variable | Effect |
|---|---|
| `CRAFT_FONTS_DIR` | A [craft-fonts](https://github.com/storytold/craft-fonts) checkout: its interface faces are embedded, so non-Latin interface text draws without system fonts |
| `CRAFT_I18N_DIR` | A [craft-i18n](https://github.com/storytold/craft-i18n) checkout: its translations for the app are embedded |

Without them the app builds and runs; missing translations show in English.

`fontcraft --version` prints `fontcraft <version>`.

## Licence

MIT OR Apache-2.0, at your option. Bundled material and its licences: [`NOTICE`](NOTICE) and
[`ATTRIBUTION.md`](ATTRIBUTION.md).
