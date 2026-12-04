//! Result files: time directories and summary statistics of solved fields.
//!
//! Reading is left to the caller (native file system or a server); this module
//! only interprets names and text, so it stays wasm-safe.

use serde::{Deserialize, Serialize};

/// True for an OpenFOAM time-directory name such as `0`, `100` or `0.005`.
pub fn is_time_name(name: &str) -> bool {
    !name.is_empty()
        && name.parse::<f64>().map(f64::is_finite).unwrap_or(false)
        && !name.starts_with('+')
}

/// Sort time-directory names numerically, dropping anything that is not a time.
pub fn sort_times(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut times: Vec<(f64, String)> = names
        .into_iter()
        .filter(|name| is_time_name(name))
        .filter_map(|name| name.parse::<f64>().ok().map(|value| (value, name)))
        .collect();
    times.sort_by(|a, b| a.0.total_cmp(&b.0));
    times.into_iter().map(|(_, name)| name).collect()
}

/// Statistics of a field's `internalField`. Vectors are reduced to magnitudes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldStats {
    pub name: String,
    /// `scalar`, `vector`, ...
    pub kind: String,
    pub count: u64,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    /// `true` when the field is a single `uniform` value.
    pub uniform: bool,
}

/// What a results scan found in one case.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultsScan {
    pub times: Vec<String>,
    pub latest: Option<String>,
    pub fields: Vec<FieldStats>,
    /// Field files that could not be summarised, with the reason.
    pub skipped: Vec<String>,
    /// `VTK/` exists in the case.
    pub vtk: bool,
}

fn kind_from_class(text: &str) -> String {
    let class = text
        .split("class")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .map(str::trim)
        .unwrap_or("");
    let kind = class
        .trim_start_matches("vol")
        .trim_start_matches("surface")
        .trim_start_matches("point")
        .trim_end_matches("Field");
    kind.to_ascii_lowercase()
}

/// Summarise one ASCII field file. Errors name the reason (binary, no internal field, ...).
pub fn field_stats(name: &str, text: &str) -> Result<FieldStats, String> {
    let header_end = text.find("internalField").ok_or("no internalField")?;
    let header = &text[..header_end];
    if header.contains("format") && header.contains("binary") {
        return Err("binary format (set writeFormat ascii to summarise)".into());
    }
    let kind = kind_from_class(header);
    let rest = &text[header_end + "internalField".len()..];
    let rest = rest.trim_start();

    let mut stats = Accumulator::default();
    if let Some(value) = rest.strip_prefix("uniform") {
        let value = value.split(';').next().unwrap_or("").trim();
        stats.push_value(value)?;
        let mut out = stats.finish(name, &kind)?;
        out.uniform = true;
        return Ok(out);
    }
    let rest = rest
        .strip_prefix("nonuniform")
        .ok_or("internalField is neither uniform nor nonuniform")?;
    // List<scalar> N ( ... )   or   List<vector> N ( (x y z) ... )   or   N{value}
    let brace = rest.find('{');
    let open = rest.find('(');
    if let Some(brace) = brace.filter(|b| open.is_none_or(|o| *b < o)) {
        let head = &rest[..brace];
        let count: u64 = head
            .split_whitespace()
            .last()
            .and_then(|w| w.parse().ok())
            .unwrap_or(0);
        let value = rest[brace + 1..].split('}').next().unwrap_or("");
        stats.push_value(value.trim())?;
        let mut out = stats.finish(name, &kind)?;
        out.count = count;
        out.uniform = true;
        return Ok(out);
    }
    let open = open.ok_or("no list body")?;
    let body = &rest[open + 1..];
    if kind == "vector" || body.trim_start().starts_with('(') {
        for item in body.split(')') {
            let item = item.trim_start();
            let Some(inner) = item.strip_prefix('(') else {
                break;
            };
            stats.push_vector(inner)?;
        }
    } else {
        for word in body.split_whitespace() {
            let (number, closed) = match word.find(')') {
                Some(end) => (&word[..end], true),
                None => (word, false),
            };
            if !number.is_empty() {
                let value: f64 = number
                    .parse()
                    .map_err(|_| format!("unexpected value {word:?}"))?;
                stats.push(value);
            }
            if closed {
                break;
            }
        }
    }
    stats.finish(name, &kind)
}

