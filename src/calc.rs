//! Avaliador de expressões matemáticas (parser descendente recursivo).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AngleMode {
    Deg,
    Rad,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Func {
    Sin,
    Cos,
    Tan,
    Ln,
    Log,
    Sqrt,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok {
    Num(f64),
    Op(char),
    LParen,
    RParen,
    Func(Func),
    Const(f64),
    Pct,
    Sq,
    Fact,
}

fn tokenize(s: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == ',' || c == '.' {
            let mut num = String::new();
            let mut dot = false;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ',' || chars[i] == '.') {
                if chars[i] == ',' || chars[i] == '.' {
                    if dot {
                        return Err("Número inválido".into());
                    }
                    dot = true;
                    num.push('.');
                } else {
                    num.push(chars[i]);
                }
                i += 1;
            }
            // Notação científica: 1,5E20 / 1,5E-7
            if i < chars.len() && chars[i] == 'E' {
                num.push('e');
                i += 1;
                if i < chars.len() && (chars[i] == '-' || chars[i] == '+' || chars[i] == '−') {
                    num.push(if chars[i] == '+' { '+' } else { '-' });
                    i += 1;
                }
                let before = num.len();
                while i < chars.len() && chars[i].is_ascii_digit() {
                    num.push(chars[i]);
                    i += 1;
                }
                if num.len() == before {
                    return Err("Número inválido".into());
                }
            }
            let v: f64 = num.parse().map_err(|_| "Número inválido".to_string())?;
            out.push(Tok::Num(v));
            continue;
        }
        if c == 'π' {
            out.push(Tok::Const(std::f64::consts::PI));
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let mut name = String::new();
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                name.push(chars[i]);
                i += 1;
            }
            out.push(match name.as_str() {
                "sin" => Tok::Func(Func::Sin),
                "cos" => Tok::Func(Func::Cos),
                "tan" => Tok::Func(Func::Tan),
                "ln" => Tok::Func(Func::Ln),
                "log" => Tok::Func(Func::Log),
                "sqrt" => Tok::Func(Func::Sqrt),
                "e" => Tok::Const(std::f64::consts::E),
                "pi" => Tok::Const(std::f64::consts::PI),
                _ => return Err(format!("Desconhecido: {name}")),
            });
            continue;
        }
        out.push(match c {
            '+' => Tok::Op('+'),
            '-' | '−' => Tok::Op('-'),
            '*' | '×' => Tok::Op('*'),
            '/' | '÷' => Tok::Op('/'),
            '^' => Tok::Op('^'),
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            '%' => Tok::Pct,
            '²' => Tok::Sq,
            '!' => Tok::Fact,
            '√' => Tok::Func(Func::Sqrt),
            _ => return Err(format!("Caractere inválido: {c}")),
        });
        i += 1;
    }
    Ok(out)
}

type R = Result<f64, String>;

struct Parser<'a> {
    t: &'a [Tok],
    i: usize,
    angle: AngleMode,
}

