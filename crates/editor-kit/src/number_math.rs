//! Math typed into number boxes (`docs/editor/transforms.md`, "Typing
//! math"): `2*4+1` is worked out to 9, and `+=5`, `-=5`, `*=2`, `/=2` (or a
//! bare `*2`, `/2`) change the value the box had, so with several objects
//! selected each one's own value changes.
//!
//! [`add`] puts a `DragValue` in with this parser. It applies what was typed
//! on Enter or a click away, not at each key, so half-typed math (`10+`)
//! never reaches the value, and `+=5` is worked out from the value the box
//! had when typing began, however often egui parses the text.

use std::cell::Cell;

use eframe::egui;

/// A value typed into a number box: a new value, or a change to the one
/// it had (`-=` is [`Change::Add`] of the negative).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Set(f64),
    Add(f64),
    Multiply(f64),
    /// Never by 0: [`parse`] refuses `/=0`.
    Divide(f64),
}

impl Change {
    /// The value `current` becomes.
    pub fn apply(self, current: f64) -> f64 {
        match self {
            Change::Set(value) => value,
            Change::Add(amount) => current + amount,
            Change::Multiply(factor) => current * factor,
            Change::Divide(divisor) => current / divisor,
        }
    }

    /// Whether this changes each value by itself rather than setting one
    /// value for all.
    pub fn is_relative(self) -> bool {
        !matches!(self, Change::Set(_))
    }
}

/// Reads what was typed into a number box: math to work out (a
/// [`Change::Set`]), or `+=`, `-=`, `*=`, `/=` (also `×=`, `÷=`, a bare
/// `*`, `/`, `×` or `÷` in front) and math for a change to the current
/// value. `None` when it isn't a number (the box keeps its value).
pub fn parse(text: &str) -> Option<Change> {
    let text = text.trim();
    let mut chars = text.chars();
    let first = chars.next()?;
    let rest = chars.as_str();
    let (op, amount) = match first {
        '+' | '-' | '−' | '*' | '/' | '×' | '÷' if rest.starts_with('=') => (first, &rest[1..]),
        // A bare `*2` or `/2` can't be a value, so it's a change; `+5` and
        // `-5` are values.
        '*' | '/' | '×' | '÷' => (first, rest),
        _ => return evaluate(text).map(Change::Set),
    };
    let amount = evaluate(amount)?;
    Some(match op {
        '+' => Change::Add(amount),
        '-' | '−' => Change::Add(-amount),
        '*' | '×' => Change::Multiply(amount),
        _ if amount == 0.0 => return None,
        _ => Change::Divide(amount),
    })
}

/// Works out typed math: numbers (`1.5`, `2,5`, `1e3`), `+ - * / ^`
/// (also `×`, `÷` and `−`), brackets, `pi`, and `sqrt abs round floor ceil
/// sin cos tan` (in degrees, as the editor's angles are). Spaces, a
/// thousands gap and a trailing `°` are ignored. `None` for anything else,
/// or a result that isn't a finite number (such as `1/0`).
pub fn evaluate(text: &str) -> Option<f64> {
    let tokens = tokens(text)?;
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
    };
    let value = parser.sum()?;
    (parser.at == tokens.len() && value.is_finite()).then_some(value)
}

/// Adds `drag` (made over a number whose value is `current`) with typed
/// math. Returns its response and, on the frame typed text was applied,
/// what was typed, so a caller with several objects selected can apply a
/// `+=` to each one's own value.
pub fn add(
    ui: &mut egui::Ui,
    drag: egui::DragValue<'_>,
    current: f64,
) -> (egui::Response, Option<Change>) {
    add_enabled(ui, true, drag, current)
}

/// [`add`], greyed out and left alone unless `enabled` (as
/// `Ui::add_enabled`, which, unlike a child `Ui`, still wraps in a row).
pub fn add_enabled(
    ui: &mut egui::Ui,
    enabled: bool,
    drag: egui::DragValue<'_>,
    current: f64,
) -> (egui::Response, Option<Change>) {
    // A `DragValue` takes the next automatic ID (egui's `drag_value.rs`).
    let id = ui.next_auto_id();
    let base_id = id.with("typed math base");
    let focused = ui.memory(|m| m.has_focus(id));
    let stored: Option<f64> = ui.data(|d| d.get_temp(base_id));
    // egui parses the text again the frame after it's applied (when focus
    // is lost), so a change is worked out from the value at the start.
    let base = stored.unwrap_or(current);
    if focused && stored.is_none() {
        ui.data_mut(|d| d.insert_temp(base_id, current));
    }
    let typed = Cell::new(None);
    let drag = drag.update_while_editing(false).custom_parser(|text| {
        let change = parse(text)?;
        let value = change.apply(base);
        value.is_finite().then(|| {
            typed.set(Some(change));
            value
        })
    });
    let response = ui.add_enabled(enabled, drag);
    if !focused && stored.is_some() {
        ui.data_mut(|d| d.remove_temp::<f64>(base_id));
    }
    let typed = typed.get().filter(|_| response.changed());
    (response, typed)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f64),
    Op(char),
    Open,
    Close,
    Name(Function),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Function {
    Pi,
    Sqrt,
    Abs,
    Round,
    Floor,
    Ceil,
    Sin,
    Cos,
    Tan,
}

