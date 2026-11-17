//! Asks a person to settle decision findings in the terminal.

use std::io::{BufRead, IsTerminal, Write};

use crate::finding::Finding;
use crate::fix::plan::{Decision, DecisionKind, FixPlan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum InputMode {
    /// Ask when stdin is a terminal.
    Auto,
    /// Always ask, reading answers from stdin even when it is not a terminal.
    Always,
    /// Never ask. Decisions stay in the report.
    Never,
}

pub struct Prompter {
    mode: InputMode,
    input: Box<dyn BufRead>,
    output: Box<dyn Write>,
}

impl Prompter {
    pub fn stdio(mode: InputMode) -> Self {
        Self {
            mode,
            input: Box::new(std::io::BufReader::new(std::io::stdin())),
            output: Box::new(std::io::stderr()),
        }
    }

    pub fn new(mode: InputMode, input: Box<dyn BufRead>, output: Box<dyn Write>) -> Self {
        Self {
            mode,
            input,
            output,
        }
    }

    pub fn interactive(&self) -> bool {
        match self.mode {
            InputMode::Always => true,
            InputMode::Never => false,
            InputMode::Auto => std::io::stdin().is_terminal(),
        }
    }

    fn read_line(&mut self) -> Option<String> {
        let mut line = String::new();
        match self.input.read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line.trim().to_string()),
        }
    }

    /// Asks the question of a decision and returns the chosen fix, or `None` to leave it.
    pub fn ask(&mut self, finding: &Finding, decision: &Decision) -> Option<FixPlan> {
        if !self.interactive() {
            return None;
        }
        let out = &mut self.output;
        let _ = writeln!(out, "\n[{}] {}", finding.rule, finding.title);
        if let Some(loc) = &finding.location {
            let _ = writeln!(out, "  at {loc}");
        }
        if !finding.why.is_empty() {
            let _ = writeln!(out, "  {}", finding.why);
        }
        let _ = writeln!(out, "  {}", decision.question);
        match &decision.kind {
            DecisionKind::Choose(choices) => {
                for (i, c) in choices.iter().enumerate() {
                    let _ = writeln!(out, "    {}) {}", i + 1, c.label);
                }
                let _ = write!(out, "  Choice (empty to skip): ");
                let _ = out.flush();
                let answer = self.read_line()?;
                let index: usize = answer.parse().ok()?;
                choices.get(index.checked_sub(1)?)?.plan.clone()
            }
            DecisionKind::Text { hint, target } => {
                let _ = writeln!(out, "  {hint}");
                let _ = write!(out, "  Answer (empty to skip): ");
                let _ = out.flush();
                let answer = self.read_line()?;
                if answer.is_empty() {
                    return None;
                }
                Some(target.plan(&answer))
            }
        }
    }
}
