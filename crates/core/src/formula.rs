//! Math written as text: what a number box's typed math (`2*4+1`) and a
//! sketch's formulas (`Width / 2 - Wall`) work out. Numbers (`1.5`,
//! `2,5`, `1e3`), `+ - * / ^` (also `×`, `÷` and `−`), brackets, `pi`,
//! and `sqrt abs round floor ceil sin cos tan` (in degrees, as the
//! editor's angles are), lengths with units (`2m`, `30 cm`, `6ft`, `4"`,
//! worked out into world units, `crate::units`); any other name is looked
//! up (a parameter). A name that is a unit can't be a parameter.
//! Spaces, a thousands gap and a trailing `°` are ignored. A number
//! right before a bracket or a name multiplies it (`2pi`, `2(3+1)`).

/// Why text couldn't be worked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A name that's neither a function nor a known parameter.
    Unknown(String),
    /// Not math, or a result that isn't a finite number (such as `1/0`).
    NotMath,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::Unknown(name) => write!(f, "there's no parameter named {name}"),
            Problem::NotMath => write!(f, "it isn't math that works out to a number"),
        }
    }
}

/// Works out `text`, with no names but the functions and `pi`. `None`
/// for anything else.
pub fn evaluate(text: &str) -> Option<f64> {
    evaluate_with(text, &|_| None).ok()
}

/// Whether `text` names a length unit anywhere (`2m`, `6'`, `3u`), so a
/// box that shows lengths in a unit knows a bare number from a typed one.
pub fn names_a_unit(text: &str) -> bool {
    tokens(text, &|_| None)
        .is_ok_and(|tokens| tokens.iter().any(|token| matches!(token, Token::Unit(_))))
}

/// Works out `text`, looking any other name up with `lookup`.
pub fn evaluate_with(text: &str, lookup: &dyn Fn(&str) -> Option<f64>) -> Result<f64, Problem> {
    let tokens = tokens(text, lookup)?;
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        after_unit: false,
    };
    let value = parser.sum().ok_or(Problem::NotMath)?;
    if parser.at == tokens.len() && value.is_finite() {
        Ok(value)
    } else {
        Err(Problem::NotMath)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f64),
    Op(char),
    Open,
    Close,
    Name(Function),
    /// A length's unit after it, as units per one of it.
    Unit(f64),
    /// A parameter's value, looked up by its name.
    Named(f64),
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

fn tokens(text: &str, lookup: &dyn Fn(&str) -> Option<f64>) -> Result<Vec<Token>, Problem> {
    let chars: Vec<char> = text.chars().collect();
    let digit = |at: usize| chars.get(at).is_some_and(char::is_ascii_digit);
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        match c {
            _ if c.is_whitespace() || c == '°' => at += 1,
            '0'..='9' | '.' | ',' => {
                let mut number = String::new();
                while let Some(&c) = chars.get(at) {
                    match c {
                        '0'..='9' | '.' => number.push(c),
                        // A decimal comma, as many languages write it.
                        ',' => number.push('.'),
                        // An exponent, `1e3` or `2.5e-2`.
                        'e' | 'E' if !number.contains('e') && !letter_follows(&chars, at) => {
                            number.push('e');
                            at += 1;
                            if let Some(&sign @ ('+' | '-')) = chars.get(at) {
                                number.push(sign);
                                at += 1;
                            }
                            continue;
                        }
                        // A thousands gap: a space before exactly three
                        // digits, `1 000`, so `6 1/2` stays two numbers.
                        _ if c.is_whitespace()
                            && digit(at + 1)
                            && digit(at + 2)
                            && digit(at + 3)
                            && !digit(at + 4)
                            && chars.get(at + 4) != Some(&'/') => {}
                        _ => break,
                    }
                    at += 1;
                }
                let mut value: f64 = number.parse().map_err(|_| Problem::NotMath)?;
                // A mixed number, `6 1/2`: the fraction is part of it.
                if let Some((fraction, next)) = mixed_fraction(&chars, at) {
                    value += fraction;
                    at = next;
                }
                out.push(Token::Number(value));
            }
            '+' | '-' | '*' | '/' | '^' => {
                out.push(Token::Op(c));
                at += 1;
            }
            '−' => {
                out.push(Token::Op('-'));
                at += 1;
            }
            '×' => {
                out.push(Token::Op('*'));
                at += 1;
            }
            '÷' => {
                out.push(Token::Op('/'));
                at += 1;
            }
            '(' => {
                out.push(Token::Open);
                at += 1;
            }
            ')' => {
                out.push(Token::Close);
                at += 1;
            }
            '\'' | '"' | '′' | '″' => {
                out.push(Token::Unit(
                    crate::units::suffix_factor(&c.to_string()).ok_or(Problem::NotMath)?,
                ));
                at += 1;
            }
            _ if c.is_alphabetic() || c == '_' => {
                let mut name = String::new();
                while let Some(&c) = chars.get(at).filter(|c| c.is_alphanumeric() || **c == '_') {
                    name.push(c);
                    at += 1;
                }
                // A function, then a unit, then a parameter.
                out.push(if let Some(function) = Function::named(&name) {
                    Token::Name(function)
                } else if let Some(factor) = crate::units::suffix_factor(&name) {
                    Token::Unit(factor)
                } else if let Some(value) = lookup(&name) {
                    Token::Named(value)
                } else {
                    return Err(Problem::Unknown(name));
                });
            }
            _ => return Err(Problem::NotMath),
        }
    }
    Ok(out)
}

