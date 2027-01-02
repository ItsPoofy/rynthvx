use super::tuning::{Mapping, Tuning};
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('!'))
}
pub fn interval(s: &str) -> Result<f64, String> {
    let invalid = || format!("Invalid interval {s}");
    let number = |v: &str| v.parse::<f64>().map_err(|_| invalid());
    let cents = if let Some((a, b)) = s.split_once('/') {
        let (a, b) = (number(a)?, number(b)?);
        if a <= 0. || b <= 0. {
            return Err(invalid());
        }
        1200. * (a / b).log2()
    } else if s.contains('.') {
        number(s)?
    } else {
        1200. * number(s)?.log2()
    };
    if cents.is_finite() {
        Ok(cents)
    } else {
        Err(invalid())
    }
}
impl Tuning {
    pub fn scl(text: &str) -> Result<Self, String> {
        let mut input = lines(text);
        let name = input.next().ok_or("Missing scale name")?.to_owned();
        let name = if name.is_empty() {
            "Imported scale".to_owned()
        } else {
            name
        };
        let n: usize = input
            .next()
            .ok_or("Missing scale length")?
            .parse()
            .map_err(|_| "Invalid scale length")?;
        let steps = input
            .filter_map(|v| v.split_whitespace().next())
            .map(interval)
            .collect::<Result<Vec<_>, _>>()?;
        if steps.len() != n {
            return Err("Scale interval count differs from header".into());
        }
        let scale = Self {
            name,
            steps,
            ..Self::default()
        };
        scale.validate()?;
        Ok(scale)
    }
    pub fn to_scl(&self) -> String {
        format!(
            "{}\n{}\n{}",
            self.name,
            self.size(),
            self.steps
                .iter()
                .map(|v| format!("{v:.12}\n"))
                .collect::<String>()
        )
    }
    pub fn with_kbm(&self, text: &str) -> Result<Self, String> {
        let mut data = lines(text).filter_map(|v| v.split_whitespace().next());
        let mut int = || {
            data.next()
                .and_then(|v| v.parse::<i32>().ok())
                .ok_or("Invalid mapping header")
        };
        let (n, first, last, middle, reference) = (int()?, int()?, int()?, int()?, int()?);
        let hz = data
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or("Missing reference frequency")?;
        let span = data
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or("Missing repeat degree")?;
        let keys = data
            .map(|v| {
                if v.eq_ignore_ascii_case("x") {
                    Ok(None)
                } else {
                    v.parse().map(Some).map_err(|_| "Invalid mapped degree")
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        if !(0..=128).contains(&n)
            || keys.len() != n as usize
            || !(0..=127).contains(&middle)
            || !(0..=127).contains(&reference)
            || !(0..=1024).contains(&span)
            || keys
                .iter()
                .flatten()
                .any(|v: &i32| v.unsigned_abs() > 100000)
        {
            return Err("Invalid keyboard mapping".into());
        }
        let m = Mapping {
            first,
            last,
            middle,
            reference,
            span,
            keys,
        };
        let scale = Self {
            mapping: Some(m.clone()),
            reference_degree: m.degree(reference).ok_or("Unmapped reference note")?,
            hz,
            ..self.clone()
        };
        scale.validate()?;
        Ok(scale)
    }
    pub fn to_kbm(&self) -> String {
        let m = self.mapping.clone().unwrap_or_else(|| Mapping {
            first: 0,
            last: 127,
            middle: 69,
            reference: 69,
            span: 1,
            keys: vec![Some(self.reference_degree)],
        });
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            m.keys.len(),
            m.first,
            m.last,
            m.middle,
            m.reference,
            self.hz,
            m.span,
            m.keys
                .iter()
                .map(|d| d.map_or("x".to_owned(), |v| v.to_string()) + "\n")
                .collect::<String>()
        )
    }
}
