//! The report people read. `--json` prints the same facts for scripts.
use serde_json::Value;

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
/// Project text can hold anything; never let it write terminal codes or reorder a line.
pub fn clean_str(s: &str) -> String {
    let unsafe_char = |c: char| {
        c.is_control()
            || matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if unsafe_char(c) {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}
pub fn clean(v: &Value) -> String {
    clean_str(v.as_str().unwrap_or_default())
}

#[derive(Clone, Copy)]
pub struct Paint(pub bool);
impl Paint {
    fn code(self, code: &str, s: &str) -> String {
        if self.0 {
            format!("\u{1b}[{code}m{s}\u{1b}[0m")
        } else {
            s.to_owned()
        }
    }
    pub fn red(self, s: &str) -> String {
        self.code("31", s)
    }
    pub fn yellow(self, s: &str) -> String {
        self.code("33", s)
    }
    pub fn green(self, s: &str) -> String {
        self.code("32", s)
    }
    pub fn dim(self, s: &str) -> String {
        self.code("2", s)
    }
    pub fn bold(self, s: &str) -> String {
        self.code("1", s)
    }
}

fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}
fn counts(blockers: usize, warnings: usize) -> String {
    format!(
        "{} · {}",
        count(blockers, "blocker"),
        count(warnings, "warning")
    )
}

/// What a missing source means for the reader, and what to do about it.
fn not_checked(code: &str) -> &str {
    match code {
        "ios submitted-build" => "The iOS build: put an .ipa in this folder, or pass --ipa <file>",
        "android submitted-build" => {
            "The Android build: put an .aab in this folder, or pass --aab <file>"
        }
        "android targetSdk" => {
            "The target API level: no number for it in Gradle or in a build (.aab)"
        }
        "ios source" => "Permission and privacy API use: no iOS app code to read",
        "ios Info.plist" => {
            "Missing permission text: not all of it could be read here, so pass --ipa <file>"
        }
        "ios appTargets" => {
            "Missing permission text: this repo has several apps, so Keelmark can't tell if this build needs it"
        }
        "project" => "The whole project: see the notes above",
        other => other,
    }
}

/// `explained`: the rule's "why" was already printed for an earlier finding.
fn finding(f: &Value, explained: bool, p: Paint) -> String {
    let (mark, word) = if f["severity"] == "blocker" {
        (p.red("✗"), p.red("BLOCKER"))
    } else {
        (p.yellow("!"), p.yellow("WARNING"))
    };
    let mut lines = vec![format!(
        "  {mark} {word}  {}   {}",
        p.bold(&clean(&f["title"])),
        p.dim(&clean(&f["ruleId"]))
    )];
    let mut row =
        |label: &str, s: String| lines.push(format!("    {}{s}", p.dim(&format!("{label:<9}"))));
    if f["expected"].is_string() {
        row("project", format!("\"{}\"", clean(&f["expected"])));
    }
    if f["actual"].is_string() {
        let label = if f["level"] == "project" {
            "project"
        } else {
            "build"
        };
        row(label, format!("\"{}\"", clean(&f["actual"])));
    }
    for (label, key) in [("where", "evidence"), ("why", "why"), ("fix", "fix")] {
        if f[key].is_string() && !(key == "why" && explained) {
            row(label, clean(&f[key]));
        }
    }
    if let Some(snippet) = f["paste"]["text"].as_str() {
        row("paste", format!("into {}:", clean(&f["paste"]["into"])));
        for line in snippet.lines() {
            row("", clean_str(line));
        }
    }
    lines.join("\n")
}

pub fn render(result: &Value, p: Paint) -> String {
    let mut blocks = Vec::new();
    let mut explained = Vec::new();
    for (store, label) in [("ios", "iOS"), ("android", "Android")] {
        let found: Vec<_> = list(&result["findings"])
            .iter()
            .filter(|f| f["store"] == store)
            .collect();
        if found.is_empty() {
            continue;
        }
        let blockers = found.iter().filter(|f| f["severity"] == "blocker").count();
        blocks.push(format!(
            "{} · {}",
            p.bold(label),
            counts(blockers, found.len() - blockers)
        ));
        for f in found {
            blocks.push(finding(f, explained.contains(&&f["ruleId"]), p));
            explained.push(&f["ruleId"]);
        }
    }
    let incomplete = list(&result["incomplete"]);
    if !incomplete.is_empty() {
        let rows = incomplete
            .iter()
            .map(|c| format!("  ○ {}", not_checked(&clean(c))))
            .collect::<Vec<_>>();
        blocks.push(format!("{}\n{}", p.bold("Not checked"), rows.join("\n")));
    }
    let n = |key: &str| result[key].as_u64().unwrap_or(0) as usize;
    let (verdict, next) = match result["verdict"].as_str() {
        Some("blocked") => (
            p.red("Not ready"),
            "\nNext: fix the blockers, then run keelmark check again",
        ),
        Some("ready") => (p.green("Ready"), ""),
        Some("partial") => (p.yellow("No blockers found · partial check"), ""),
        _ => (p.red("Nothing checked"), ""),
    };
    blocks.push(format!(
        "{verdict} · {} · {} run, {} not run{next}",
        counts(n("blockers"), n("warnings")),
        count(n("rulesRun"), "rule"),
        list(&result["notRun"]).len()
    ));
    blocks.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn colour_only_adds_codes_and_long_text_is_whole() {
        let long = "x".repeat(300);
        let r = json!({"findings":[
            {"severity":"warning","store":"android","title":"B","ruleId":"AN-012"},
            {"severity":"blocker","store":"ios","title":"A","ruleId":"AP-031","actual":long}],
            "blockers":1,"warnings":1,"verdict":"blocked","incomplete":["ios submitted-build"]});
        let plain = render(&r, Paint(false));
        let colour = render(&r, Paint(true));
        assert!(!plain.contains('\u{1b}') && plain.contains(&long));
        let codes = regex::Regex::new("\u{1b}\\[[0-9;]*m").unwrap();
        assert!(codes.is_match(&colour));
        assert_eq!(codes.replace_all(&colour, ""), plain);
        assert!(plain.find("iOS").unwrap() < plain.find("Android").unwrap());
        assert_eq!(plain.matches("put an .ipa in this folder").count(), 1);
    }
}