/// Whether the `e` at `at` begins a word (such as `feet`), not an exponent.
fn letter_follows(chars: &[char], at: usize) -> bool {
    chars.get(at + 1).is_some_and(|c| c.is_alphabetic())
}

/// The fraction of a mixed number after the whole part ends at `at` (`6`
/// then ` 1/2`): its value and where it ends, if spaces then digits, `/`
/// and digits come next.
fn mixed_fraction(chars: &[char], at: usize) -> Option<(f64, usize)> {
    let mut at = at;
    if !chars.get(at)?.is_whitespace() {
        return None;
    }
    while chars.get(at).is_some_and(|c| c.is_whitespace()) {
        at += 1;
    }
    let whole = |from: usize| {
        let to = (from..).find(|&i| !chars.get(i).is_some_and(char::is_ascii_digit))?;
        let digits: String = chars[from..to].iter().collect();
        (to > from).then(|| (digits.parse::<f64>().ok(), to))
    };
    let (top, slash) = whole(at)?;
    if chars.get(slash) != Some(&'/') {
        return None;
    }
    let (bottom, end) = whole(slash + 1)?;
    if chars.get(end).is_some_and(|c| *c == '.' || *c == ',') {
        return None;
    }
    let (top, bottom) = (top?, bottom?);
    (bottom != 0.0).then_some((top / bottom, end))
}

/// Recursive descent: `sum` of `product`s of `signed` `power`s of `atom`s.
struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    /// Whether the last product ended with a unit, so a number right after
    /// it is the next length to add (`5' 6"`).
    after_unit: bool,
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
        // What the last term added, so a length right after it takes its
        // sign: `-3' 5"` is minus 3 feet 5 inches, as lengths are written.
        let mut last = value;
        loop {
            match self.peek() {
                Some(Token::Op(op @ ('+' | '-'))) => {
                    self.at += 1;
                    let right = self.product()?;
                    last = if op == '+' { right } else { -right };
                    value += last;
                }
                // `5' 6"`: lengths one after another add up.
                Some(Token::Number(_) | Token::Open) if self.after_unit => {
                    let next = self.product()?;
                    last = if last < 0.0 { -next } else { next };
                    value += last;
                }
                _ => return Some(value),
            }
        }
    }

    fn product(&mut self) -> Option<f64> {
        self.after_unit = false;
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
                Some(Token::Open | Token::Name(_) | Token::Named(_)) if !self.after_unit => {
                    value *= self.signed()?
                }
                // `2m`, `1/2"`: the unit of everything before it.
                Some(Token::Unit(factor)) if !self.after_unit => {
                    self.at += 1;
                    value *= factor;
                    self.after_unit = true;
                }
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
            Token::Number(value) | Token::Named(value) => Some(value),
            Token::Open => {
                let value = self.sum()?;
                (self.next()? == Token::Close).then_some(value)
            }
            Token::Name(Function::Pi) => Some(std::f64::consts::PI),
            Token::Name(function) => Some(function.of(self.power()?)),
            Token::Op(_) | Token::Close | Token::Unit(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_looked_up_and_unknown_ones_named() {
        let lookup = |name: &str| match name {
            "Width" => Some(8.0),
            "wall_2" => Some(0.5),
            _ => None,
        };
        assert_eq!(evaluate_with("Width / 2 - wall_2", &lookup), Ok(3.5));
        assert_eq!(evaluate_with("2Width", &lookup), Ok(16.0));
        assert_eq!(evaluate_with("sqrt(Width*2)", &lookup), Ok(4.0));
        assert_eq!(
            evaluate_with("Widht + 1", &lookup),
            Err(Problem::Unknown("Widht".to_owned()))
        );
        assert_eq!(evaluate_with("Width +", &lookup), Err(Problem::NotMath));
        assert_eq!(evaluate("Width"), None);
        assert_eq!(evaluate("2pi"), Some(std::f64::consts::TAU));
        // Units still come before parameters.
        let metre = crate::units::UNITS_PER_METRE;
        let got = evaluate_with("Width + 1m", &lookup).unwrap();
        assert!((got - (8.0 + metre)).abs() < 1e-9, "{got}");
    }
}
