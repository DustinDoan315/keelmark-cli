//! `keelmark diff <old> <new>`: what changed between two builds you have on disk.
use crate::{builds, report::clean, report::Paint};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

fn read(file: &str) -> Result<(bool, Value), String> {
    let path = Path::new(file);
    let extension = path.extension().map(|e| e.to_ascii_lowercase());
    let ios = match extension.as_ref().and_then(|e| e.to_str()) {
        Some("ipa") => true,
        Some("aab") => false,
        _ => return Err(format!("{file} is not an .ipa or .aab")),
    };
    let build = builds::archive(path, ios).map_err(|e| format!("Couldn't read {file}: {e}"))?;
    Ok((ios, build))
}

/// Everything comparable in a build: (order, key, locale) → text, if it has any.
fn facts(build: &Value) -> BTreeMap<(u8, String, String), Value> {
    let mut out = BTreeMap::new();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let string = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    for p in list(&build["permissions"]) {
        let place = (0, string(&p["key"]), string(&p["locale"]));
        out.insert(place, p["purpose"].clone());
    }
    for (category, codes) in build["privacyReasons"].as_object().into_iter().flatten() {
        out.insert((1, category.clone(), "en".into()), codes.clone());
    }
    if build["targetSdk"].is_u64() {
        let target = json!(build["targetSdk"].to_string());
        out.insert((2, "targetSdk".into(), "en".into()), target);
    }
    out
}

pub fn run(old_file: &str, new_file: &str) -> Result<Value, String> {
    let ((old_ios, old), (new_ios, new)) = (read(old_file)?, read(new_file)?);
    if old_ios != new_ios {
        return Err("Compare two .ipa files or two .aab files, not one of each".into());
    }
    if old["id"] != new["id"] {
        return Err(format!(
            "These are different apps: {} and {}",
            clean(&old["id"]),
            clean(&new["id"])
        ));
    }
    let (before, after) = (facts(&old), facts(&new));
    let mut places: Vec<_> = before.keys().chain(after.keys()).collect();
    places.sort();
    places.dedup();
    let changes: Vec<_> = places
        .into_iter()
        .filter_map(|place| {
            let (a, b) = (before.get(place), after.get(place));
            let change = match (a, b) {
                (None, _) => "added",
                (_, None) => "removed",
                _ if a != b => "changed",
                _ => return None,
            };
            let kind = ["permission", "privacy-reason", "target-api"][usize::from(place.0)];
            let mut c =
                json!({"change":change,"kind":kind,"key":place.1,"locale":place.2,"old":a,"new":b});
            c.as_object_mut().unwrap().retain(|_, v| !v.is_null());
            Some(c)
        })
        .collect();
    let about = |b: &Value| json!({"version":b["version"],"build":b["build"]});
    Ok(
        json!({"app":new["id"],"store":if new_ios {"ios"} else {"android"},"old":about(&old),"new":about(&new),"changes":changes}),
    )
}

pub fn render(r: &Value, p: Paint) -> String {
    let label = |b: &Value| match b["build"].as_str() {
        Some(_) => format!("{} (build {})", clean(&b["version"]), clean(&b["build"])),
        None => clean(&b["version"]),
    };
    let mut lines = vec![
        format!(
            "{} · {} → {}",
            p.bold(&clean(&r["app"])),
            label(&r["old"]),
            label(&r["new"])
        ),
        String::new(),
    ];
    let changes = r["changes"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    for c in changes {
        let (mark, note) = match c["change"].as_str() {
            Some("added") => (p.green("+"), "added"),
            Some("removed") => (p.red("-"), "removed"),
            _ => (p.yellow("~"), "changed"),
        };
        let kind = match c["kind"].as_str() {
            Some("privacy-reason") => "privacy reason ",
            _ => "",
        };
        let locale = match c["locale"].as_str() {
            Some("en") | None => String::new(),
            _ => format!(" ({})", clean(&c["locale"])),
        };
        lines.push(format!(
            "  {mark} {}{locale}   {}",
            clean(&c["key"]),
            p.dim(&format!("{kind}{note}"))
        ));
        for key in ["old", "new"] {
            if c[key].is_string() {
                lines.push(format!("      {}  \"{}\"", p.dim(key), clean(&c[key])));
            }
        }
    }
    if changes.is_empty() {
        lines.push("No changes in permissions, privacy reasons or target API level.".into());
    }
    lines.join("\n")
}
