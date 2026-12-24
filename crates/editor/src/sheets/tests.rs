use super::*;

fn sample() -> Page {
    let mut page = Page::new(420.0, 297.0);
    page.frame(Vec2::splat(10.0), Vec2::new(410.0, 287.0), 0.5);
    page.fill(
        rectangle(Vec2::new(50.0, 50.0), Vec2::new(60.0, 120.0)),
        0.2,
    );
    page.polyline(
        vec![Vec2::new(70.0, 50.0), Vec2::new(90.0, 60.0)],
        false,
        0.25,
        0.0,
        Some([2.0, 1.0]),
    );
    page.bold(Vec2::new(30.0, 270.0), "Ground Floor", 4.0, Align::Left);
    page.text(
        Vec2::new(200.0, 30.0),
        "Kitchen 12.5 m² & <Hall>",
        3.0,
        Align::Centre,
    );
    page.push_text(Text {
        at: Vec2::new(100.0, 100.0),
        text: "4.20 m".into(),
        size: 2.2,
        align: Align::Centre,
        angle: -std::f32::consts::FRAC_PI_2,
        bold: false,
        grey: 0.3,
    });
    page
}

#[test]
fn blank_text_and_too_few_points_draw_nothing() {
    let mut page = Page::new(100.0, 100.0);
    page.text(Vec2::ZERO, "  ", 3.0, Align::Left);
    page.fill(vec![Vec2::ZERO, Vec2::ONE], 0.0);
    page.polyline(vec![Vec2::ZERO], false, 0.2, 0.0, None);
    assert!(page.items.is_empty());
}

#[test]
fn paper_sizes_lie_landscape() {
    for paper in Paper::ALL {
        let size = paper.size();
        assert!(size.x > size.y, "{paper:?}");
    }
    assert_eq!(Paper::A3.size(), Vec2::new(420.0, 297.0));
}

#[test]
fn text_widths_come_from_the_font() {
    let narrow = font::width("iii", 10.0, false);
    let wide = font::width("WWW", 10.0, false);
    assert!(narrow > 0.0 && wide > narrow * 2.0, "{narrow} {wide}");
    assert!(font::width("Hall", 10.0, true) > font::width("Hall", 10.0, false));
    // Twice the size, twice as wide.
    let one = font::width("Kitchen", 3.0, false);
    assert!((font::width("Kitchen", 6.0, false) - one * 2.0).abs() < 1e-4);
}

#[test]
fn fitted_text_is_cut_with_an_ellipsis() {
    assert_eq!(font::fitted("Hall", 3.0, false, 100.0), "Hall");
    let cut = font::fitted("A very long room name indeed", 3.0, false, 20.0);
    assert!(cut.ends_with('…'), "{cut}");
    assert!(font::width(&cut, 3.0, false) <= 20.0);
}

#[test]
fn a_pdf_has_its_pages_font_and_a_sound_cross_reference() {
    let pages = [sample(), sample()];
    let bytes = pdf::write(
        &pages,
        &pdf::Info {
            title: "Test House".into(),
            author: "Someone".into(),
            created: "20261224080000".into(),
        },
    );
    let text = String::from_utf8_lossy(&bytes);
    assert!(bytes.starts_with(b"%PDF-1.7"));
    assert!(text.trim_end().ends_with("%%EOF"));
    assert_eq!(text.matches("/Type /Page ").count(), 2);
    assert!(text.contains("/Count 2"));
    assert!(
        text.contains("/MediaBox [0 0 1190.551 841.89]"),
        "A3 in points"
    );
    assert!(text.contains("/FontFile2"));
    assert!(text.contains("/Subtype /CIDFontType2"));
    assert!(text.contains("/ToUnicode"));

    // startxref points at the table, and every offset there at its object.
    let start: usize = text
        .rsplit("startxref")
        .next()
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .expect("startxref");
    assert!(bytes[start..].starts_with(b"xref"));
    let table = String::from_utf8_lossy(&bytes[start..]);
    for (id, line) in table
        .lines()
        .skip(3)
        .take_while(|l| l.ends_with(" n "))
        .enumerate()
    {
        let at: usize = line[..10].parse().expect("offset");
        let head = format!("{} 0 obj", id + 1);
        assert!(
            bytes[at..].starts_with(head.as_bytes()),
            "object {}",
            id + 1
        );
    }
}

#[test]
fn pdf_streams_unpack_to_the_drawing() {
    use std::io::Read as _;
    let bytes = pdf::write(&[sample()], &pdf::Info::default());
    // The page's content is the last stream.
    let marker = b">>\nstream\n";
    let start = bytes
        .windows(marker.len())
        .rposition(|w| w == marker)
        .expect("a stream")
        + marker.len();
    let end = start
        + bytes[start..]
            .windows(10)
            .position(|w| w == b"\nendstream")
            .expect("its end");
    let mut content = String::new();
    flate2::read::ZlibDecoder::new(&bytes[start..end])
        .read_to_string(&mut content)
        .expect("deflated");
    assert!(content.contains(" re") || content.contains(" m\n"));
    assert!(
        content.contains("[5.669 2.835] 0 d"),
        "dashed 2 mm on, 1 mm off"
    );
    assert!(content.contains("/F1"));
    assert!(content.contains("2 Tr"), "bold text");
    // Turned text: a rotation in its matrix.
    assert!(content.contains("q 0 1 -1 0"), "{content}");
}

