//! A small spreadsheet formula evaluator for the mock workbook: numbers,
//! text, references across sheets, ranges, the usual operators and a dozen
//! functions. The engine does this in the real app; the mock needs enough of
//! it for edits to show up in the cells that depend on them.

use super::data::{Span, col_index};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Empty,
    Num(f64),
    Text(String),
    Bool(bool),
    Err(&'static str),
}

impl Value {
    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            Value::Empty => Some(0.0),
            Value::Text(t) => t.trim().parse().ok(),
            Value::Err(_) => None,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Value::Empty => String::new(),
            Value::Num(n) => general(*n),
            Value::Text(t) => t.clone(),
            Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
            Value::Err(e) => (*e).into(),
        }
    }
}

/// A number as Excel shows it with no format: ten significant digits, no
/// trailing zeros.
pub fn general(n: f64) -> String {
    if !n.is_finite() {
        return "#NUM!".into();
    }
    if n.fract() == 0.0 && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }
    let digits = 10 - (n.abs().log10().floor() as i32 + 1).clamp(-4, 10);
    let s = format!("{:.*}", digits.clamp(0, 12) as usize, n);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

// ---------------------------------------------------------------- syntax

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Cat,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Ref(Option<usize>, u32, u32),
    Range(Option<usize>, Span),
    Neg(Box<Expr>),
    Pct(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
    sheets: &'a [String],
}

/// Parses `=formula` (the text after the equals sign). `sheets` are the
/// workbook's sheet names, for references such as `Budget!B4`.
pub fn parse(src: &str, sheets: &[String]) -> Result<Expr, &'static str> {
    let mut p = Parser { s: src.as_bytes(), at: 0, sheets };
    let e = p.compare()?;
    p.skip();
    if p.at < p.s.len() {
        return Err("#NAME?");
    }
    Ok(e)
}

