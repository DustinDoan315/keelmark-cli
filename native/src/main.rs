use clap::{Args, Parser, Subcommand};
use keelmark::{
    builds, diff, engine, licence, project,
    report::{self, Paint},
    rules, VERSION,
};
use serde_json::{json, Value};
use std::{
    fs,
    io::{IsTerminal, Write},
    path::{Path, PathBuf},
};
mod mcp;

#[derive(Parser)]
#[command(name="keelmark",version=VERSION,about="Release checks for App Store and Google Play apps")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Check an app. Exit 0 ready, 1 blockers, 2 failed or nothing checked
    Check(Check),
    /// Show what changed between two builds: permissions, privacy reasons, target API
    Diff {
        old: String,
        new: String,
        /// Print machine-readable results
        #[arg(long)]
        json: bool,
    },
    /// Say what a rule means and how to fix it, e.g. keelmark explain AP-032
    Explain { rule: String },
    /// Detect an app and save .keelmark/app.yaml
    Init {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Activate or show your Pro licence
    Licence {
        #[command(subcommand)]
        action: Action,
    },
    /// Start the read-only MCP server on stdio
    Mcp,
}
#[derive(Subcommand)]
enum Action {
    Activate { key: String },
    Status,
}
#[derive(Args, Default)]
struct Check {
    #[arg(long)]
    project: Option<PathBuf>,
    #[arg(long)]
    ipa: Option<String>,
    #[arg(long)]
    aab: Option<String>,
    /// Skip automatic build discovery
    #[arg(long)]
    no_builds: bool,
    /// Run the built-in example
    #[arg(long)]
    demo: bool,
    /// Read snapshots from a JSON file
    #[arg(long)]
    snapshots: Option<PathBuf>,
    /// Plain output for CI logs, no colour
    #[arg(long)]
    ci: bool,
    /// Print machine-readable results
    #[arg(long)]
    json: bool,
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn stack(p: &Value) -> &str {
    match text(&p["app"]["stack"]) {
        "swift" => "Swift",
        "kotlin" => "Kotlin",
        "kmp" => "Kotlin Multiplatform",
        "expo" => "Expo",
        "react-native" => "React Native",
        "flutter" => "Flutter",
        _ => "Unknown",
    }
}
fn stores(p: &Value) -> Vec<&str> {
    list(&p["stores"])
        .iter()
        .map(text)
        .filter(|s| *s != "both")
        .collect()
}
fn labels(p: &Value) -> Vec<&str> {
    stores(p)
        .iter()
        .map(|s| if *s == "ios" { "iOS" } else { "Android" })
        .collect()
}
impl Check {
    fn paint(&self) -> Paint {
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        Paint(!self.ci && !self.json && !no_color && std::io::stdout().is_terminal())
    }
}
fn check(c: Check, mcp: bool) -> Result<Value, String> {
    let print = !c.json && !mcp;
    let paint = c.paint();
    if c.demo {
        if print {
            println!("Demo: a sample app, Glimpsed 1.4, with a planted problem.\n")
        }
        return Ok(engine::run(&engine::demo(), Some(&json!(["ios"]))));
    }
    if let Some(f) = c.snapshots {
        let data = fs::read(&f).map_err(|e| format!("Could not read {}: {e}", f.display()))?;
        let v = serde_json::from_slice(&data)
            .map_err(|e| format!("Could not read {}: {e}", f.display()))?;
        engine::validate(&v).map_err(|e| format!("Could not read {}: {e}", f.display()))?;
        return Ok(engine::run(&v, None));
    }
    let dir = c.project.as_deref().unwrap_or(Path::new("."));
    let p = if mcp {
        project::read_static(dir)
    } else {
        project::read(dir)
    }?;
    if print {
        println!(
            "{} · {} · {}",
            paint.bold(&report::clean(&p["app"]["name"])),
            stack(&p),
            labels(&p).join(" + ")
        )
    }
    let b = builds::read(
        Path::new(text(&p["dir"])),
        &p["app"],
        c.ipa.as_deref(),
        c.aab.as_deref(),
        !c.no_builds,
    );
    if !list(&b["errors"]).is_empty() {
        return Err(list(&b["errors"])
            .iter()
            .map(text)
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let notes = builds::combined_notes(&p["notes"], &b);
    if print {
        for note in list(&notes) {
            println!("{}", paint.dim(&format!("note: {}", report::clean(note))))
        }
        println!()
    }
    let snaps = Value::Array([list(&p["snapshots"]), list(&b["snapshots"])].concat());
    let mut result = engine::run(&snaps, Some(&p["stores"]));
    if mcp {
        result["app"] = p["app"].clone();
        result["stores"] = p["stores"].clone();
        result["notes"] = notes
    }
    Ok(result)
}
fn init(dir: &Path, force: bool) -> Result<(), String> {
    let p = project::read(dir)?;
    let a = &p["app"];
    println!(
        "Found {} ({})\n  Stores    {}",
        report::clean(&a["name"]),
        stack(&p),
        labels(&p).join(", ")
    );
    let mut yaml=format!("# Keelmark app settings. Commit this file; it holds no secrets.\nname: {}\nstack: {}\nstores: [{}]\n",a["name"],text(&a["stack"]),stores(&p).join(", "));
    for (field, label) in [
        ("iosBundleId", "ios:\n  bundleId"),
        ("androidPackage", "android:\n  package"),
    ] {
        if a[field].is_string() {
            yaml += &format!("{label}: {}\n", a[field]);
        }
    }
    for s in list(&p["snapshots"]) {
        let (label, id, what) = if s["store"] == "ios" {
            ("iOS", "iosBundleId", "purpose strings")
        } else {
            ("Android", "androidPackage", "permissions")
        };
        println!(
            "  {label:9} {} · {} {what}",
            a[id].as_str().unwrap_or("no ID found"),
            list(&s["permissions"]).len()
        )
    }
    for n in list(&p["notes"]) {
        println!("  note: {}", text(n))
    }
    let root = Path::new(text(&p["dir"])).join(".keelmark");
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let mut f = tempfile::NamedTempFile::new_in(&root).map_err(|e| e.to_string())?;
    f.write_all(yaml.as_bytes()).map_err(|e| e.to_string())?;
    let dest = root.join("app.yaml");
    match if force {
        f.persist(dest)
    } else {
        f.persist_noclobber(dest)
    } {
        Ok(_) => println!("\nSaved .keelmark/app.yaml (commit it; it holds no secrets)"),
        Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
            println!("\nKept the existing .keelmark/app.yaml (--force rewrites it)")
        }
        Err(e) => return Err(e.to_string()),
    }
    println!("Next: keelmark check");
    Ok(())
}
fn execute() -> Result<u8, String> {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) if e.kind() == clap::error::ErrorKind::DisplayVersion => {
            println!("{VERSION}");
            return Ok(0);
        }
        Err(e) => e.exit(),
    };
    match cli.command {
        Command::Mcp => mcp::serve()?,
        Command::Diff { old, new, json } => {
            let result = diff::run(&old, &new)?;
            if json {
                println!("{result:#}")
            } else {
                println!("{}", diff::render(&result, Check::default().paint()))
            }
        }
        Command::Explain { rule } => println!("{}", rules::explain(&rule)?),
        Command::Init { dir, force } => init(&dir, force)?,
        Command::Licence { action } => licence::execute(match action {
            Action::Activate { key } => Some(key),
            Action::Status => None,
        })?,
        Command::Check(c) => {
            let (json, paint) = (c.json, c.paint());
            let result = check(c, false)?;
            if json {
                println!("{result:#}")
            } else {
                println!("{}", report::render(&result, paint))
            }
            return Ok(result["exitCode"].as_u64().unwrap_or(2) as u8);
        }
    }
    Ok(0)
}
fn main() -> std::process::ExitCode {
    // Room for the deepest property list builds.rs accepts. The system commits it only if used.
    let run = std::thread::Builder::new().stack_size(256 * 1024 * 1024);
    let result = match run.spawn(execute).map(|t| t.join()) {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => Err("Keelmark hit a bug; please report it".into()),
        Err(e) => Err(e.to_string()),
    };
    result
        .unwrap_or_else(|e| {
            let lines: Vec<_> = e.lines().map(report::clean_str).collect();
            eprintln!("keelmark: {}", lines.join("\n"));
            2
        })
        .into()
}