#[derive(Default)]
struct Accumulator {
    count: u64,
    sum: f64,
    min: f64,
    max: f64,
}

impl Accumulator {
    fn push(&mut self, value: f64) {
        if self.count == 0 {
            self.min = value;
            self.max = value;
        } else {
            self.min = self.min.min(value);
            self.max = self.max.max(value);
        }
        self.count += 1;
        self.sum += value;
    }

    fn push_vector(&mut self, inner: &str) -> Result<(), String> {
        let mut sq = 0.0;
        let mut n = 0;
        for word in inner.split_whitespace() {
            let v: f64 = word
                .parse()
                .map_err(|_| format!("unexpected component {word:?}"))?;
            sq += v * v;
            n += 1;
        }
        if n == 0 {
            return Err("empty vector".into());
        }
        self.push(sq.sqrt());
        Ok(())
    }

    fn push_value(&mut self, value: &str) -> Result<(), String> {
        let value = value.trim();
        if let Some(inner) = value.strip_prefix('(') {
            self.push_vector(inner.trim_end_matches(')'))
        } else {
            let v: f64 = value
                .parse()
                .map_err(|_| format!("unexpected value {value:?}"))?;
            self.push(v);
            Ok(())
        }
    }

    fn finish(self, name: &str, kind: &str) -> Result<FieldStats, String> {
        if self.count == 0 {
            return Err("empty field".into());
        }
        Ok(FieldStats {
            name: name.to_owned(),
            kind: kind.to_owned(),
            count: self.count,
            min: self.min,
            max: self.max,
            mean: self.sum / self.count as f64,
            uniform: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_times_numerically() {
        let names = ["100", "0", "constant", "20", "0.5", "system", "1e-3"]
            .into_iter()
            .map(String::from);
        assert_eq!(sort_times(names), ["0", "1e-3", "0.5", "20", "100"]);
    }

    #[test]
    fn summarises_scalar_and_vector_lists() {
        let p = "FoamFile { format ascii; class volScalarField; object p; }\ndimensions [0 2 -2 0 0 0 0];\ninternalField nonuniform List<scalar> 4\n(\n1\n-2\n3.5\n0.5\n)\n;\nboundaryField {}\n";
        let s = field_stats("p", p).unwrap();
        assert_eq!((s.kind.as_str(), s.count), ("scalar", 4));
        assert_eq!((s.min, s.max, s.mean), (-2.0, 3.5, 0.75));

        let inline = "FoamFile { format ascii; class volScalarField; }\ninternalField nonuniform List<scalar> 3 (1 2 3);\n";
        assert_eq!(field_stats("p", inline).unwrap().mean, 2.0);

        let u = "FoamFile { format ascii; class volVectorField; object U; }\ninternalField nonuniform List<vector> 2\n(\n(3 4 0)\n(0 0 1)\n)\n;\n";
        let s = field_stats("U", u).unwrap();
        assert_eq!((s.kind.as_str(), s.count), ("vector", 2));
        assert_eq!((s.min, s.max, s.mean), (1.0, 5.0, 3.0));
    }

    #[test]
    fn summarises_uniform_and_rejects_binary() {
        let u =
            "FoamFile { format ascii; class volVectorField; }\ninternalField uniform (0 3 4);\n";
        let s = field_stats("U", u).unwrap();
        assert!(s.uniform);
        assert_eq!(s.max, 5.0);
        let b = "FoamFile { format binary; class volScalarField; }\ninternalField nonuniform List<scalar> 2 (xx);\n";
        assert!(field_stats("p", b).unwrap_err().contains("binary"));
    }

    #[test]
    fn reads_the_compact_repeated_form() {
        let p = "FoamFile { format ascii; class volScalarField; }\ninternalField nonuniform List<scalar> 400{0.25};\n";
        let s = field_stats("p", p).unwrap();
        assert_eq!((s.count, s.min, s.max), (400, 0.25, 0.25));
    }
}