impl Parser<'_> {
    fn skip(&mut self) {
        while self.s.get(self.at).is_some_and(|b| b.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip();
        self.s.get(self.at).copied()
    }

    fn eat(&mut self, lit: &str) -> bool {
        self.skip();
        if self.s[self.at..].starts_with(lit.as_bytes()) {
            self.at += lit.len();
            true
        } else {
            false
        }
    }

    fn compare(&mut self) -> Result<Expr, &'static str> {
        let mut l = self.concat()?;
        loop {
            let op = if self.eat("<>") {
                Op::Ne
            } else if self.eat("<=") {
                Op::Le
            } else if self.eat(">=") {
                Op::Ge
            } else if self.eat("=") {
                Op::Eq
            } else if self.eat("<") {
                Op::Lt
            } else if self.eat(">") {
                Op::Gt
            } else {
                return Ok(l);
            };
            l = Expr::Bin(op, Box::new(l), Box::new(self.concat()?));
        }
    }

    fn concat(&mut self) -> Result<Expr, &'static str> {
        let mut l = self.additive()?;
        while self.eat("&") {
            l = Expr::Bin(Op::Cat, Box::new(l), Box::new(self.additive()?));
        }
        Ok(l)
    }

    fn additive(&mut self) -> Result<Expr, &'static str> {
        let mut l = self.term()?;
        loop {
            let op = if self.eat("+") {
                Op::Add
            } else if self.eat("-") {
                Op::Sub
            } else {
                return Ok(l);
            };
            l = Expr::Bin(op, Box::new(l), Box::new(self.term()?));
        }
    }

    fn term(&mut self) -> Result<Expr, &'static str> {
        let mut l = self.power()?;
        loop {
            let op = if self.eat("*") {
                Op::Mul
            } else if self.eat("/") {
                Op::Div
            } else {
                return Ok(l);
            };
            l = Expr::Bin(op, Box::new(l), Box::new(self.power()?));
        }
    }

    fn power(&mut self) -> Result<Expr, &'static str> {
        let mut l = self.unary()?;
        while self.eat("^") {
            l = Expr::Bin(Op::Pow, Box::new(l), Box::new(self.unary()?));
        }
        Ok(l)
    }

    fn unary(&mut self) -> Result<Expr, &'static str> {
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        if self.eat("+") {
            return self.unary();
        }
        let mut e = self.primary()?;
        while self.eat("%") {
            e = Expr::Pct(Box::new(e));
        }
        Ok(e)
    }

    fn primary(&mut self) -> Result<Expr, &'static str> {
        match self.peek() {
            None => Err("#NAME?"),
            Some(b'(') => {
                self.at += 1;
                let e = self.compare()?;
                if !self.eat(")") {
                    return Err("#NAME?");
                }
                Ok(e)
            }
            Some(b'"') => {
                self.at += 1;
                let start = self.at;
                while self.s.get(self.at).is_some_and(|b| *b != b'"') {
                    self.at += 1;
                }
                let text = String::from_utf8_lossy(&self.s[start..self.at]).into_owned();
                self.at += 1;
                Ok(Expr::Str(text))
            }
            Some(b) if b.is_ascii_digit() || b == b'.' => {
                let start = self.at;
                while self.s.get(self.at).is_some_and(|b| b.is_ascii_digit() || *b == b'.') {
                    self.at += 1;
                }
                std::str::from_utf8(&self.s[start..self.at])
                    .ok()
                    .and_then(|t| t.parse().ok())
                    .map(Expr::Num)
                    .ok_or("#NAME?")
            }
            Some(_) => self.name(),
        }
    }

    /// A function call, a boolean, or a reference with its sheet.
    fn name(&mut self) -> Result<Expr, &'static str> {
        let start = self.at;
        let mut sheet = None;
        if self.s[self.at] == b'\'' {
            self.at += 1;
            let from = self.at;
            while self.s.get(self.at).is_some_and(|b| *b != b'\'') {
                self.at += 1;
            }
            let name = String::from_utf8_lossy(&self.s[from..self.at]).into_owned();
            self.at += 1;
            if !self.eat("!") {
                return Err("#NAME?");
            }
            sheet = Some(self.sheets.iter().position(|n| *n == name).ok_or("#REF!")?);
        } else {
            while self.s.get(self.at).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'.' | b'$')) {
                self.at += 1;
            }
            if self.s.get(self.at) == Some(&b'!') {
                let name = String::from_utf8_lossy(&self.s[start..self.at]).into_owned();
                self.at += 1;
                sheet = Some(self.sheets.iter().position(|n| *n == name).ok_or("#REF!")?);
            } else if self.s.get(self.at) == Some(&b'(') {
                let name = String::from_utf8_lossy(&self.s[start..self.at]).to_ascii_uppercase();
                self.at += 1;
                let mut args = Vec::new();
                if !self.eat(")") {
                    loop {
                        args.push(self.compare()?);
                        if self.eat(")") {
                            break;
                        }
                        if !self.eat(",") {
                            return Err("#NAME?");
                        }
                    }
                }
                return Ok(Expr::Call(name, args));
            } else {
                let word = String::from_utf8_lossy(&self.s[start..self.at]).to_ascii_uppercase();
                match word.as_str() {
                    "TRUE" => return Ok(Expr::Bool(true)),
                    "FALSE" => return Ok(Expr::Bool(false)),
                    _ => {
                        self.at = start;
                    }
                }
            }
        }
        let first = self.cell_ref()?;
        if self.s.get(self.at) == Some(&b':') {
            self.at += 1;
            let second = self.cell_ref()?;
            let span = Span {
                row0: first.0.min(second.0),
                col0: first.1.min(second.1),
                row1: first.0.max(second.0),
                col1: first.1.max(second.1),
            };
            return Ok(Expr::Range(sheet, span));
        }
        Ok(Expr::Ref(sheet, first.0, first.1))
    }

    /// `B4`, `$B$4`: the row and column.
    fn cell_ref(&mut self) -> Result<(u32, u32), &'static str> {
        if self.s.get(self.at) == Some(&b'$') {
            self.at += 1;
        }
        let from = self.at;
        while self.s.get(self.at).is_some_and(u8::is_ascii_alphabetic) {
            self.at += 1;
        }
        let letters = String::from_utf8_lossy(&self.s[from..self.at]).into_owned();
        if self.s.get(self.at) == Some(&b'$') {
            self.at += 1;
        }
        let digits = self.at;
        while self.s.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        let col = col_index(&letters).ok_or("#NAME?")?;
        let row: u32 = std::str::from_utf8(&self.s[digits..self.at]).ok().and_then(|t| t.parse().ok()).ok_or("#NAME?")?;
        if row == 0 {
            return Err("#REF!");
        }
        Ok((row - 1, col))
    }
}

