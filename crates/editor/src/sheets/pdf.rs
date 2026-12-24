//! Pages written as a PDF file (PDF 1.7, ISO 32000-1): one page each,
//! every line and fill as vector paths, text in the embedded Inter
//! Regular as a Type 0 font with Identity-H glyph numbers and a
//! ToUnicode map, so the text can be searched and copied. Streams are
//! deflated. Written by hand: the format needs only a few objects, and a
//! library would be a new dependency for them.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;

use axcenity_render::glam::Vec2;

use super::{Align, Item, Page, Text, font};

/// Points (a PDF's unit) in a millimetre.
const POINTS_PER_MM: f32 = 72.0 / 25.4;

/// Information kept in the file, shown by a viewer's Properties.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Info {
    pub title: String,
    pub author: String,
    /// When it was made, as `YYYYMMDDHHmmSS`.
    pub created: String,
}

/// `pages` as the bytes of a PDF file.
pub(crate) fn write(pages: &[Page], info: &Info) -> Vec<u8> {
    let mut glyphs: BTreeMap<u16, char> = BTreeMap::new();
    let contents: Vec<String> = pages
        .iter()
        .map(|page| content(page, &mut glyphs))
        .collect();

    let mut file = Writer::default();
    file.bytes
        .extend_from_slice(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n");

    // Object numbers: 1 catalog, 2 page tree, 3 info, 4-8 the font, then
    // a page and its content for each page.
    let catalog = 1;
    let tree = 2;
    let info_id = 3;
    let font_id = 4;
    let cid_font = 5;
    let descriptor = 6;
    let font_file = 7;
    let to_unicode = 8;
    let first_page = 9;
    let page_ids: Vec<usize> = (0..pages.len()).map(|i| first_page + i * 2).collect();

    file.object(catalog, &format!("<< /Type /Catalog /Pages {tree} 0 R >>"));
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    file.object(
        tree,
        &format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        ),
    );
    file.object(
        info_id,
        &format!(
            "<< /Title {} /Author {} /Producer (Axcenity Engine) /CreationDate (D:{}) >>",
            text_string(&info.title),
            text_string(&info.author),
            info.created
        ),
    );

    // The font.
    file.object(
        font_id,
        &format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H \
             /DescendantFonts [{cid_font} 0 R] /ToUnicode {to_unicode} 0 R >>",
            name = font::NAME
        ),
    );
    let widths: Vec<String> = glyphs
        .keys()
        .map(|&g| format!("{g} [{}]", number(font::advance(ab_glyph::GlyphId(g)))))
        .collect();
    file.object(
        cid_font,
        &format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
             /FontDescriptor {descriptor} 0 R /DW 600 /W [{w}] /CIDToGIDMap /Identity >>",
            name = font::NAME,
            w = widths.join(" ")
        ),
    );
    let (ascent, descent) = font::ascent_descent();
    file.object(
        descriptor,
        &format!(
            "<< /Type /FontDescriptor /FontName /{name} /Flags 32 \
             /FontBBox [-750 {d} 2600 {a}] /ItalicAngle 0 /Ascent {a} /Descent {d} \
             /CapHeight 727 /StemV 80 /FontFile2 {font_file} 0 R >>",
            name = font::NAME,
            a = number(ascent),
            d = number(descent),
        ),
    );
    file.stream(
        font_file,
        &format!("/Length1 {}", font::BYTES.len()),
        font::BYTES,
    );
    file.stream(to_unicode, "", unicode_map(&glyphs).as_bytes());

    for ((page, content), &id) in pages.iter().zip(&contents).zip(&page_ids) {
        let size = page.size * POINTS_PER_MM;
        file.object(
            id,
            &format!(
                "<< /Type /Page /Parent {tree} 0 R /MediaBox [0 0 {} {}] \
                 /Resources << /Font << /F1 {font_id} 0 R >> >> /Contents {} 0 R >>",
                number(size.x),
                number(size.y),
                id + 1
            ),
        );
        file.stream(id + 1, "", content.as_bytes());
    }

    // The cross-reference table: where each object starts.
    let count = first_page + pages.len() * 2;
    let xref = file.bytes.len();
    let mut table = format!("xref\n0 {count}\n0000000000 65535 f \n");
    for id in 1..count {
        let at = file.offsets.get(&id).copied().unwrap_or(0);
        let _ = writeln!(table, "{at:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {count} /Root {catalog} 0 R /Info {info_id} 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    file.bytes.extend_from_slice(table.as_bytes());
    file.bytes
}

/// A file being written, with where each object starts.
#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
    offsets: BTreeMap<usize, usize>,
}

impl Writer {
    fn object(&mut self, id: usize, body: &str) {
        self.offsets.insert(id, self.bytes.len());
        self.bytes
            .extend_from_slice(format!("{id} 0 obj\n{body}\nendobj\n").as_bytes());
    }

