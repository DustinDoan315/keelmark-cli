use crate::rules::RULES;
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::LazyLock};

const LEVELS: [&str; 4] = ["project", "local-build", "submitted-build", "store-data"];

pub fn demo() -> Value {
    let mut demo: Value =
        serde_json::from_str(include_str!("../../examples/glimpsed-1.4.snapshots.json"))
            .expect("checked demo fixture");
    // The sample app has no native code of its own.
    demo[0]["uses"] = json!([]);
    demo[0]["apiUses"] = json!([]);
    demo
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn locale(v: &Value) -> &str {
    v["locale"].as_str().unwrap_or("en")
}

pub fn validate(snapshots: &Value) -> Result<(), String> {
    let items = snapshots.as_array().ok_or("Expected a snapshot array")?;
    for (i, s) in items.iter().enumerate() {
        let invalid = |key: &str| format!("Invalid snapshot [{i}].{key}");
        for key in ["app", "capturedAt"] {
            if !s[key].is_string() {
                return Err(invalid(key));
            }
        }
        for key in ["version", "build", "runtimeVersion", "updateId"] {
            if s.get(key).is_some_and(|v| !v.is_string()) {
                return Err(invalid(key));
            }
        }
        if !matches!(text(&s["store"]), "ios" | "android" | "both") {
            return Err(invalid("store"));
        }
        if !LEVELS.contains(&text(&s["level"])) {
            return Err(invalid("level"));
        }
        if s.get("sdks").is_some_and(|sdks| {
            !sdks
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_string))
        }) {
            return Err(invalid("sdks"));
        }
        if let Some(perms) = s.get("permissions") {
            for (j, p) in perms
                .as_array()
                .ok_or_else(|| invalid("permissions"))?
                .iter()
                .enumerate()
            {
                if !p["key"].is_string()
                    || ["purpose", "locale"]
                        .iter()
                        .any(|k| p.get(k).is_some_and(|v| !v.is_string()))
                {
                    return Err(invalid(&format!("permissions[{j}]")));
                }
            }
        }
    }
    Ok(())
}

fn same_after_settings(project: &str, built: &str) -> bool {
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\$\([^)]*\)|\$\{[^}]*\}").unwrap());
    if project == built {
        return true;
    }
    if !TOKEN.is_match(project) {
        return false;
    }
    let pattern = TOKEN
        .split(project)
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join(".+?");
    Regex::new(&format!("(?s)^{pattern}$")).is_ok_and(|r| r.is_match(built))
}

static GENERIC: LazyLock<Regex> = LazyLock::new(|| {
    let resource = "(photos?|photo library|camera|microphone|location|contacts|calendars?|reminders|bluetooth|motion(?: (?:and|&) fitness)?(?: activity)?|speech recognition|media library|music|health data|face id|home data|local network)";
    Regex::new(&format!(r"(?i)^(allow\s+.*\s+to\s+)?access\s+(your\s+)?{resource}\.?$|needs?\s+(access to (your\s+)?)?{resource}(\s+access)?\.?$")).unwrap()
});

fn declaration(key: &str) -> Option<&'static str> {
    Some(match key.strip_prefix("android.permission.")? {
        "READ_MEDIA_IMAGES" | "READ_MEDIA_VIDEO" => "Photo and video permissions",
        "ACCESS_BACKGROUND_LOCATION" => "Location permissions",
        "READ_SMS"
        | "SEND_SMS"
        | "RECEIVE_SMS"
        | "RECEIVE_MMS"
        | "READ_CALL_LOG"
        | "WRITE_CALL_LOG"
        | "PROCESS_OUTGOING_CALLS" => "SMS and Call Log permissions",
        "MANAGE_EXTERNAL_STORAGE" => "All files access",
        "QUERY_ALL_PACKAGES" => "Package visibility (QUERY_ALL_PACKAGES)",
        "REQUEST_INSTALL_PACKAGES" => "Request install packages",
        "USE_FULL_SCREEN_INTENT" => "Full-screen intent",
        "USE_EXACT_ALARM" => "Exact alarm",
        _ => return None,
    })
}