impl Parser<'_> {
    fn peek(&self) -> Option<Tok> {
        self.t.get(self.i).copied()
    }

    fn expr(&mut self) -> R {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some(Tok::Op('+')) => {
                    self.i += 1;
                    v += self.term()?;
                }
                Some(Tok::Op('-')) => {
                    self.i += 1;
                    v -= self.term()?;
                }
                _ => return Ok(v),
            }
        }
    }

    fn term(&mut self) -> R {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some(Tok::Op('*')) => {
                    self.i += 1;
                    v *= self.unary()?;
                }
                Some(Tok::Op('/')) => {
                    self.i += 1;
                    let d = self.unary()?;
                    if d == 0.0 {
                        return Err("Não é possível dividir por zero".into());
                    }
                    v /= d;
                }
                // Multiplicação implícita: 2π, 3(4+1), 2sin(30)
                Some(Tok::Num(_) | Tok::LParen | Tok::Func(_) | Tok::Const(_)) => {
                    v *= self.unary()?;
                }
                _ => return Ok(v),
            }
        }
    }

    fn unary(&mut self) -> R {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.i += 1;
                Ok(-self.unary()?)
            }
            Some(Tok::Op('+')) => {
                self.i += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> R {
        let base = self.postfix()?;
        if self.peek() == Some(Tok::Op('^')) {
            self.i += 1;
            let exp = self.unary()?; // associativo à direita
            return Ok(base.powf(exp));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> R {
        let mut v = self.primary()?;
        loop {
            match self.peek() {
                Some(Tok::Pct) => {
                    self.i += 1;
                    v /= 100.0;
                }
                Some(Tok::Sq) => {
                    self.i += 1;
                    v *= v;
                }
                Some(Tok::Fact) => {
                    self.i += 1;
                    v = factorial(v)?;
                }
                _ => return Ok(v),
            }
        }
    }

    fn primary(&mut self) -> R {
        let tok = self.peek().ok_or_else(|| "Expressão incompleta".to_string())?;
        self.i += 1;
        match tok {
            Tok::Num(v) | Tok::Const(v) => Ok(v),
            Tok::LParen => {
                let v = self.expr()?;
                match self.peek() {
                    Some(Tok::RParen) => {
                        self.i += 1;
                        Ok(v)
                    }
                    None => Ok(v),
                    _ => Err("Expressão inválida".into()),
                }
            }
            Tok::Func(f) => {
                let arg = if self.peek() == Some(Tok::LParen) {
                    self.primary()?
                } else {
                    self.unary()?
                };
                self.apply(f, arg)
            }
            _ => Err("Expressão inválida".into()),
        }
    }

    fn apply(&self, f: Func, x: f64) -> R {
        let rad = |x: f64| match self.angle {
            AngleMode::Deg => x.to_radians(),
            AngleMode::Rad => x,
        };
        let clean = |v: f64| if v.abs() < 1e-12 { 0.0 } else { v };
        match f {
            Func::Sin => Ok(clean(rad(x).sin())),
            Func::Cos => Ok(clean(rad(x).cos())),
            Func::Tan => {
                let r = rad(x);
                if clean(r.cos()) == 0.0 {
                    return Err("Indefinido".into());
                }
                Ok(clean(r.tan()))
            }
            Func::Ln | Func::Log if x <= 0.0 => Err("Entrada inválida".into()),
            Func::Ln => Ok(x.ln()),
            Func::Log => Ok(x.log10()),
            Func::Sqrt if x < 0.0 => Err("Entrada inválida".into()),
            Func::Sqrt => Ok(x.sqrt()),
        }
    }
}

fn factorial(v: f64) -> R {
    if v < 0.0 || v.fract() != 0.0 || v > 170.0 {
        return Err("Entrada inválida".into());
    }
    Ok((1..=v as u64).fold(1.0, |acc, n| acc * n as f64))
}

/// Avalia a expressão. Parênteses abertos são fechados automaticamente.
pub fn evaluate(expr: &str, angle: AngleMode) -> R {
    let open = expr.chars().filter(|&c| c == '(').count();
    let close = expr.chars().filter(|&c| c == ')').count();
    let mut s = expr.to_string();
    for _ in close..open {
        s.push(')');
    }
    let toks = tokenize(&s)?;
    if toks.is_empty() {
        return Err("Expressão vazia".into());
    }
    let mut p = Parser { t: &toks, i: 0, angle };
    let v = p.expr()?;
    if p.i != toks.len() {
        return Err("Expressão inválida".into());
    }
    if v.is_nan() {
        return Err("Indefinido".into());
    }
    if v.is_infinite() {
        return Err("Resultado muito grande".into());
    }
    Ok(v)
}

/// Formata no padrão brasileiro. `group` adiciona separador de milhar.
pub fn format_number(v: f64, group: bool) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if a >= 1e15 || a < 1e-9 {
        let s = format!("{v:.10e}");
        let (mant, exp) = s.split_once('e').unwrap();
        let mant = mant.trim_end_matches('0').trim_end_matches('.').replace('.', ",");
        return format!("{mant}E{exp}");
    }
    let int_digits = if a < 1.0 { 1 } else { a.log10().floor() as i32 + 1 };
    let decimals = (15 - int_digits).clamp(0, 10) as usize;
    let mut s = format!("{v:.decimals$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    let (neg, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest.to_string()),
        None => (false, s),
    };
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (s.clone(), None),
    };
    let int = if group {
        let mut out = String::new();
        for (idx, ch) in int.chars().enumerate() {
            if idx > 0 && (int.len() - idx) % 3 == 0 {
                out.push('.');
            }
            out.push(ch);
        }
        out
    } else {
        int
    };
    let mut out = String::new();
    if neg && (int != "0" || frac.is_some()) {
        out.push('-');
    }
    out.push_str(&int);
    if let Some(f) = frac {
        out.push(',');
        out.push_str(&f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> f64 {
        evaluate(s, AngleMode::Deg).unwrap()
    }

    #[test]
    fn basico() {
        assert_eq!(ev("2+3×4"), 14.0);
        assert_eq!(ev("(2+3)×4"), 20.0);
        assert_eq!(ev("10÷4"), 2.5);
        assert_eq!(ev("1,5+1,5"), 3.0);
        assert_eq!(ev("−2^2"), -4.0);
        assert_eq!(ev("2^3^2"), 512.0);
        assert_eq!(ev("2×−3"), -6.0);
    }

    #[test]
    fn extras() {
        assert_eq!(ev("50%"), 0.5);
        assert_eq!(ev("3²"), 9.0);
        assert_eq!(ev("5!"), 120.0);
        assert_eq!(ev("√(16)"), 4.0);
        assert!((ev("sin(30)") - 0.5).abs() < 1e-12);
        assert_eq!(ev("cos(90)"), 0.0);
        assert_eq!(ev("log(1000)"), 3.0);
        assert!((ev("2π") - 2.0 * std::f64::consts::PI).abs() < 1e-12);
        assert_eq!(ev("3(4+1)"), 15.0);
        assert_eq!(ev("(2+3"), 5.0);
        assert_eq!(ev("1,5E3"), 1500.0);
        assert_eq!(ev("1,5E-3"), 0.0015);
    }

    #[test]
    fn erros() {
        assert!(evaluate("1÷0", AngleMode::Deg).is_err());
        assert!(evaluate("2+", AngleMode::Deg).is_err());
        assert!(evaluate("ln(0)", AngleMode::Deg).is_err());
        assert!(evaluate("tan(90)", AngleMode::Deg).is_err());
    }

    #[test]
    fn formatacao() {
        assert_eq!(format_number(1234567.5, true), "1.234.567,5");
        assert_eq!(format_number(1234567.5, false), "1234567,5");
        assert_eq!(format_number(0.1 + 0.2, true), "0,3");
        assert_eq!(format_number(-42.0, true), "-42");
        assert_eq!(format_number(1e20, true), "1E20");
        assert_eq!(format_number(1.5e-12, true), "1,5E-12");
    }
}
