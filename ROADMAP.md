# Craft Font Manager roadmap

Craft Font Manager is a font manager for designers and typographers who want to find fonts, understand what is in a font, and compare fonts, including with OpenType features on and off. You keep fonts in your own folders, preview them in your own text, sort them into collections and tags, and switch them on only when you need them. It targets macOS, Windows and Linux.

**Stage:** pre-1.0.

## What 1.0 is

1.0 is the feature set the app has today, working correctly in a redesigned, consistent window: a sidebar, a filter column, a family list with a preview toolbar, a quick-look pane, and a full font view for one family. It adds a few features that designers expect: OpenType property filters, hiding fonts that can't show the sample text, and comparing fonts with features on and off. Everything else is listed below as 1.x or Later.

## Features by area

Status: **Done** works today and stays in 1.0 (its screens are being redesigned); **In progress** works in part and is being finished for 1.0; **1.0** is new work for 1.0; **1.x** comes after 1.0; **Later** has no date.

### Library and sources

| Feature | Status |
|---|---|
| Add your own folders; fonts stay where they are | Done |
| Installed system fonts in All Fonts | Done |
| Each font labelled by its source | Done |
| TTF, OTF, TTC, OTC | Done |
| WOFF and WOFF2 files | 1.x |
| Variable and colour fonts | In progress |
| Online catalogue (Google Fonts and Noto) | Done |
| More open-licence sources (STIX) | 1.x |
| Network folders, with an offline marker | 1.x |
| Import: copy dropped fonts into a library folder | 1.x |
| Ask what to do when an imported font already exists | 1.x |
| Import collections and tags from other managers | 1.x |
| Skip hidden files (names starting with a dot) | 1.x |

### Activation

| Feature | Status |
|---|---|
| Activate and deactivate a font, family, folder, collection or tag | Done |
| Double-click a family toggles activation | Done |
| Activation mark on every row | Done |
| Activate a whole sidebar group from its row | Done |
| Active set restored at start; option to switch all off on quit | Done |
| Deactivate all now | Done |
| Conflict check (same name, different file) before activating | Done |
| Damaged-font check before activating | Done |
| Warn before activating more than 100 fonts at once | 1.x |
| Temporary activation (until the app quits) per font | Later |
| Auto-activate the fonts a document uses (Craft documents) | 1.x |
| Auto-activate for other apps' documents and design-app plugins | Later |
| Quick access from the tray or menu bar | 1.x |
| Start at sign-in | 1.x |

### Organise

| Feature | Status |
|---|---|
| Collections | Done |
| Tags | Done |
| Favourites | Done |
| Automatic looks (serif, mono, heavy, condensed, high contrast) | Done |
| Smart filters (saved rules, all/any, live count) | Done |
| Save the current search and filters as a smart filter | Done |
| Notes and licence details per font | 1.x |
| Group styles into a family your own way | Later |
| Export a collection to a folder | 1.x |
| Sync collections, tags and favourites across computers | Later |

### Find and filter

| Feature | Status |
|---|---|
| Search names, styles, designers, foundries, tags (several words) | Done |
| Search also lists matching collections, tags and folders | Done |
| Filter column beside the list | Done |
| Filter by source | In progress |
| Filter by activation status | Done |
| Filter by category (several at once) | In progress |
| One Language filter (languages and scripts): fonts that can draw it; the sample text switches to it | In progress |
| Properties: variable, monospaced, has italics, number of styles | In progress |
| Properties: small capitals, stylistic sets, oldstyle figures, tabular figures, fractions, discretionary ligatures, swashes | 1.0 |
| Hide fonts that can't show the sample text | 1.0 |
| "Contains these characters" filter | 1.x |
| Hide symbol, maths and emoji fonts by default | Done |
| Sort: name, recently added, number of styles | Done |
| Find fonts by look (contrast, x-height, weight) | Later |
| Font finder: which font is in this picture? | Later |

### Preview and compare