/// New phone apps and updates, since 31 Aug 2026. Checked 28 Dec 2026:
/// https://developer.android.com/google/play/requirements/target-sdk
const PLAY_TARGET_API: u64 = 36;

/// A purpose string that would be flagged on its own.
fn weak(purpose: &str) -> bool {
    let s = purpose.replace("$(PRODUCT_NAME)", "the app");
    s.trim().is_empty() || unfinished(&s) || GENERIC.is_match(s.trim())
}
fn unfinished(purpose: &str) -> bool {
    purpose
        .trim()
        .strip_prefix("TODO")
        .is_some_and(|rest| rest.is_empty() || rest.trim_start().starts_with(':'))
}

/// Problems with one permission entry: title, plus the project's and the snapshot's text.
fn issue(rule: &str, s: &Value, p: &Value, all: &[Value]) -> Option<Value> {
    let key = text(&p["key"]);
    let actual = &p["purpose"];
    match rule {
        "AP-031" => {
            let project = all
                .iter()
                .find(|v| v["store"] == s["store"] && v["level"] == "project")?;
            let expected = list(&project["permissions"])
                .iter()
                .find(|q| q["key"] == p["key"] && locale(q) == locale(p))?;
            let purpose = expected["purpose"].as_str()?;
            let same = |built: &str| {
                list(&expected["variants"])
                    .iter()
                    .map(text)
                    .chain([purpose])
                    .any(|p| same_after_settings(p, built))
            };
            if purpose.is_empty() || actual.as_str().is_some_and(same) {
                return None;
            }
            Some(
                json!({"title":format!("{} has a different {key} than your project", build_label(s)),"expected":purpose,"actual":actual}),
            )
        }
        "AP-R03" if !actual.as_str()?.trim().is_empty() && weak(actual.as_str()?) => {
            let what = if unfinished(actual.as_str()?) {
                "is still a TODO"
            } else {
                "names the permission, not the purpose"
            };
            Some(json!({"title":format!("{key} {what}"),"actual":actual}))
        }
        "AP-030" if actual.as_str()?.trim().is_empty() => {
            let suffix = match locale(p) {
                "en" => String::new(),
                l => format!(" ({l})"),
            };
            Some(json!({"title":format!("{key} is empty{suffix}")}))
        }
        "AN-012" => Some(json!({"title":format!(
            "{} needs Play's \"{}\" declaration",
            key.trim_start_matches("android.permission."),
            declaration(key)?
        )})),
        _ => None,
    }
}

fn build_label(s: &Value) -> String {
    match s["build"].as_str().filter(|x| !x.is_empty()) {
        Some(b) => format!("Build {b}"),
        None => "The build".into(),
    }
}

/// What a permission key lets the app use, for a snippet's TODO text.
fn resource(key: &str) -> &str {
    match key {
        "NSCameraUsageDescription" => "camera",
        "NSMicrophoneUsageDescription" => "microphone",
        "NSPhotoLibraryUsageDescription" | "NSPhotoLibraryAddUsageDescription" => "photo library",
        "NSContactsUsageDescription" => "contacts access",
        "NSUserTrackingUsageDescription" => "tracking",
        "NSSpeechRecognitionUsageDescription" => "speech recognition",
        k if k.starts_with("NSLocation") => "location",
        _ => "data",
    }
}

/// A snippet for the project's config, unless the project's own text is already fine.
fn paste(project: Option<&Value>, key: &str) -> Option<Value> {
    let project = project?;
    let written = list(&project["permissions"])
        .iter()
        .filter(|p| p["key"] == key && locale(p) == "en")
        .any(|p| p["purpose"].as_str().is_some_and(|s| !weak(s)));
    if written {
        return None;
    }
    let into = project["infoPlist"].as_str()?;
    let todo = format!("TODO: say what the {} is for", resource(key));
    let text = if into.starts_with("app.json") {
        format!("\"{key}\": \"{todo}\"")
    } else {
        format!("<key>{key}</key>\n<string>{todo}</string>")
    };
    Some(json!({"into":into,"text":text}))
}

