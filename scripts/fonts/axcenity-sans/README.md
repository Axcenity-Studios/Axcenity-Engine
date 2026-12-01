# Axcenity Sans build

Builds the Axcenity Sans fonts in `assets/fonts/axcenity-sans/` from Inter's variable fonts.

```sh
python -m venv .venv && . .venv/bin/activate   # Windows: .venv\Scripts\activate
pip install -r requirements.txt
python build.py
```

The first run downloads Inter 4.1 (about 34 MB) from its GitHub release, checks its SHA-256 and keeps it in `.cache/` (ignored by git). A full build takes about four minutes. The same inputs give the same bytes, because `SOURCE_DATE_EPOCH` fixes the timestamps, so a rebuild that changes nothing shows no diff.

## What it does

1. **Masters.** Inter's upright and italic variable fonts each have six masters: optical size 14 (Text) and 32 (Display), at weights 100, 400 and 900. The script cuts each master out as its own font.
2. **Edits.** It decides every edit once, on the Regular Text master, by contour and point number, then makes the same edit in every master, measured on that master's own outlines. Because every master keeps the same points, the result still interpolates.
   - **The Axcenity cut.** The top of each lowercase stem (b d h i j k l m n p q r u g, and a) is sliced so it rises to the right at 30°: the top-left corner slides down its own side. The capital A's apex gets the same cut. Other capitals stay square.
   - **Octagon dots.** Every round dot (on i, j, ! and ?, periods, colons, accents such as the dieresis) is found by its shape and becomes a chamfered square of the same size. In the italic, it is slanted to the italic angle.
   - **Commas and quotes.** `quoteright` and `quoteleft`, which the comma, semicolon and every quote mark are built from, get an octagon head and a straight tail.
   - **Single-storey a.** In the upright, Inter's `cv11` alternate (the single-storey a, as in the Axcenity mark) becomes the default. `cv11` now gives the two-storey a back. The italic a is single-storey already.
3. **Variable fonts.** `fontTools.varLib` builds the edited masters back into `AxcenitySans[opsz,wght].ttf` and `AxcenitySans-Italic[opsz,wght].ttf`, with Inter's weight mapping and a STAT table.
4. **Names.** Every name record is rewritten. Inter's names and its trademark line are removed, and the copyright credits both Inter's authors and ours.
5. **Private-use range.** U+E000–U+F8FF is dropped, because the editor's Phosphor icons use those code points (`assets/fonts/README.md`).
6. **Static fonts.** Text Light to ExtraBold and Display Regular to ExtraBold are cut from the variable fonts, upright and italic, with overlaps removed. Each one is saved as TTF, as OTF (CFF outlines, subroutinized) and as WOFF2.

To change the design, edit the lists and constants at the top of `build.py` (`CUT_SLOPE`, `CUT_LOWER`, `CUT_CAPS`), or the shapes in `outlines.py`, and rebuild.

## Licence

Inter is under the SIL Open Font License 1.1 and reserves no font name. Axcenity Sans is a Modified Version under the same licence, with its own name. See `assets/fonts/axcenity-sans/OFL.txt`.