| Feature | Status |
|---|---|
| One sample text for every preview, with presets | Done |
| Each font's own sample when the field is empty | Done |
| Size slider | Done |
| List and grid | Done |
| Alignment: start, centre, end | Done |
| Justified alignment | 1.x |
| Swap colours (light text on dark) | Done |
| Right-to-left and complex scripts, shaped correctly | Done |
| Waterfall | Done |
| Editable text tester | Done |
| Paragraph layouts (book, article, heading + body) | 1.x |
| Compare mode: pick families, see them together | Done |
| Compare with features on and off | 1.0 |
| Save and reopen comparisons | 1.x |
| Reference font with differing line breaks marked | Later |
| Overlay two fonts | Later |

### Font details

| Feature | Status |
|---|---|
| Family name drawn in its own face | Done |
| Facts: designer, foundry, version, scripts, added, looks | Done |
| Styles list with a sample and activation per style | Done |
| File details: path, size, format, PostScript name | Done |
| Show file in folder; copy family name | 1.0 |
| Copies of the same font, each with its folder | In progress |
| Licence text and URL from the font | 1.x |
| Language support list | 1.x |

### OpenType features

| Feature | Status |
|---|---|
| List the features a font has, grouped, with plain names | Done |
| Before → after sample per feature from the font's own characters | Done |
| Tick features to apply them to the font's previews | Done |
| Stylistic set and character variant names from the font | In progress |
| Affected characters per feature; show them in Glyphs | 1.x |
| See the default and the result together (A/B) | 1.0 |
| Figure styles as choices (lining/oldstyle, proportional/tabular) | Done |
| Copy `font-feature-settings` CSS | 1.x |
| Per-script feature sets and localised forms | Later |

### Variable fonts

| Feature | Status |
|---|---|
| One slider per axis, with a number field | Done |
| Named instances | Done |
| Reset to default | Done |
| Axis values carry into Test and Compare | Done |
| Copy CSS `font-variation-settings` | 1.x |
| Find variable fonts by axis | 1.x |
| Colour font palettes | Later |

### Glyphs

| Feature | Status |
|---|---|
| Glyph grid with zoom | Done |
| Groups by Unicode block and script | Done |
| Search by character, code point or glyph name | Done |
| Unicode character names (shown and searchable) | 1.x |
| Glyphs with no character (alternates) | Done |
| Copy character, code point, HTML entity, glyph name | In progress |
| Character count in the glyph view ("167 of 2,833") | In progress |
| Compare a character across fonts | Later |
| Drag or save a glyph as SVG | Later |

### Duplicates and health

| Feature | Status |
|---|---|
| Needs Attention list: fonts with a damaged file, a duplicate name or a missing file | Done |
| Duplicates listed with folder, file, date and state | In progress |
| Resolve a duplicate by deactivating or hiding a copy | 1.x |
| Move fonts to the system Trash or Recycle Bin | 1.x |
| Clean other apps' font caches | Later |

### Export and share

| Feature | Status |
|---|---|
| Print or save a one-page specimen as PDF | 1.x |
| Print a collection, tag or smart filter | 1.x |
| Print all glyphs of a style | 1.x |
| Web font kit (CSS and files) for a collection | Later |

### Integrations

| Feature | Status |
|---|---|
| Real menu bar (macOS top bar; in the window on Windows and Linux) | Done |
| Drag a family into another app | Later |
| Plugins for design apps | Later |

### Settings

| Feature | Status |
|---|---|
| Appearance (follows the Craft suite: theme, Comfortable/Compact) | Done |
| Activation settings | Done |
| Library settings (folders, hidden files, system fonts) | 1.x |
| Online settings (allow downloads, sources) | In progress |
| Keyboard shortcuts list | 1.x |
| Start-up and tray | 1.x |

## Contributing

Rows marked 1.x and Later are open for pull requests. Read [AGENTS.md](AGENTS.md) first: it has the rules for changes, tests, checks and pull requests. Search the open issues and pull requests before you start, and say in an issue that you are working on a row so two people don't build the same feature.