/// The snapshot closest to what the store gets.
fn latest<'a>(all: &'a [Value], store: &str) -> Option<&'a Value> {
    all.iter()
        .filter(|s| s["store"] == store)
        .max_by_key(|s| rank(s))
}
fn at<'a>(all: &'a [Value], store: &str, level: &str) -> Option<&'a Value> {
    all.iter()
        .find(|s| s["store"] == store && s["level"] == level)
}
fn has_text(s: &Value, key: &str) -> bool {
    // Saving to the library only needs the "add" key.
    let fits = |k: &Value| {
        k == key
            || key == "NSPhotoLibraryUsageDescription" && k == "NSPhotoLibraryAddUsageDescription"
    };
    // A translation without the Info.plist entry doesn't count.
    list(&s["permissions"])
        .iter()
        .any(|p| fits(&p["key"]) && locale(p) == "en")
        || list(&s["nestedPurposeKeys"]).iter().any(fits)
}

/// The code may then belong to an app that isn't in the build being checked.
fn several_apps(project: &Value) -> bool {
    project["appTargets"].as_u64().is_some_and(|n| n > 1)
}
/// AP-032: the code or a library needs a purpose string that isn't there.
fn missing_strings(all: &[Value]) -> Vec<Value> {
    let (Some(project), Some(last)) = (at(all, "ios", "project"), latest(all, "ios")) else {
        return vec![];
    };
    let certain = last["level"] == "project" || !several_apps(project);
    list(&project["uses"])
        .iter()
        .filter(|u| {
            let key = text(&u["key"]);
            !has_text(last, key) && (last["level"] != "project" || u["configured"] != true)
        })
        .map(|u| {
            let key = text(&u["key"]);
            let code = u["source"] != "dependency";
            let title = match (last["level"] == "project", code) {
                (false, _) => format!("{} has no {key}, but the app asks for it", build_label(last)),
                (true, true) => format!("{key} is missing, but the app asks for it"),
                (true, false) => format!("{key} is missing, and a library needs it"),
            };
            json!({"subject":key,"severity":if code && certain {"blocker"} else {"warning"},"level":last["level"],"title":title,"evidence":u["evidence"]})
        })
        .collect()
}

/// AP-040: the app's own code uses a required-reason API that its manifest doesn't declare.
/// A warning: Apple documents a refusal, but apps without a manifest still ship (seen Dec 2026).
fn undeclared_apis(all: &[Value]) -> Vec<Value> {
    let Some(project) = at(all, "ios", "project") else {
        return vec![];
    };
    let build = at(all, "ios", "submitted-build").filter(|b| b["privacyCategories"].is_array());
    let level = if build.is_some() {
        "submitted-build"
    } else {
        "project"
    };
    list(&project["apiUses"])
        .iter()
        .filter(|u| {
            let lists = |s: &Value, field: &str| list(&s[field]).contains(&u["category"]);
            let in_project = lists(project, "privacyCategories");
            !match build {
                // A framework target of the app keeps its manifest inside its own bundle.
                Some(b) => {
                    lists(b, "privacyCategories")
                        || in_project && lists(b, "nestedPrivacyCategories")
                }
                None => in_project,
            }
        })
        .map(|u| {
            let category = text(&u["category"]);
            let short = category.trim_start_matches("NSPrivacyAccessedAPICategory");
            json!({"subject":category,"severity":"warning","level":level,"title":format!("The privacy manifest doesn't declare why the app uses {short}"),"evidence":u["evidence"]})
        })
        .collect()
}

