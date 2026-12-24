//! A page written as an SVG file: one drawing, measured in millimetres,
//! that opens in a browser or a vector editor. Text names Inter (with
//! sans-serif after it) so it stays editable text.

use std::fmt::Write as _;

use axcenity_render::glam::Vec2;

use super::{Align, Item, Page};

/// `page` as the text of an SVG file, titled `title`.
pub(crate) fn write(page: &Page, title: &str) -> String {
    let (w, h) = (number(page.size.x), number(page.size.y));
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" \
         viewBox=\"0 0 {w} {h}\">\n<title>{}</title>\n\
         <rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n\
         <g stroke-linecap=\"round\" stroke-linejoin=\"round\">\n",
        escape(title)
    );
    for item in &page.items {
        match item {
            Item::Fill { points, grey } => {
                let _ = writeln!(
                    out,
                    "<polygon points=\"{}\" fill=\"{}\"/>",
                    points_of(points),
                    colour(*grey)
                );
            }
            Item::Stroke {
                points,
                closed,
                width,
                grey,
                dash,
            } => {
                let shape = if *closed { "polygon" } else { "polyline" };
                let dashes = dash
                    .map(|[on, off]| {
                        format!(" stroke-dasharray=\"{} {}\"", number(on), number(off))
                    })
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    "<{shape} points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{dashes}/>",
                    points_of(points),
                    colour(*grey),
                    number(*width)
                );
            }
            Item::Text(text) => {
                let anchor = match text.align {
                    Align::Left => "start",
                    Align::Centre => "middle",
                    Align::Right => "end",
                };
                let turn = if text.angle.abs() > 1e-4 {
                    format!(
                        " transform=\"rotate({} {} {})\"",
                        number(text.angle.to_degrees()),
                        number(text.at.x),
                        number(text.at.y)
                    )
                } else {
                    String::new()
                };
                let weight = if text.bold {
                    " font-weight=\"600\""
                } else {
                    ""
                };
                let _ = writeln!(
                    out,
                    "<text x=\"{}\" y=\"{}\" font-family=\"Inter, sans-serif\" font-size=\"{}\" \
                     text-anchor=\"{anchor}\" fill=\"{}\"{weight}{turn}>{}</text>",
                    number(text.at.x),
                    number(text.at.y),
                    number(text.size),
                    colour(text.grey),
                    escape(&text.text)
                );
            }
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
}

fn points_of(points: &[Vec2]) -> String {
    points
        .iter()
        .map(|p| format!("{},{}", number(p.x), number(p.y)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A grey (0 black, 1 white) as an SVG colour.
fn colour(grey: f32) -> String {
    let level = (grey.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{level:02x}{level:02x}{level:02x}")
}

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

/// `text` with XML's special characters written as entities.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' => {}
            c => out.push(c),
        }
    }
    out
}