// ---------------------------------------------------------------- evaluation

/// What the evaluator reads: the value of a cell, and how many sheets there are.
pub trait Cells {
    fn value(&self, sheet: usize, row: u32, col: u32) -> Value;
    /// The used rows and columns of a sheet, to keep a whole-column range short.
    fn used(&self, sheet: usize) -> (u32, u32);
}

pub fn eval(e: &Expr, here: usize, cells: &dyn Cells) -> Value {
    match e {
        Expr::Num(n) => Value::Num(*n),
        Expr::Str(s) => Value::Text(s.clone()),
        Expr::Bool(b) => Value::Bool(*b),
        Expr::Ref(s, r, c) => cells.value(s.unwrap_or(here), *r, *c),
        Expr::Range(..) => Value::Err("#VALUE!"),
        Expr::Neg(x) => match eval(x, here, cells).num() {
            Some(n) => Value::Num(-n),
            None => Value::Err("#VALUE!"),
        },
        Expr::Pct(x) => match eval(x, here, cells).num() {
            Some(n) => Value::Num(n / 100.0),
            None => Value::Err("#VALUE!"),
        },
        Expr::Bin(op, a, b) => binary(*op, eval(a, here, cells), eval(b, here, cells)),
        Expr::Call(name, args) => call(name, args, here, cells),
    }
}

fn binary(op: Op, a: Value, b: Value) -> Value {
    if let Value::Err(e) = a {
        return Value::Err(e);
    }
    if let Value::Err(e) = b {
        return Value::Err(e);
    }
    match op {
        Op::Cat => Value::Text(format!("{}{}", a.text(), b.text())),
        Op::Eq | Op::Ne | Op::Lt | Op::Gt | Op::Le | Op::Ge => {
            let ord = match (&a, &b) {
                (Value::Text(x), Value::Text(y)) => x.to_lowercase().cmp(&y.to_lowercase()),
                _ => match (a.num(), b.num()) {
                    (Some(x), Some(y)) => x.total_cmp(&y),
                    _ => a.text().cmp(&b.text()),
                },
            };
            use std::cmp::Ordering::*;
            Value::Bool(match op {
                Op::Eq => ord == Equal,
                Op::Ne => ord != Equal,
                Op::Lt => ord == Less,
                Op::Gt => ord == Greater,
                Op::Le => ord != Greater,
                _ => ord != Less,
            })
        }
        _ => {
            let (Some(x), Some(y)) = (a.num(), b.num()) else { return Value::Err("#VALUE!") };
            match op {
                Op::Add => Value::Num(x + y),
                Op::Sub => Value::Num(x - y),
                Op::Mul => Value::Num(x * y),
                Op::Div if y == 0.0 => Value::Err("#DIV/0!"),
                Op::Div => Value::Num(x / y),
                _ => Value::Num(x.powf(y)),
            }
        }
    }
}

/// The values of one argument: a range gives every cell of it.
fn flatten(e: &Expr, here: usize, cells: &dyn Cells, out: &mut Vec<Value>) {
    match e {
        Expr::Range(s, span) => {
            let sheet = s.unwrap_or(here);
            let (used_r, used_c) = cells.used(sheet);
            let (r1, c1) = (span.row1.min(used_r.saturating_sub(1)), span.col1.min(used_c.saturating_sub(1)));
            for r in span.row0..=r1 {
                for c in span.col0..=c1 {
                    out.push(cells.value(sheet, r, c));
                }
            }
        }
        other => out.push(eval(other, here, cells)),
    }
}