/// The Android snapshot that knows its target API level, the build first.
fn target_snapshot(all: &[Value]) -> Option<&Value> {
    all.iter()
        .filter(|s| s["store"] == "android" && s["targetSdk"].is_u64())
        .max_by_key(|s| rank(s))
}
/// AN-013: below the API level Google Play accepts.
fn old_target(all: &[Value]) -> Vec<Value> {
    let Some(s) = target_snapshot(all) else {
        return vec![];
    };
    let api = s["targetSdk"].as_u64().unwrap_or(PLAY_TARGET_API);
    if api >= PLAY_TARGET_API {
        return vec![];
    }
    // Watches, TVs, cars and headsets have lower limits, and Google's pages disagree on them.
    let (severity, title) = match s["formFactor"].as_str() {
        Some(form) => (
            "warning",
            format!("The app targets API {api}; check Google Play's limit for {form} apps"),
        ),
        None => (
            "blocker",
            format!("The app targets API {api}; Google Play requires {PLAY_TARGET_API}"),
        ),
    };
    vec![json!({"subject":"targetSdk","severity":severity,"level":s["level"],"title":title})]
}

/// Sources a rule needs that no snapshot has. A rule with any of these is "not run".
fn missing(rule: &str, store: &str, all: &[Value]) -> Vec<String> {
    let need = |ok: bool, what: &str| (!ok).then(|| format!("{store} {what}"));
    let found: Vec<Option<String>> = match rule {
        "AP-031" => ["project", "submitted-build"]
            .iter()
            .map(|level| need(at(all, store, level).is_some(), level))
            .collect(),
        "AP-032" | "AP-040" => {
            let field = if rule == "AP-032" { "uses" } else { "apiUses" };
            let project = at(all, store, "project");
            let scanned = project.is_some_and(|s| s[field].is_array());
            // Without a build, "missing" is only true if all the text could be read.
            let unread = project.is_some_and(|s| s["partial"] == true || s["unsure"] == true)
                && at(all, store, "submitted-build").is_none();
            vec![
                need(scanned, "source"),
                need(!(rule == "AP-032" && scanned && unread), "Info.plist"),
            ]
        }
        "AN-013" => vec![need(target_snapshot(all).is_some(), "targetSdk")],
        _ => vec![need(all.iter().any(|s| s["store"] == store), "snapshot")],
    };
    found.into_iter().flatten().collect()
}

fn rank(s: &Value) -> Option<usize> {
    LEVELS.iter().position(|l| s["level"] == *l)
}

