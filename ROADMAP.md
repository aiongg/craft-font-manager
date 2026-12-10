# FontCraft roadmap

FontCraft is a font manager for designers and typographers who want to find fonts, understand what is in a font, and compare fonts, including with OpenType features on and off. You keep fonts in your own folders, preview them in your own text, sort them into collections and tags, and switch them on only when you need them. It targets macOS, Windows and Linux.

**Stage:** before the first release.

## What the first release is

The first release is the feature set the app has today, working correctly in a consistent window: a sidebar (library views, collections, smart filters, tags, folders, online fonts), a filter column, a family list with a view bar, a details pane with tabs (Styles, Test, Features, Glyphs, Variable, Info), a comparison view, and a bottom bar with the status, the sample text, size, alignment and colours. The rows marked First release are the work still to come for it: quick access from the tray or menu bar with hide to tray and start hidden, per-source switches for online fonts, downloading from the activation dot, and one list entry per folder for identical copies. Everything else is listed below as 1.x or Later.

## Features by area

Stage: **Done** works today and stays in the first release; **In progress** is being finished for the first release; **First release** is new work for the first release; **1.x** comes after it; **Later** has no date.

### Library and sources

| Feature | Stage |
|---|---|
| Add your own folders; fonts stay where they are | Done |
| Folders are watched: fonts appear and disappear within seconds | Done |
| Rename a folder row; remove a folder from the library (files stay) | Done |
| Installed system fonts in All Fonts | Done |
| Each font labelled by its source | Done |
| TTF, OTF, TTC, OTC (and Mac suitcase files) | Done |
| Variable and colour fonts | Done |
| Draw SVG-in-OpenType colour glyphs | Later |
| WOFF and WOFF2 files | Done |
| Online catalogue (Google Fonts and Noto) | Done |
| Online catalogue in the family list, with a download mark and a Downloaded filter | 1.x |
| Licence text for online fonts | Done |
| Remove an installed online font | Done |
| Click the activation dot to download and activate an online font | First release |
| Per-source on/off switches for online sources | First release |
| More font sources whose licences are compatible with the app's (OFL, Apache 2.0, UFL), such as STIX | 1.x |
| Sort online fonts by popularity | 1.x |
| Network folders, with an offline marker | 1.x |
| Import: copy dropped fonts into a library folder | Done |
| Ask what to do when an imported font already exists | Done |
| Import collections and tags from other managers | 1.x |
| Drop fonts and folders onto the window | Done |
| Skip hidden files (names starting with a dot) | Done |
| Setting to show hidden (dot) fonts | Done |
| Rescan all folders from a menu command and a key | Done |
| Standard font folder (the default place for imports and new folders) | Done |
| Hover the window edge to peek at a hidden sidebar | 1.x |
| Back up and restore collections and tags as a file | 1.x |

### Activation

| Feature | Stage |
|---|---|
| Activate and deactivate a font, family, folder, collection, tag or smart filter | Done |
| Activate one style | Done |
| Half-filled mark for a partly active family or group | Done |
| Double-click a family toggles activation | Done |
| Activation mark on every row | Done |
| Activate a whole sidebar group from its row | Done |
| Active set restored at start; option to switch all off on quit | Done |
| Deactivate all now | Done |
| Conflict check (same name, different file) before activating | Done |
| Damaged-font check before activating | Done |
| Activation record with backup and restore, retry failed fonts, forget missing fonts | Done |
| Default keys for existing commands (Space to toggle, list and grid, swap colours) | Done |
| Warn before activating more than 100 fonts at once | 1.x |
| Detect fonts deactivated outside the app | 1.x |
| Temporary activation (until the app quits) per font | Later |
| Auto-activate the fonts a Craft document uses | 1.x |
| Auto-activate the fonts of other apps' documents and watched project folders | Later |
| Fetch missing fonts for a document from the store | Later |
| Auto-activate through design-app plugins | Later |
| Quick access from the tray or menu bar; hide to tray; start hidden | First release |
| Start at sign-in | Done |

### Organise

| Feature | Stage |
|---|---|
| Collections (with colours; drag fonts onto them) | Done |
| Tags (drag fonts onto them) | Done |
| Favourites | Done |
| Automatic looks (serif, mono, heavy, condensed, high contrast) | Done |
| Smart filters (saved rules, all/any, live count; edit, duplicate, delete) | Done |
| Save the current search and filters as a smart filter | Done |
| Notes and licence details per font | 1.x |
| Export a collection to a folder | Done |
| Group styles into a family your own way (change family name) | Later |
| Setting to group styles into families or not | Done |
| Make a collection from a folder, and a quick scratch collection | Later |
| Sync collections, tags and favourites across computers | Later |

### Find and filter

| Feature | Stage |
|---|---|
| Search names, styles, designers, foundries, tags (several words) | Done |
| Clear button and Escape in the search field | Done |
| Search also lists matching collections, tags and folders | Done |
| Filter column beside the list, with live counts | Done |
| Chips for the active filters, each removable, with Clear all | Done |
| Filter by source | Done |
| Filter by activation status | Done |
| Filter by category (several at once) | Done |
| One Language filter (languages and scripts): fonts that can draw it; the sample text switches to it | In progress |
| Properties: variable, monospaced, has italics, number of styles | In progress |
| Properties: small capitals, stylistic sets, oldstyle figures, tabular figures, fractions, discretionary ligatures, swashes | First release |
| Weight and width filter | Done |
| Only fonts that draw every character of the sample text | Done |
| "Contains these characters": a field for your own characters | 1.x |
| Hide fonts that can't show the sample text (with a Show them link) | Done |
| Hide symbol, maths and emoji fonts by default | Done |
| Sort: name, recently added, number of styles | Done |
| Sort by name Z to A | 1.x |
| Find fonts by look (contrast, proportion, x-height, weight) | Done |
| Search by Unicode name across fonts | Later |
| Search by font ID or file path | Later |
| Font finder: which font is in this picture? | Later |
| Find fonts on web pages | Later |