fn call(name: &str, args: &[Expr], here: usize, cells: &dyn Cells) -> Value {
    let mut all = Vec::new();
    for a in args {
        flatten(a, here, cells, &mut all);
    }
    if let Some(Value::Err(e)) = all.iter().find(|v| matches!(v, Value::Err(_))) {
        return Value::Err(e);
    }
    // Numbers of the cells a range holds: text and blanks are left out.
    let numbers = || -> Vec<f64> {
        all.iter().filter_map(|v| if let Value::Num(n) = v { Some(*n) } else { None }).collect()
    };
    match name {
        "SUM" => Value::Num(numbers().iter().sum()),
        "PRODUCT" => Value::Num(numbers().iter().product()),
        "COUNT" => Value::Num(numbers().len() as f64),
        "COUNTA" => Value::Num(all.iter().filter(|v| **v != Value::Empty).count() as f64),
        "AVERAGE" => {
            let n = numbers();
            if n.is_empty() { Value::Err("#DIV/0!") } else { Value::Num(n.iter().sum::<f64>() / n.len() as f64) }
        }
        "MIN" => numbers().into_iter().reduce(f64::min).map_or(Value::Num(0.0), Value::Num),
        "MAX" => numbers().into_iter().reduce(f64::max).map_or(Value::Num(0.0), Value::Num),
        "ABS" => all.first().and_then(Value::num).map_or(Value::Err("#VALUE!"), |n| Value::Num(n.abs())),
        "SQRT" => match all.first().and_then(Value::num) {
            Some(n) if n >= 0.0 => Value::Num(n.sqrt()),
            Some(_) => Value::Err("#NUM!"),
            None => Value::Err("#VALUE!"),
        },
        "ROUND" => match (all.first().and_then(Value::num), all.get(1).and_then(Value::num)) {
            (Some(n), Some(d)) => {
                let k = 10f64.powi(d as i32);
                Value::Num((n * k).round() / k)
            }
            (Some(n), None) => Value::Num(n.round()),
            _ => Value::Err("#VALUE!"),
        },
        "IF" => {
            let Some(test) = args.first().map(|a| eval(a, here, cells)) else { return Value::Err("#VALUE!") };
            let yes = match test {
                Value::Bool(b) => b,
                Value::Err(e) => return Value::Err(e),
                other => other.num().is_some_and(|n| n != 0.0),
            };
            let pick = if yes { args.get(1) } else { args.get(2) };
            pick.map_or(Value::Bool(yes), |e| eval(e, here, cells))
        }
        "AND" => Value::Bool(all.iter().all(|v| v.num().is_some_and(|n| n != 0.0))),
        "OR" => Value::Bool(all.iter().any(|v| v.num().is_some_and(|n| n != 0.0))),
        "NOT" => Value::Bool(!all.first().and_then(Value::num).is_some_and(|n| n != 0.0)),
        "CONCAT" | "CONCATENATE" => Value::Text(all.iter().map(Value::text).collect()),
        "LEN" => Value::Num(all.first().map_or(0, |v| v.text().chars().count()) as f64),
        "UPPER" => Value::Text(all.first().map(Value::text).unwrap_or_default().to_uppercase()),
        "LOWER" => Value::Text(all.first().map(Value::text).unwrap_or_default().to_lowercase()),
        _ => Value::Err("#NAME?"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Grid;
    impl Cells for Grid {
        fn value(&self, _: usize, row: u32, col: u32) -> Value {
            Value::Num(f64::from(row * 10 + col))
        }
        fn used(&self, _: usize) -> (u32, u32) {
            (10, 10)
        }
    }

    fn run(src: &str) -> Value {
        eval(&parse(src, &["A".into(), "B".into()]).expect("parses"), 0, &Grid)
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(run("1+2*3"), Value::Num(7.0));
        assert_eq!(run("(1+2)*3"), Value::Num(9.0));
        assert_eq!(run("2^3^2"), Value::Num(64.0));
        assert_eq!(run("-4+10%"), Value::Num(-3.9));
        assert_eq!(run("1/0"), Value::Err("#DIV/0!"));
    }

    #[test]
    fn ranges_and_functions() {
        // A1..B2 are 0, 1, 10, 11.
        assert_eq!(run("SUM(A1:B2)"), Value::Num(22.0));
        assert_eq!(run("AVERAGE(A1:B2)"), Value::Num(5.5));
        assert_eq!(run("MAX(A1:B2)-MIN(A1:B2)"), Value::Num(11.0));
        assert_eq!(run("IF(B2>5,\"big\",\"small\")"), Value::Text("big".into()));
        assert_eq!(run("B!C3"), Value::Num(22.0));
        assert_eq!(run("\"a\"&\"b\""), Value::Text("ab".into()));
        assert_eq!(run("ROUND(2.345,2)"), Value::Num(2.35));
    }

    #[test]
    fn numbers_print_like_excel() {
        assert_eq!(general(3.0), "3");
        assert_eq!(general(0.1 + 0.2), "0.3");
        assert_eq!(general(1234.5678), "1234.5678");
        assert_eq!(general(-0.5), "-0.5");
    }
}