    /// A deflated stream, with `extra` entries in its dictionary.
    fn stream(&mut self, id: usize, extra: &str, data: &[u8]) {
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let packed = encoder
            .write_all(data)
            .and_then(|()| encoder.finish())
            .unwrap_or_default();
        self.offsets.insert(id, self.bytes.len());
        self.bytes.extend_from_slice(
            format!(
                "{id} 0 obj\n<< /Length {} /Filter /FlateDecode {extra} >>\nstream\n",
                packed.len()
            )
            .as_bytes(),
        );
        self.bytes.extend_from_slice(&packed);
        self.bytes.extend_from_slice(b"\nendstream\nendobj\n");
    }
}

/// A page's drawing operators, noting each glyph its text uses.
fn content(page: &Page, glyphs: &mut BTreeMap<u16, char>) -> String {
    let height = page.size.y;
    let at = |p: Vec2| Vec2::new(p.x, height - p.y) * POINTS_PER_MM;
    let mut out = String::new();
    out.push_str("1 J 1 j\n");
    for item in &page.items {
        match item {
            Item::Fill { points, grey } => {
                let _ = writeln!(out, "{} g", number(*grey));
                path(&mut out, points.iter().map(|&p| at(p)), true);
                out.push_str("f\n");
            }
            Item::Stroke {
                points,
                closed,
                width,
                grey,
                dash,
            } => {
                let _ = writeln!(
                    out,
                    "{} G {} w",
                    number(*grey),
                    number(width * POINTS_PER_MM)
                );
                match dash {
                    Some([on, off]) => {
                        let _ = writeln!(
                            out,
                            "[{} {}] 0 d",
                            number(on * POINTS_PER_MM),
                            number(off * POINTS_PER_MM)
                        );
                    }
                    None => out.push_str("[] 0 d\n"),
                }
                path(&mut out, points.iter().map(|&p| at(p)), *closed);
                out.push_str("S\n");
            }
            Item::Text(text) => write_text(&mut out, text, at(text.at), glyphs),
        }
    }
    out
}

/// A path through `points`, closed or not.
fn path(out: &mut String, mut points: impl Iterator<Item = Vec2>, closed: bool) {
    if let Some(first) = points.next() {
        let _ = writeln!(out, "{} {} m", number(first.x), number(first.y));
    }
    for p in points {
        let _ = writeln!(out, "{} {} l", number(p.x), number(p.y));
    }
    if closed {
        out.push_str("h\n");
    }
}

fn write_text(out: &mut String, text: &Text, at: Vec2, glyphs: &mut BTreeMap<u16, char>) {
    let size = text.size * POINTS_PER_MM;
    let shift = match text.align {
        Align::Left => 0.0,
        Align::Centre => -font::width(&text.text, size, text.bold) / 2.0,
        Align::Right => -font::width(&text.text, size, text.bold),
    };
    // Clockwise on the page is clockwise with y down, so the other way
    // in a PDF's y-up space.
    let (sin, cos) = (-text.angle).sin_cos();
    let mut hex = String::new();
    for c in text.text.chars() {
        let glyph = font::glyph(c).0;
        glyphs.entry(glyph).or_insert(c);
        let _ = write!(hex, "{glyph:04X}");
    }
    let grey = number(text.grey);
    let _ = write!(
        out,
        "q {} {} {} {} {} {} cm BT /F1 {} Tf {} g ",
        number(cos),
        number(sin),
        number(-sin),
        number(cos),
        number(at.x),
        number(at.y),
        number(size),
        grey
    );
    if text.bold {
        // Filled and outlined, a little heavier.
        let _ = write!(out, "2 Tr {} w {} G ", number(size * 0.035), grey);
    }
    let _ = writeln!(out, "{} 0 Td <{hex}> Tj ET Q", number(shift));
}

/// The ToUnicode map: which character each glyph number stands for.
fn unicode_map(glyphs: &BTreeMap<u16, char>) -> String {
    let mut map = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<(&u16, &char)> = glyphs.iter().collect();
    for chunk in entries.chunks(100) {
        let _ = writeln!(map, "{} beginbfchar", chunk.len());
        for &(&glyph, &c) in chunk {
            let mut units = [0u16; 2];
            let hex: String = c
                .encode_utf16(&mut units)
                .iter()
                .map(|u| format!("{u:04X}"))
                .collect();
            let _ = writeln!(map, "<{glyph:04X}> <{hex}>");
        }
        map.push_str("endbfchar\n");
    }
    map.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    map
}

/// A number as a PDF writes it: up to 3 decimals, no trailing zeros.
fn number(value: f32) -> String {
    if !value.is_finite() {
        return "0".to_owned();
    }
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    match text {
        "-0" | "" => "0".to_owned(),
        text => text.to_owned(),
    }
}

/// A text string for the Info dictionary: UTF-16 with its byte order
/// mark, in hex, so any language's letters survive.
fn text_string(text: &str) -> String {
    let hex: String = text.encode_utf16().map(|u| format!("{u:04X}")).collect();
    format!("<FEFF{hex}>")
}

#[cfg(test)]
pub(super) fn number_for_tests(value: f32) -> String {
    number(value)
}