impl Function {
    fn named(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "pi" | "π" => Self::Pi,
            "sqrt" => Self::Sqrt,
            "abs" => Self::Abs,
            "round" => Self::Round,
            "floor" => Self::Floor,
            "ceil" => Self::Ceil,
            "sin" => Self::Sin,
            "cos" => Self::Cos,
            "tan" => Self::Tan,
            _ => return None,
        })
    }

    fn of(self, x: f64) -> f64 {
        match self {
            Self::Pi => std::f64::consts::PI,
            Self::Sqrt => x.sqrt(),
            Self::Abs => x.abs(),
            Self::Round => x.round(),
            Self::Floor => x.floor(),
            Self::Ceil => x.ceil(),
            Self::Sin => x.to_radians().sin(),
            Self::Cos => x.to_radians().cos(),
            Self::Tan => x.to_radians().tan(),
        }
    }
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            _ if c.is_whitespace() || c == '°' => {
                chars.next();
            }
            '0'..='9' | '.' | ',' => {
                let mut number = String::new();
                while let Some(&c) = chars.peek() {
                    match c {
                        '0'..='9' | '.' => number.push(c),
                        // A decimal comma, as many languages write it.
                        ',' => number.push('.'),
                        // An exponent, `1e3` or `2.5e-2`.
                        'e' | 'E' if !number.contains('e') => {
                            number.push('e');
                            chars.next();
                            if let Some(&sign @ ('+' | '-')) = chars.peek() {
                                number.push(sign);
                                chars.next();
                            }
                            continue;
                        }
                        // A thousands gap, `1 000`.
                        _ if c.is_whitespace() => {}
                        _ => break,
                    }
                    chars.next();
                }
                out.push(Token::Number(number.parse().ok()?));
            }
            '+' | '-' | '*' | '/' | '^' => {
                out.push(Token::Op(c));
                chars.next();
            }
            '−' => {
                out.push(Token::Op('-'));
                chars.next();
            }
            '×' => {
                out.push(Token::Op('*'));
                chars.next();
            }
            '÷' => {
                out.push(Token::Op('/'));
                chars.next();
            }
            '(' => {
                out.push(Token::Open);
                chars.next();
            }
            ')' => {
                out.push(Token::Close);
                chars.next();
            }
            _ if c.is_alphabetic() => {
                let mut name = String::new();
                while let Some(&c) = chars.peek().filter(|c| c.is_alphabetic()) {
                    name.push(c);
                    chars.next();
                }
                out.push(Token::Name(Function::named(&name)?));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Recursive descent: `sum` of `product`s of `signed` `power`s of `atom`s.
struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.at).copied()
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.peek();
        self.at += 1;
        token
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        while let Some(Token::Op(op @ ('+' | '-'))) = self.peek() {
            self.at += 1;
            let right = self.product()?;
            value = if op == '+' {
                value + right
            } else {
                value - right
            };
        }
        Some(value)
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.signed()?;
        loop {
            match self.peek() {
                Some(Token::Op(op @ ('*' | '/'))) => {
                    self.at += 1;
                    let right = self.signed()?;
                    value = if op == '*' {
                        value * right
                    } else {
                        value / right
                    };
                }
                // `2(3+1)` and `2pi` multiply.
                Some(Token::Open | Token::Name(_)) => value *= self.signed()?,
                _ => return Some(value),
            }
        }
    }

    fn signed(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Token::Op('-')) => {
                self.at += 1;
                Some(-self.signed()?)
            }
            Some(Token::Op('+')) => {
                self.at += 1;
                self.signed()
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if self.peek() == Some(Token::Op('^')) {
            self.at += 1;
            // Right to left: 2^3^2 is 2^9; -2^2 is -(2^2).
            return Some(base.powf(self.signed()?));
        }
        Some(base)
    }

    fn atom(&mut self) -> Option<f64> {
        match self.next()? {
            Token::Number(value) => Some(value),
            Token::Open => {
                let value = self.sum()?;
                (self.next()? == Token::Close).then_some(value)
            }
            Token::Name(Function::Pi) => Some(std::f64::consts::PI),
            Token::Name(function) => Some(function.of(self.power()?)),
            Token::Op(_) | Token::Close => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn close(text: &str, expected: f64) {
        let value = evaluate(text).unwrap_or_else(|| panic!("{text:?} didn't evaluate"));
        assert!(
            (value - expected).abs() < 1e-9,
            "{text:?} gave {value}, not {expected}"
        );
    }

    #[test]
    fn plain_numbers_read_as_before() {
        close("12", 12.0);
        close(" 1.25 ", 1.25);
        close("-3.5", -3.5);
        close("−3.5", -3.5);
        close("1 234 567", 1_234_567.0);
        close("2,5", 2.5);
        close("1e3", 1000.0);
        close("2.5e-2", 0.025);
        close("45°", 45.0);
    }

    #[test]
    fn math_follows_the_usual_order() {
        close("2+3*4", 14.0);
        close("(2+3)*4", 20.0);
        close("10-4-3", 3.0);
        close("100/10/5", 2.0);
        close("2^3^2", 512.0);
        close("-2^2", -4.0);
        close("2*-3", -6.0);
        close("10 × 2 ÷ 4 − 1", 4.0);
        close("2(3+1)", 8.0);
        close("2pi", std::f64::consts::TAU);
        close("sqrt(16) + abs(-2)", 6.0);
        close("sin 30", 0.5);
        close("cos(60)", 0.5);
        close("round(2.6)+floor(2.6)+ceil(2.1)", 8.0);
    }

    #[test]
    fn what_isnt_math_is_refused() {
        for text in ["", "10+", "(1+2", "1+2)", "abc", "1/0", "1..2", "sqrt", "+"] {
            assert_eq!(evaluate(text), None, "{text:?}");
        }
    }

    #[test]
    fn changes_to_the_current_value() {
        assert_eq!(parse("+=5"), Some(Change::Add(5.0)));
        assert_eq!(parse(" -= 2*3 "), Some(Change::Add(-6.0)));
        assert_eq!(parse("*=2"), Some(Change::Multiply(2.0)));
        assert_eq!(parse("/=4"), Some(Change::Divide(4.0)));
        assert_eq!(parse("×=3"), Some(Change::Multiply(3.0)));
        assert_eq!(parse("*2"), Some(Change::Multiply(2.0)));
        assert_eq!(parse("/2"), Some(Change::Divide(2.0)));
        // `+5` and `-5` are values, not changes.
        assert_eq!(parse("+5"), Some(Change::Set(5.0)));
        assert_eq!(parse("-5"), Some(Change::Set(-5.0)));
        assert_eq!(parse("4+1"), Some(Change::Set(5.0)));
        assert_eq!(parse("/=0"), None);
        assert_eq!(parse("+="), None);

        assert_eq!(Change::Add(-6.0).apply(10.0), 4.0);
        assert_eq!(Change::Multiply(2.0).apply(10.0), 20.0);
        assert_eq!(Change::Divide(4.0).apply(10.0), 2.5);
        assert_eq!(Change::Set(3.0).apply(10.0), 3.0);
        assert!(Change::Add(1.0).is_relative() && !Change::Set(1.0).is_relative());
    }

    /// One frame of a box over `value`: its rect and what was typed.
    fn frame(
        ctx: &egui::Context,
        value: &mut f64,
        events: Vec<egui::Event>,
    ) -> (egui::Rect, Option<Change>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 100.0),
            )),
            events,
            ..Default::default()
        };
        let mut seen = (egui::Rect::NOTHING, None);
        crate::theme::run(ctx, input, |ui| {
            let current = *value;
            let (response, typed) = add(ui, egui::DragValue::new(value), current);
            seen = (response.rect, typed);
        });
        seen
    }

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// Clicks the box, types `text` over what it had and presses Enter,
    /// then draws a few more frames; returns each frame's typed change.
    fn type_in(ctx: &egui::Context, value: &mut f64, text: &str) -> Vec<Option<Change>> {
        let (rect, _) = frame(ctx, value, Vec::new());
        let at = rect.center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut typed = Vec::new();
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![press(true)],
            vec![press(false)],
            Vec::new(),
            vec![key(egui::Key::A, egui::Modifiers::COMMAND)],
            vec![egui::Event::Text(text.into())],
            vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ] {
            typed.push(frame(ctx, value, events).1);
        }
        typed
    }

    #[test]
    fn a_typed_change_applies_once_from_the_value_typing_began_with() {
        let ctx = crate::theme::test_context();
        let mut value = 10.0;
        let typed = type_in(&ctx, &mut value, "+=5");
        assert_eq!(value, 15.0, "added once, though egui parses the text twice");
        let reported: Vec<_> = typed.into_iter().flatten().collect();
        assert_eq!(
            reported,
            [Change::Add(5.0)],
            "reported on the frame it applied"
        );

        type_in(&ctx, &mut value, "2*(3+4)");
        assert_eq!(value, 14.0);
        type_in(&ctx, &mut value, "/2");
        assert_eq!(value, 7.0);
        // Half-typed math leaves the value as it was.
        type_in(&ctx, &mut value, "7+");
        assert_eq!(value, 7.0);
    }
}
