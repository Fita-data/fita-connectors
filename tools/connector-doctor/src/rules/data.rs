//! X001: test data must be synthetic (CONTRIBUTING.md).

use std::path::{Path, PathBuf};

use regex::Regex;

use super::{Check, Layer, RuleDoc};
use crate::execution::context::Context;
use crate::finding::{Finding, Location};

/// Email domains reserved for examples and tests (RFC 2606 and RFC 6761).
const RESERVED: &[&str] = &[
    "example.com",
    "example.org",
    "example.net",
    ".example",
    ".test",
    ".invalid",
    ".localhost",
    "localhost",
];

const RULES: &[RuleDoc] = &[rule!(
    "X001",
    Data,
    Manual,
    "Test data is synthetic",
    "CONTRIBUTING.md: never commit real emails, tax ids, bank accounts or credentials."
)];

pub struct DataCheck;

impl Check for DataCheck {
    fn layer(&self) -> Layer {
        Layer::Data
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        run(ctx)
    }
}

fn run(ctx: &Context) -> Vec<Finding> {
    let p = &ctx.project;
    let mut files = Vec::new();
    for sub in ["tests", "examples", "integration_tests"] {
        collect(&p.dir.join(sub), &mut files);
    }
    for name in [
        crate::scenario::DOCTOR_FILE,
        crate::scenario::ACCEPTANCE_FILE,
    ] {
        let f = p.dir.join(name);
        if f.is_file() {
            files.push(f);
        }
    }
    let mut out = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        scan(p.relative(&file).as_path(), &text, &mut out);
    }
    out
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|x| {
            ["rs", "json", "jsonl", "yml", "yaml", "csv", "txt"]
                .contains(&x.to_string_lossy().as_ref())
        }) {
            out.push(path);
        }
    }
}

/// The 1-based line of a byte offset.
fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

pub fn scan(file: &Path, text: &str, out: &mut Vec<Finding>) {
    let loc = |at: usize| {
        Some(Location {
            file: file.to_path_buf(),
            line: Some(line_of(text, at)),
        })
    };
    let email =
        Regex::new(r"[A-Za-z0-9._%+-]+@([A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+)").expect("valid regex");
    for c in email.captures_iter(text) {
        let domain = c[1].to_lowercase();
        if RESERVED
            .iter()
            .any(|r| domain == r.trim_start_matches('.') || domain.ends_with(r))
        {
            continue;
        }
        let m = c.get(0).expect("match");
        out.push(
            Finding::error(
                "X001",
                format!("Email on a real domain in {}", file.display()),
            )
            .key(format!("{}:{}", file.display(), m.as_str()))
            .location(loc(m.start()))
            .evidence(mask(m.as_str()))
            .manual("Use addresses on reserved domains like example.com or *.test."),
        );
    }
    let aws = Regex::new(r"\b(AKIA|ASIA)[0-9A-Z]{16}\b").expect("valid regex");
    for m in aws.find_iter(text) {
        out.push(
            Finding::error("X001", format!("AWS access key id in {}", file.display()))
                .key(format!(
                    "{}:aws:{}",
                    file.display(),
                    line_of(text, m.start())
                ))
                .location(loc(m.start()))
                .evidence(mask(m.as_str()))
                .manual(
                    "Remove the key, rotate it if it was real, and use an obviously fake value.",
                ),
        );
    }
    if let Some(at) = text.find("PRIVATE KEY-----") {
        out.push(
            Finding::error("X001", format!("Private key in {}", file.display()))
                .key(format!("{}:private-key", file.display()))
                .location(loc(at))
                .manual("Remove the key and rotate it if it was real."),
        );
    }
    let nif = Regex::new(r"\b([XYZ]?)(\d{7,8})([A-Z])\b").expect("valid regex");
    for c in nif.captures_iter(text) {
        let prefix = match &c[1] {
            "X" => "0",
            "Y" => "1",
            "Z" => "2",
            _ => "",
        };
        let digits = format!("{prefix}{}", &c[2]);
        if digits.len() != 8 {
            continue;
        }
        // The regex only matches digits here.
        let n: u32 = digits.parse().unwrap_or_default();
        let letter = "TRWAGMYFPDXBNJZSQVHLCKE".as_bytes()[(n % 23) as usize] as char;
        if c[3].starts_with(letter) {
            let m = c.get(0).expect("match");
            out.push(
                Finding::warning("X001", format!("Valid Spanish NIF/NIE in {}", file.display()))
                    .key(format!("{}:nif:{}", file.display(), m.as_str()))
                    .location(loc(m.start()))
                    .evidence(mask(m.as_str()))
                    .manual("A tax id with a valid check letter may be real. Use one with a wrong check letter, or confirm it is synthetic."),
            );
        }
    }
    let iban = Regex::new(r"\b[A-Z]{2}\d{2}[A-Z0-9]{11,30}\b").expect("valid regex");
    for m in iban.find_iter(text) {
        if iban_valid(m.as_str()) {
            out.push(
                Finding::warning("X001", format!("Valid IBAN in {}", file.display()))
                    .key(format!("{}:iban:{}", file.display(), m.as_str()))
                    .location(loc(m.start()))
                    .evidence(mask(m.as_str()))
                    .manual("An IBAN with valid check digits may be real. Use one with wrong check digits, or confirm it is synthetic."),
            );
        }
    }
}

fn iban_valid(iban: &str) -> bool {
    let rearranged = format!("{}{}", &iban[4..], &iban[..4]);
    let mut rem: u32 = 0;
    for ch in rearranged.chars() {
        // The regex only matches digits and capital letters.
        let v = ch.to_digit(36).unwrap_or_default();
        for d in v.to_string().chars() {
            rem = (rem * 10 + d.to_digit(10).unwrap_or(0)) % 97;
        }
    }
    rem == 1
}

/// Shows the first and last two characters only.
fn mask(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= 6 {
        return "***".into();
    }
    format!(
        "{}***{}",
        chars[..2].iter().collect::<String>(),
        chars[chars.len() - 2..].iter().collect::<String>()
    )
}
