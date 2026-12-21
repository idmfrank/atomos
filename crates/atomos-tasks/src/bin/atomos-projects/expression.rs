//! Reconstruct a single pure expression from a bounded grammar. Never
//! concatenate model text into a script, even after a successful parse.
use super::{check, Result};

struct Parser<'a> {
    tail: &'a str,
    used_input: bool,
}

impl Parser<'_> {
    fn eat(&mut self, part: &str) -> bool {
        self.tail = self.tail.trim_start_matches(' ');
        if let Some(rest) = self.tail.strip_prefix(part) {
            self.tail = rest;
            true
        } else {
            false
        }
    }
    fn literal(&mut self) -> Result<i32> {
        self.tail = self.tail.trim_start_matches(' ');
        let n = self.tail.bytes().take_while(u8::is_ascii_digit).count();
        let value = self.tail[..n].parse::<i32>()?;
        check(value <= 1_000_000 && self.tail[..n] == value.to_string())?;
        self.tail = &self.tail[n..];
        Ok(value)
    }
    fn atom(&mut self, depth: usize) -> Result<String> {
        check(depth < 10)?;
        if self.eat("value") {
            self.used_input = true;
            return Ok("value".into());
        }
        if self.eat("-") {
            return Ok(format!("(-{})", self.atom(depth + 1)?));
        }
        if self.eat("(") {
            let inner = self.sum(depth + 1)?;
            check(self.eat(")"))?;
            return Ok(inner);
        }
        for f in ["min", "max", "abs"] {
            if self.eat(f) {
                check(self.eat("("))?;
                let left = self.sum(depth + 1)?;
                let args = if f == "abs" {
                    left
                } else {
                    check(self.eat(","))?;
                    format!("{left}, {}", self.sum(depth + 1)?)
                };
                check(self.eat(")"))?;
                return Ok(format!("{f}({args})"));
            }
        }
        Ok(self.literal()?.to_string())
    }
    fn product(&mut self, depth: usize) -> Result<String> {
        let mut left = self.atom(depth)?;
        while let Some(op) = ["*", "//", "%"].into_iter().find(|op| self.eat(op)) {
            let right = if op == "*" {
                self.atom(depth)?
            } else {
                let n = self.literal()?;
                check(n > 0)?;
                n.to_string()
            };
            left = format!("({left} {op} {right})");
        }
        Ok(left)
    }
    fn sum(&mut self, depth: usize) -> Result<String> {
        let mut left = self.product(depth)?;
        while let Some(op) = ["+", "-"].into_iter().find(|op| self.eat(op)) {
            left = format!("({left} {op} {})", self.product(depth)?);
        }
        Ok(left)
    }
}

pub(super) fn render(input: &str, numeric: bool) -> Result<String> {
    check(input.len() <= 160 && input.bytes().all(|b| b.is_ascii_graphic() || b == b' '))?;
    let mut p = Parser {
        tail: input,
        used_input: false,
    };
    let result = if numeric {
        let code = p.sum(0)?;
        check(p.used_input)?;
        code
    } else {
        check(p.eat("value"))?;
        let mut code = String::from("value");
        for _ in 0..6 {
            let Some(method) = [
                ".strip()",
                ".lower()",
                ".upper()",
                ".title()",
                ".capitalize()",
                ".swapcase()",
                "[::-1]",
                ".replace(' ', '-')",
                ".replace('-', ' ')",
            ]
            .into_iter()
            .find(|op| p.eat(op)) else {
                break;
            };
            code.push_str(method);
        }
        code
    };
    check(p.tail.trim().is_empty())?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rebuild_only_supported_expressions() {
        assert_eq!(
            render("max(0, value * 3 - 5)", true).unwrap(),
            "max(0, ((value * 3) - 5))"
        );
        assert!(render("abs(-value) // 5 % 2", true).is_ok());
        assert!(render("value.strip().title()", false).is_ok());
        for s in [
            "value ** 5",
            "value // 0",
            "value + other",
            "value; print(1)",
            "42",
            "value()",
            "value\\",
            "\nvalue",
            "value.__class__",
            "value % value",
            "value[0]",
            "value # hi",
            "min(value)",
            "value.replace('a', 'b')",
        ] {
            assert!(render(s, true).is_err() && render(s, false).is_err(), "{s}");
        }
    }
}