#[test]
fn numbers_are_short_and_never_negative_zero() {
    assert_eq!(pdf::number_for_tests(1.0), "1");
    assert_eq!(pdf::number_for_tests(-0.0001), "0");
    assert_eq!(pdf::number_for_tests(2.5), "2.5");
    assert_eq!(pdf::number_for_tests(f32::NAN), "0");
}

#[test]
fn svg_is_measured_in_millimetres_and_escapes_its_text() {
    let svg = svg::write(&sample(), "Plan & <levels>");
    assert!(svg.contains("width=\"420mm\" height=\"297mm\" viewBox=\"0 0 420 297\""));
    assert!(svg.contains("<title>Plan &amp; &lt;levels&gt;</title>"));
    assert!(svg.contains("Kitchen 12.5 m² &amp; &lt;Hall&gt;"));
    assert!(svg.contains("stroke-dasharray=\"2 1\""));
    assert!(svg.contains("text-anchor=\"middle\""));
    assert!(svg.contains("rotate(-90 100 100)"));
    assert!(svg.contains("font-weight=\"600\""));
    assert!(svg.contains("fill=\"#333333\""), "grey 0.2");
    assert!(svg.trim_end().ends_with("</svg>"));
}

#[test]
fn extent_covers_lines_and_text() {
    let (low, high) = sample().extent().expect("drawn");
    assert_eq!(low, Vec2::splat(10.0));
    assert_eq!(high, Vec2::new(410.0, 287.0));
}

#[test]
fn lines_break_behind_text_and_outlines_stay_whole() {
    let mut page = Page::new(100.0, 100.0);
    // A level line under nothing, a dimension line through a label, and
    // a tag's outline round its mark.
    page.line(Vec2::new(10.0, 80.0), Vec2::new(90.0, 80.0), 0.15, 0.0);
    page.line(Vec2::new(10.0, 50.0), Vec2::new(90.0, 50.0), 0.15, 0.0);
    page.polyline(
        rectangle(Vec2::new(45.0, 20.0), Vec2::new(55.0, 30.0)),
        true,
        0.25,
        0.0,
        None,
    );
    page.text(Vec2::new(50.0, 51.0), "10.85 m", 2.5, Align::Centre);
    page.text(Vec2::new(50.0, 26.0), "D1", 2.5, Align::Centre);
    page.break_lines_behind_text();
    let strokes: Vec<(&Vec<Vec2>, bool)> = page
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Stroke { points, closed, .. } => Some((points, *closed)),
            _ => None,
        })
        .collect();
    assert_eq!(strokes.len(), 4, "{strokes:?}");
    let through: Vec<&Vec<Vec2>> = strokes
        .iter()
        .filter(|(p, _)| p[0].y == 50.0)
        .map(|(p, _)| *p)
        .collect();
    assert_eq!(through.len(), 2, "broken in two");
    let width = font::width("10.85 m", 2.5, false);
    assert!(through[0][1].x < 50.0 - width / 2.0);
    assert!(through[1][0].x > 50.0 + width / 2.0);
    assert!(strokes.iter().any(|(p, _)| p[0].y == 80.0 && p.len() == 2));
    assert!(strokes.iter().any(|(_, closed)| *closed), "outline whole");
    assert_eq!(page.items.len(), 6);
}

#[test]
fn a_line_crossing_text_stops_well_clear_of_it() {
    let mut page = Page::new(100.0, 100.0);
    // A section line straight down through a dimension's figure.
    page.line(Vec2::new(50.0, 10.0), Vec2::new(50.0, 90.0), 0.5, 0.0);
    page.text(Vec2::new(50.0, 50.0), "10.85 m", 2.5, Align::Centre);
    page.break_lines_behind_text();
    let ends: Vec<f32> = page
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Stroke { points, .. } => Some(points.clone()),
            _ => None,
        })
        .flat_map(|points| [points[0].y, points[points.len() - 1].y])
        .collect();
    assert_eq!(ends.len(), 4, "broken in two: {ends:?}");
    // The text's top is 0.74 × 2.5 above its baseline (y grows down) and
    // its bottom 0.22 × 2.5 below: 1.5 mm clear past both.
    let (top, bottom) = (50.0 - 2.5 * 0.74, 50.0 + 2.5 * 0.22);
    assert!((ends[1] - (top - 1.5)).abs() < 1e-3, "{ends:?}");
    assert!((ends[2] - (bottom + 1.5)).abs() < 1e-3, "{ends:?}");
}
