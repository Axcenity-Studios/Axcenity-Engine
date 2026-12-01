# Axcenity Sans

Axcenity's own typeface, for the editor and the website. It keeps Inter's proportions, spacing, kerning and character coverage (Latin, Greek, Cyrillic and symbols), and adds details taken from the Axcenity mark:

- Every lowercase stem top is cut at 30°, rising to the right. The capital A's apex gets the same cut. This also tells l apart from I.
- Dots, periods, commas and quotes have octagon heads, from the mark's chamfered corners.
- The default a is the single-storey a from the mark. The `cv11` feature gives the two-storey a.

It has two optical sizes. **Text** is for body text and UI. **Display** has tighter spacing for headings at 24 px and up.

Built by `scripts/fonts/axcenity-sans/build.py`; its README explains each step. Don't edit these files by hand: change the script and rebuild.

| Folder | Files | Use |
|---|---|---|
| `variable/` | `AxcenitySans[opsz,wght]` and `AxcenitySans-Italic[opsz,wght]`, `.ttf` and `.woff2` | Weight 100–900 and optical size 14–32 in one file. On the web, use the `.woff2`. |
| `ttf/` | Static fonts, one weight each | Apps and renderers that draw one weight per file, such as the editor (egui). |
| `otf/` | The same static fonts with CFF outlines | Design apps that prefer `.otf`. |
| `woff2/` | The same static fonts, compressed for the web | Sites that don't use the variable font. |

The static fonts are Text Light, Regular, Medium, SemiBold, Bold and ExtraBold, and Display Regular, Medium, SemiBold, Bold and ExtraBold, each upright and italic: `AxcenitySans-<Weight>[Italic]` and `AxcenitySansDisplay-<Weight>[Italic]` (Regular italic is `-Italic`). Thin, ExtraLight and Black are only in the variable fonts.

The private-use range (U+E000–U+F8FF) is left out, because the editor's Phosphor icons use those code points.

## Licence

SIL Open Font License 1.1 (`OFL.txt`). Axcenity Sans is a Modified Version of Inter (Copyright 2016 The Inter Project Authors), which reserves no font name. You can use, bundle and change it. A changed copy that you share must stay under the OFL, and must not be sold on its own.