pub fn run(snapshots: &Value, stores: Option<&Value>) -> Value {
    let all = list(snapshots);
    let ships = |store: &str| match stores {
        Some(v) => list(v).iter().any(|s| s == store),
        None => all.iter().any(|s| s["store"] == store),
    };
    let mut not_run = Vec::new();
    let mut incomplete = Vec::<String>::new();
    let mut rules_run = 0;
    let mut by_id = BTreeMap::<String, Value>::new();
    for info in RULES {
        let (rule, store) = (info.id, info.store);
        // Without a store list, rules for a store with no snapshots are "not run", as in 0.4.
        if stores.is_some() && !ships(store) {
            continue;
        }
        let missing = missing(rule, store, all);
        if !missing.is_empty() {
            if ships(store) {
                incomplete.extend(missing.iter().cloned());
            }
            not_run.push(json!({"ruleId":rule,"missing":missing}));
            continue;
        }
        rules_run += 1;
        let found = match rule {
            "AP-032" => missing_strings(all),
            "AP-040" => undeclared_apis(all),
            "AN-013" => old_target(all),
            _ => all
                .iter()
                .filter(|s| s["store"] == store)
                .filter(|s| rule != "AP-031" || s["level"] == "submitted-build")
                .flat_map(|s| list(&s["permissions"]).iter().map(move |p| (s, p)))
                .filter_map(|(s, p)| {
                    let mut f = issue(rule, s, p, all)?;
                    let key = text(&p["key"]);
                    let (subject, severity) = if rule == "AN-012" {
                        (key.to_owned(), "warning")
                    } else {
                        (format!("{key}:{}", locale(p)), "blocker")
                    };
                    f["subject"] = json!(subject);
                    f["severity"] = json!(severity);
                    f["level"] = s["level"].clone();
                    Some(f)
                })
                .collect(),
        };
        if rule == "AP-032"
            && found.iter().any(|f| f["level"] == "submitted-build")
            && at(all, store, "project").is_some_and(several_apps)
        {
            incomplete.push("ios appTargets".into());
        }
        for mut f in found {
            let subject = text(&f["subject"]).to_owned();
            let id = format!("{rule}:{store}:{subject}");
            if by_id.get(&id).is_some_and(|old| rank(old) >= rank(&f)) {
                continue;
            }
            let fields = f.as_object_mut().unwrap();
            fields.remove("subject");
            fields.retain(|_, v| !v.is_null());
            for (k, v) in [
                ("id", id.as_str()),
                ("ruleId", rule),
                ("store", store),
                ("closesWhen", info.closes),
                ("state", "open"),
                ("source", "deterministic"),
                ("why", info.why),
                ("fix", info.fix),
                ("docs", info.docs),
            ] {
                fields.insert(k.into(), json!(v));
            }
            if matches!(rule, "AP-R03" | "AP-030" | "AP-032") {
                let key = subject.strip_suffix(":en").unwrap_or(&subject);
                if let Some(snippet) = (!key.contains(':'))
                    .then(|| paste(at(all, store, "project"), key))
                    .flatten()
                {
                    fields.insert("paste".into(), snippet);
                }
            }
            by_id.insert(id, f);
        }
    }
    for store in ["ios", "android"] {
        if ships(store) && at(all, store, "submitted-build").is_none() {
            incomplete.push(format!("{store} submitted-build"));
        }
    }
    if all.iter().any(|s| s["partial"] == true) {
        incomplete.push("project".into());
    }
    incomplete.sort();
    incomplete.dedup();
    let mut findings: Vec<_> = by_id.into_values().collect();
    findings.sort_by_cached_key(|f| (f["severity"] == "warning", text(&f["id"]).to_lowercase()));
    let blockers = findings
        .iter()
        .filter(|f| f["severity"] == "blocker")
        .count();
    let (verdict, exit) = if rules_run == 0 {
        ("nothing-checked", 2)
    } else if blockers > 0 {
        ("blocked", 1)
    } else if incomplete.is_empty() {
        ("ready", 0)
    } else {
        ("partial", 0)
    };
    json!({"verdict":verdict,"findings":findings,"blockers":blockers,"warnings":findings.len()-blockers,"rulesRun":rules_run,"notRun":not_run,"incomplete":incomplete,"exitCode":exit})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_report() {
        let s = demo();
        validate(&s).unwrap();
        let result = run(&s, Some(&json!(["ios"])));
        assert_eq!(result["blockers"], 2);
        assert_eq!(result["exitCode"], 1);
        assert_eq!(result["rulesRun"], 5);
        assert_eq!(result["notRun"], json!([]));
    }
    #[test]
    fn drift() {
        assert!(same_after_settings("A. $(NAME) ${V}", "A. Hi 2"));
        assert!(!same_after_settings("A. $(NAME)", "Ax Hi"));
        assert!(!same_after_settings("A. $(NAME)", "A. "));
    }
    #[test]
    fn validation() {
        let mut s = demo();
        s[0]["permissions"][0]["locale"] = Value::Null;
        assert!(validate(&s).is_err());
        assert_eq!(run(&json!([]), None)["exitCode"], 2);
    }
    #[test]
    fn dedup() {
        let s = json!([{"store":"android","level":"project","permissions":[{"key":"android.permission.READ_SMS"}]},
 {"store":"android","level":"submitted-build","permissions":[{"key":"android.permission.READ_SMS"}]}]);
        let r = run(&s, None);
        assert_eq!(r["warnings"], 1);
        assert_eq!(r["findings"][0]["level"], "submitted-build");
        assert_eq!(
            r["notRun"][0]["missing"],
            json!(["ios project", "ios submitted-build"])
        );
    }
}