### Preview and compare

| Feature | Stage |
|---|---|
| One sample text for every preview | Done |
| Samples menu: sentence, alphabet, numerals, by script, your own | Done |
| More sample presets (eight texts, five right-to-left texts) | Done |
| Each font's own sample when the field is empty | Done |
| Sample bar along the bottom of the window | Done |
| Size slider with a number field and Reset | Done |
| List and grid | Done |
| Alignment: start, centre, end | Done |
| Justified alignment (and last line start, centre, end) | Done |
| Swap colours (light text on dark) | Done |
| Right-to-left and complex scripts, shaped correctly | Done |
| Missing characters shown as marked boxes with a count | Done |
| Waterfall | Done |
| Editable text tester | Done |
| Paragraph layouts (book, article, heading + body) | 1.x |
| Compare mode: pick families, see them together (rows or columns, per-member style and axes, guides) | Done |
| Compare with features on and off | First release |
| Typographic guides (baseline, x-height, cap height) in the Test tab | 1.x |
| Save and reopen comparisons | 1.x |
| Reference font with differing line breaks marked | Later |
| Overlay two fonts | Later |
| Heading and body pairing | Later |
| Preview in your own design layout | Later |
| Scroll speed setting | Later |
| Resizable sidebar and details pane, remembered; hide the sidebar | Done |

### Font details

| Feature | Stage |
|---|---|
| Family name drawn in its own face | Done |
| Facts: designer, foundry, version, scripts, added, looks | Done |
| Styles list with a sample and activation per style | Done |
| File details: path, size, format, PostScript name; copy PostScript name | Done |
| Integrity result, technical notes and colour tables | Done |
| Copy family name | Done |
| Show file in folder | Done |
| Copies of the same font, each with its folder | Done |
| Licence text and URL from the font | 1.x |
| Language support list | 1.x |
| Info tab buttons: Copy CSS and Print specimen | Done |

### OpenType features

| Feature | Stage |
|---|---|
| List the features a font has, grouped, with plain names and what each is for | Done |
| Before and after sample per feature from the font's own characters | Done |
| Tick features to apply them to the font's previews | Done |
| Stylistic set and character variant names from the font | Done |
| Affected characters per feature; copy them; show them in Glyphs | 1.x |
| See the default and the result together (A/B) | Done |
| Figure styles as choices (lining/oldstyle, proportional/tabular) | Done |
| Copy font-feature-settings CSS | Done |
| Per-script feature sets and localised forms | Later |

### Variable fonts

| Feature | Stage |
|---|---|
| One slider per axis, with a number field | Done |
| Named instances | Done |
| Reset to default | Done |
| Axis values carry into Test and Compare | Done |
| Copy CSS font-variation-settings | Done |
| Named instances as snap points on the sliders | 1.x |
| Find variable fonts by axis | 1.x |
| Colour font palettes | Later |

### Glyphs

| Feature | Stage |
|---|---|
| Glyph grid with zoom | Done |
| Groups by Unicode block and script | Done |
| Search by character, code point or glyph name | Done |
| Unicode character names (shown and searchable) | Done |
| Glyphs with no character (alternates) | Done |
| Copy character, code point, HTML entity, glyph name | Done |
| Character count in the glyph view | Done |
| Fold away the glyph search and the big glyph | Done |
| Compare a character across fonts | Later |
| Copy a glyph as SVG, or drag it out | Later |

### Duplicates and health

| Feature | Stage |
|---|---|
| Needs Attention list: fonts waiting or refused at activation (conflict, damaged, failed) | Done |
| Needs Attention also lists damaged, duplicate or missing fonts that were never activated | Done |
| Duplicates listed with folder, file, date and state | Done |
| One list entry per folder for the same font | First release |
| Resolve a duplicate by deactivating or hiding a copy | Done |
| Move fonts to the system Trash or Recycle Bin | Done |
| Undo Move to Trash | Done |
| Check Fonts command that opens Needs Attention | 1.x |
| Rules that pick which duplicate to keep | Later |
| Clean other apps' font caches | Done |

### Export and share

| Feature | Stage |
|---|---|
| Print or save a one-page specimen as PDF | Done |
| Print a collection, tag or smart filter | 1.x |
| Specimen sheet with every style | Done |
| Print all glyphs of a style | Done |
| Copy CSS @font-face for a family or a collection | Done |
| Web font kit (CSS and files) for a collection | Done |

### Integrations

| Feature | Stage |
|---|---|
| Real menu bar (macOS top bar; in the window on Windows and Linux) | Done |
| Drag a family into another app | Later |
| Plugins for design apps | Later |
| Explorer or Finder shell integration | Later |
| Craft launcher shows which fonts this app manages | Later |

### Settings

| Feature | Stage |
|---|---|
| Appearance (follows the Craft suite: theme, Comfortable/Compact) | Done |
| Activation settings | Done |
| Library settings (folders, hidden files, system fonts, list options) | Done |
| Online settings (allow downloads, previews, download server) | Done |
| Keyboard shortcuts list | Done |
| First-run notice and empty states | Done |
| Status bar: counts, why fonts are hidden, selection | Done |

## Contributing

Rows marked 1.x and Later are open for pull requests. Read [AGENTS.md](AGENTS.md) first: it has the rules for changes, tests, checks and pull requests. Search the open issues and pull requests before you start, and say in an issue that you are working on a row so two people don't build the same feature.
