//! Math written as text: what a number box's typed math (`2*4+1`) and a
//! sketch's formulas (`Width / 2 - Wall`) work out. Numbers (`1.5`,
//! `2,5`, `1e3`), `+ - * / ^` (also `×`, `÷` and `−`), brackets, `pi`,
//! and `sqrt abs round floor ceil sin cos tan` (in degrees, as the
//! editor's angles are); any other name is looked up (a parameter).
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

/// Works out `text`, looking any other name up with `lookup`.
pub fn evaluate_with(text: &str, lookup: &dyn Fn(&str) -> Option<f64>) -> Result<f64, Problem> {
    let tokens = tokens(text, lookup)?;
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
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
                out.push(Token::Number(number.parse().map_err(|_| Problem::NotMath)?));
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
            _ if c.is_alphabetic() || c == '_' => {
                let mut name = String::new();
                while let Some(&c) = chars
                    .peek()
                    .filter(|c| c.is_alphanumeric() || **c == '_')
                {
                    name.push(c);
                    chars.next();
                }
                match Function::named(&name) {
                    Some(function) => out.push(Token::Name(function)),
                    None => match lookup(&name) {
                        Some(value) => out.push(Token::Named(value)),
                        None => return Err(Problem::Unknown(name)),
                    },
                }
            }
            _ => return Err(Problem::NotMath),
        }
    }
    Ok(out)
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
                Some(Token::Open | Token::Name(_) | Token::Named(_)) => value *= self.signed()?,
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
            Token::Op(_) | Token::Close => None,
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
    }
}
