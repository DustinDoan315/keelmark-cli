use crate::{builds::plist_json, scan};
use regex::Regex;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

const MERGE:&str="Libraries can add Android permissions when the app is built; checking the .aab sees the final list.";
macro_rules! re {
    ($pattern:literal) => {{
        static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| Regex::new($pattern).unwrap())
    }};
}
pub(crate) fn text(p: impl AsRef<Path>) -> String {
    let b = fs::read(p).unwrap_or_default();
    match b.as_slice() {
        [255, 254, ..] | [254, 255, ..] => String::from_utf16_lossy(
            &b[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|x| {
                    if b[0] == 255 {
                        u16::from_le_bytes([x[0], x[1]])
                    } else {
                        u16::from_be_bytes([x[0], x[1]])
                    }
                })
                .collect::<Vec<_>>(),
        ),
        _ => String::from_utf8_lossy(&b)
            .trim_start_matches('\u{feff}')
            .into(),
    }
}
fn data(p: impl AsRef<Path>) -> Value {
    serde_json::from_str(&text(p)).unwrap_or_default()
}
fn field(v: &Value) -> Option<String> {
    match v {
        Value::String(x) if !x.trim().is_empty() => Some(x.clone()),
        Value::Number(x) => Some(x.to_string()),
        _ => None,
    }
}
pub(crate) fn files(p: &Path, wanted: impl Fn(&str) -> bool, depth: usize) -> Vec<PathBuf> {
    let mut found = WalkDir::new(p)
        .max_depth(depth + 1)
        .into_iter()
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy();
            e.depth() == 0
                || !e.file_type().is_dir()
                || !(matches!(
                    n.as_ref(),
                    "node_modules"
                        | ".git"
                        | "Pods"
                        | "build"
                        | "DerivedData"
                        | ".build"
                        | ".gradle"
                        | ".expo"
                        | "dist"
                        | ".dart_tool"
                        | "vendor"
                        | "Carthage"
                        | "androidTest"
                        | "test"
                        | "debug"
                ) || n.ends_with("Tests"))
        })
        .flatten()
        .filter(|e| e.file_type().is_file() && e.file_name().to_str().is_some_and(&wanted))
        .map(|e| e.into_path())
        .collect::<Vec<_>>();
    found.sort_by_cached_key(|p| (p.components().count(), p.to_string_lossy().to_lowercase()));
    found
}

#[derive(Default)]
struct Side {
    id: Option<String>,
    version: Option<String>,
    build: Option<String>,
    found: bool,
    perms: BTreeMap<(String, String), Value>,
    target: Option<u64>,
    form: Option<&'static str>,
    /// Where a purpose string goes, for copy-paste fixes.
    plist: Option<String>,
    /// None when there was no iOS app code to scan.
    scanned: Option<[scan::Hits; 2]>,
    /// Keys set in config that isn't evaluated here (.xcconfig, XcodeGen, Tuist).
    configured: String,
    /// Some Info.plist could not be found or read, so "missing" would be a guess.
    unsure: bool,
    /// Application targets in the Xcode projects.
    apps: usize,
    privacy: Vec<String>,
}
impl Side {
    fn purpose(&mut self, key: &str, purpose: &str, locale: &str, replace: bool) {
        if !re!(r"^NS\w*UsageDescription$").is_match(key) {
            return;
        }
        let id = (key.to_owned(), locale.to_owned());
        let Some(entry) = self.perms.get_mut(&id) else {
            self.perms
                .insert(id, json!({"key":key,"locale":locale,"purpose":purpose}));
            return;
        };
        if entry["purpose"] == purpose {
            return;
        }
        // Another target or build flavour has its own text; a build may match any of them.
        let other = if replace {
            std::mem::replace(&mut entry["purpose"], json!(purpose))
        } else {
            json!(purpose)
        };
        match entry["variants"].as_array_mut() {
            Some(v) => v.push(other),
            None => entry["variants"] = json!([other]),
        }
    }
    fn purposes(&mut self, obj: &Value, locale: &str, replace: bool) {
        for (k, v) in obj.as_object().into_iter().flatten() {
            if let Some(s) = v.as_str() {
                self.purpose(k, s, locale, replace)
            }
        }
    }
    fn android_perm(&mut self, k: &str) {
        self.perms
            .insert((k.into(), "en".into()), json!({"key":k,"locale":"en"}));
    }
    fn ios_id(&mut self, s: String) {
        if !re!(r"(?i)tests?$").is_match(&s) && self.id.as_ref().is_none_or(|id| s.len() < id.len())
        {
            self.id = Some(s)
        }
    }
}
fn literal(s: &str) -> bool {
    !s.trim().is_empty() && !s.contains("$(") && !s.contains("${")
}
fn unescape(s: &str) -> String {
    re!(r#"\\(["\\n])"#)
        .replace_all(s, |caps: &regex::Captures| match &caps[1] {
            "n" => "\n",
            "\\" => "\\",
            _ => "\"",
        })
        .into_owned()
}
/// Required-reason categories a privacy manifest declares, with their reason codes.
pub(crate) fn declared_reasons(manifest: &Value) -> BTreeMap<String, String> {
    manifest["NSPrivacyAccessedAPITypes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let mut codes: Vec<_> = t["NSPrivacyAccessedAPITypeReasons"]
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            codes.sort();
            let category = field(&t["NSPrivacyAccessedAPIType"])?;
            (!codes.is_empty()).then(|| (category, codes.join(", ")))
        })
        .collect()
}
/// Form factors with their own target API limits, unless the feature is optional.
pub(crate) fn form_factor(feature: &str, required: Option<&str>) -> Option<&'static str> {
    if required == Some("false") {
        return None;
    }
    match feature {
        "android.hardware.type.watch" => Some("Wear OS"),
        "android.software.leanback" => Some("Android TV"),
        "android.hardware.type.automotive" => Some("Android Automotive"),
        f if f.starts_with("android.software.xr") => Some("Android XR"),
        _ => None,
    }
}
/// Look for permission and required-reason API use in the app's own native code.
fn scan_ios(side: &mut Side, root: &Path, dir: &Path) {
    side.scanned = Some(scan::sources(root, dir));
    for p in files(root, |n| n == "PrivacyInfo.xcprivacy", 8) {
        if let Ok(v) = plist_json(&fs::read(p).unwrap_or_default()) {
            side.privacy.extend(declared_reasons(&v).into_keys());
        }
    }
    let generator = |n: &str| matches!(n, "project.yml" | "project.yaml" | "Project.swift");
    let helpers = files(&root.join("Tuist"), |n| n.ends_with(".swift"), 6);
    for p in files(root, generator, 6).into_iter().chain(helpers) {
        side.configured += &text(p);
    }
}
/// True when the build settings name macOS and never an iPhone.
fn mac_only(settings: &str) -> bool {
    settings.contains("macosx")
        && !settings.contains("iphoneos")
        && !settings.contains("IPHONEOS_DEPLOYMENT_TARGET")
        && (settings.contains("SUPPORTED_PLATFORMS") || !settings.contains("SDKROOT = auto"))
}
fn ios(root: &Path, dir: &Path) -> Side {
    let mut side = Side::default();
    let pbxprojs: Vec<_> = files(root, |n| n == "project.pbxproj", 4)
        .into_iter()
        .map(text)
        .collect();
    let xcconfigs: Vec<_> = files(root, |n| n.ends_with(".xcconfig"), 6)
        .into_iter()
        .map(text)
        .collect();
    side.configured = xcconfigs.join("\n");
    let projects = pbxprojs.concat();
    side.apps = projects
        .matches("\"com.apple.product-type.application\"")
        .count();
    let settings = format!("{projects}\n{}", side.configured);
    // Targets can name their file anything, e.g. Brand/Main.plist or $(TARGET_NAME)-Info.plist.
    let mut named = vec![];
    for c in
        re!(r#"(?m)(?:^|[^A-Z_])INFOPLIST_FILE(?:\[[^\]]*\])?"?\s*=\s*(?:"([^"]+)"|([^;\n]+))"#)
            .captures_iter(&settings)
    {
        let path = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        let path = path.split(" //").next().unwrap_or_default().trim();
        let name = path.rsplit('/').next().unwrap_or_default();
        if path.contains("Test") || path.is_empty() {
            continue;
        }
        side.unsure |= name.contains('$');
        if name.ends_with(".plist") {
            let parts: Vec<_> = re!(r"\$\([^)]*\)|\$\{[^}]*\}")
                .split(name)
                .map(regex::escape)
                .collect();
            named.push((Regex::new(&format!("^{}$", parts.join(".+"))), false));
        }
    }
    let plists = files(
        root,
        |n| {
            n == "Info.plist"
                || named
                    .iter()
                    .any(|(r, _)| r.as_ref().is_ok_and(|r| r.is_match(n)))
        },
        7,
    );
    for p in plists {
        let file = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        for (pattern, seen) in &mut named {
            *seen |= pattern.as_ref().is_ok_and(|r| r.is_match(file));
        }
        let Ok(obj) = plist_json(&fs::read(&p).unwrap_or_default()) else {
            side.unsure = true;
            continue;
        };
        side.found = true;
        side.purposes(&obj, "en", false);
        let extension = !obj["NSExtension"].is_null() || obj["CFBundlePackageType"] == "FMWK";
        if side.plist.is_none() && !extension {
            let name = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy();
            side.plist = Some(name.replace('\\', "/"));
        }
        let get = |key: &str| field(&obj[key]).filter(|s| literal(s));
        side.version = side.version.or_else(|| get("CFBundleShortVersionString"));
        side.build = side.build.or_else(|| get("CFBundleVersion"));
        if let Some(id) = get("CFBundleIdentifier") {
            side.ios_id(id)
        }
    }
    side.unsure |= named.iter().any(|(_, seen)| !seen);
    for s in &pbxprojs {
        side.found |= !s.is_empty();
        for c in re!(r#"(INFOPLIST_KEY_NS\w*UsageDescription|PRODUCT_BUNDLE_IDENTIFIER|MARKETING_VERSION|CURRENT_PROJECT_VERSION)(?:\[[^\]]*\])?"?\s*=\s*(?:"((?:[^"\\]|\\.)*)"|([^;\s]+))\s*;"#).captures_iter(s){
 let value=c.get(2).map_or_else(||c[3].to_owned(),|m|unescape(m.as_str()));
 if let Some(key)=c[1].strip_prefix("INFOPLIST_KEY_"){side.purpose(key,&value,"en",false)}
 else if literal(&value){match &c[1]{
 "PRODUCT_BUNDLE_IDENTIFIER"=>side.ios_id(value),
 "MARKETING_VERSION" if side.version.is_none()=>side.version=Some(value),
 "CURRENT_PROJECT_VERSION" if side.build.is_none()=>side.build=Some(value),
 _=>{}
 }}
 }
    }
    for p in files(root, |n| n == "InfoPlist.strings", 8) {
        let Some(lang) = p
            .parent()
            .and_then(Path::file_name)
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix(".lproj"))
        else {
            continue;
        };
        let s = text(&p);
        side.found |= !s.is_empty();
        let clean = re!(r"(?ms)/\*.*?\*/|^\s*//[^\n]*").replace_all(&s, "");
        for c in re!(r#""?([A-Za-z0-9_.-]+)"?\s*=\s*"((?:[^"\\]|\\.)*)"\s*;"#).captures_iter(&clean)
        {
            side.purpose(
                &c[1],
                &unescape(&c[2]),
                if lang == "Base" { "en" } else { lang },
                true,
            );
        }
    }
    for p in files(root, |n| n == "InfoPlist.xcstrings", 8) {
        for (key, entry) in data(p)["strings"].as_object().into_iter().flatten() {
            for (lang, v) in entry["localizations"].as_object().into_iter().flatten() {
                if let Some(value) = v["stringUnit"]["value"].as_str() {
                    side.purpose(key, value, lang, true);
                }
            }
        }
    }
    if side.found && !mac_only(&settings) {
        scan_ios(&mut side, root, dir);
    }
    side
}

fn is_gradle(name: &str) -> bool {
    matches!(name, "build.gradle" | "build.gradle.kts")
}
/// The target API level, if the file writes one number and nothing else for it. Variables,
/// catalogs and files with several values (lint, flavours) are not guessed.
fn target_sdk(gradle: &str) -> Option<u64> {
    let code = re!(r"//[^\n]*|/\*[\s\S]*?\*/").replace_all(gradle, "");
    let mut values = re!(r"\btargetSdk(?:Version)?\b\s*[=(]?\s*(\d+)?")
        .captures_iter(&code)
        .map(|c| c.get(1)?.as_str().parse::<u64>().ok());
    let first = values.next()??;
    values.all(|v| v == Some(first)).then_some(first)
}
fn android(root: &Path) -> Result<Side, String> {
    const ANDROID: &str = "http://schemas.android.com/apk/res/android";
    const TOOLS: &str = "http://schemas.android.com/tools";
    let mut side = Side::default();
    let mut removed = vec![];
    let mut forms = vec![];
    for p in files(root, |n| n == "AndroidManifest.xml", 7) {
        if !p
            .strip_prefix(root)
            .unwrap_or(&p)
            .ancestors()
            .any(|dir| dir.ends_with("src/main"))
        {
            continue;
        }
        let xml = text(&p);
        let doc = roxmltree::Document::parse(&xml)
            .map_err(|e| format!("Could not read {}: {e}", p.display()))?;
        let manifest = doc.root_element();
        if !manifest.has_tag_name("manifest") {
            return Err(format!("Expected <manifest> in {}", p.display()));
        }
        side.found = true;
        if side.id.is_none() {
            side.id = manifest
                .attribute("package")
                .filter(|id| literal(id))
                .map(str::to_owned);
        }
        for node in manifest.children().filter(|n| {
            n.has_tag_name("uses-permission") || n.has_tag_name("uses-permission-sdk-23")
        }) {
            if let Some(name) = node.attribute((ANDROID, "name")) {
                if node.attribute((TOOLS, "node")) == Some("remove") {
                    removed.push(name.to_owned());
                } else {
                    side.android_perm(name);
                }
            }
        }
        for node in manifest
            .children()
            .filter(|n| n.has_tag_name("uses-feature"))
        {
            let name = node.attribute((ANDROID, "name")).unwrap_or_default();
            let required = node.attribute((ANDROID, "required"));
            if node.attribute((TOOLS, "node")) != Some("remove") {
                forms.extend(form_factor(name, required).map(|form| (p.clone(), form)));
            }
        }
    }
    for k in removed {
        side.perms.remove(&(k, "en".into()));
    }
    let mut apps = vec![];
    let mut namespace = None;
    for p in files(root, is_gradle, 4) {
        let s = text(&p);
        let get = |r: &Regex| r.captures(&s).map(|c| c[1].to_owned());
        let id = get(re!(r#"applicationId\s*=?\s*["']([^"']+)["']"#)).filter(|id| literal(id));
        if let Some(id) = id {
            let target = target_sdk(&s).or_else(|| {
                // React Native keeps the number in the root build.gradle.
                re!(r"\btargetSdk(?:Version)?\b[^\n]*\bext\b")
                    .is_match(&s)
                    .then(|| files(root, is_gradle, 0))?
                    .iter()
                    .find_map(|p| target_sdk(&text(p)))
            });
            let module = p.parent().unwrap_or(root).to_path_buf();
            apps.push((module, id, target, s));
        } else if apps.is_empty() && namespace.is_none() {
            namespace = get(re!(r#"namespace\s*=?\s*["']([^"']+)["']"#));
        }
    }
    // Demo, wear and benchmark apps often sit next to the real one, which is usually "app".
    let main = apps.iter().position(|(dir, ..)| dir.ends_with("app"));
    let same = apps.windows(2).all(|w| w[0].2 == w[1].2);
    if apps.is_empty() {
        side.id = side.id.or(namespace);
    } else {
        let (module, id, target, s) = apps.swap_remove(main.unwrap_or(0));
        let get = |r: &Regex| r.captures(&s).map(|c| c[1].to_owned());
        side.id = Some(id);
        side.found = true;
        side.version = get(re!(r#"versionName\s*=?\s*["']([^"']+)["']"#));
        side.build = get(re!(r"versionCode\s*=?\s*(\d+)"));
        side.target = target.filter(|_| main.is_some() || same);
        side.form = forms
            .into_iter()
            .find(|(p, _)| p.starts_with(&module))
            .map(|(_, form)| form);
    }
    Ok(side)
}

fn introspect(dir: &Path, bin: &Path) -> Result<Value, String> {
    use std::{
        io::{Read, Seek},
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let mut out = tempfile::tempfile().map_err(|e| e.to_string())?;
    let mut err = tempfile::tempfile().map_err(|e| e.to_string())?;
    let mut child = Command::new(bin)
        .args(["config", "--type", "introspect", "--json"])
        .current_dir(dir)
        .envs([
            ("EXPO_NO_TELEMETRY", "1"),
            ("EXPO_OFFLINE", "1"),
            ("CI", "1"),
            ("NO_COLOR", "1"),
        ])
        .stdin(Stdio::null())
        .stdout(out.try_clone().map_err(|e| e.to_string())?)
        .stderr(err.try_clone().map_err(|e| e.to_string())?)
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    let limit = 32 * 1024 * 1024;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(60)
            || [&out, &err]
                .iter()
                .any(|f| f.metadata().is_ok_and(|m| m.len() > limit))
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Expo exceeded the time or output limit".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    if !status.success() {
        let mut s = String::new();
        let _ = err.rewind();
        let _ = err.take(4096).read_to_string(&mut s);
        return Err(s
            .lines()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or("Expo failed")
            .into());
    }
    out.rewind().map_err(|e| e.to_string())?;
    let mut s = String::new();
    out.take(limit)
        .read_to_string(&mut s)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&s[s.find('{').ok_or("Expo printed no config")?..])
        .map_err(|e| e.to_string())
}
fn expo(dir: &Path, allow_exec: bool, notes: &mut Vec<String>) -> Result<Value, String> {
    let bin = dir.join(if cfg!(windows) {
        "node_modules/.bin/expo.cmd"
    } else {
        "node_modules/.bin/expo"
    });
    let why = if !bin.exists() {
        "Dependencies aren't installed, so Expo's CLI isn't available".into()
    } else if !allow_exec {
        "Read-only checks skip Expo config plugins".into()
    } else {
        match introspect(dir, &bin) {
            Ok(v) if v.is_object() => return Ok(v),
            Ok(_) => return Err("Expo returned no config.".into()),
            Err(e) => format!("Expo couldn't load the config ({e})"),
        }
    };
    let v = data(dir.join("app.json"));
    if !v.is_object() || dir.join("app.config.ts").exists() || dir.join("app.config.js").exists() {
        if !allow_exec && bin.exists() {
            return Err(format!(
                "{why}. Run keelmark check from a trusted project folder."
            ));
        }
        return Err(format!(
            "{why}. Run your package manager's install in this folder, then check again."
        ));
    }
    notes.push(format!("{why}; read app.json directly. Config plugins didn't run, so purpose strings and permissions they add are missing. Install dependencies for the full picture."));
    Ok(if v["expo"].is_object() {
        v["expo"].clone()
    } else {
        v
    })
}
fn expo_sides(dir: &Path, c: &Value) -> (Side, Side) {
    let mut i = Side {
        id: field(&c["ios"]["bundleIdentifier"]),
        build: field(&c["ios"]["buildNumber"]),
        ..Default::default()
    };
    let mut a = Side {
        id: field(&c["android"]["package"]),
        build: field(&c["android"]["versionCode"]),
        ..Default::default()
    };
    let mods = &c["_internal"]["modResults"];
    let info = &mods["ios"]["infoPlist"];
    i.purposes(
        if info.is_object() {
            info
        } else {
            &c["ios"]["infoPlist"]
        },
        "en",
        false,
    );
    // Without a committed ios folder, the app's own native code is in local Expo modules.
    scan_ios(&mut i, &dir.join("modules"), dir);
    i.privacy
        .extend(declared_reasons(&c["ios"]["privacyManifests"]).into_keys());
    i.plist = Some("app.json, under expo.ios.infoPlist".into());
    a.target = c["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p[0] == "expo-build-properties")
        .and_then(|p| p[1]["android"]["targetSdkVersion"].as_u64());
    for (locale, v) in c["locales"].as_object().into_iter().flatten() {
        let d = if let Some(path) = v.as_str() {
            data(dir.join(path))
        } else {
            v.clone()
        };
        i.purposes(
            if d["ios"].is_object() { &d["ios"] } else { &d },
            locale,
            true,
        );
    }
    let normalize = |s: &str| {
        if s.contains('.') {
            s.to_owned()
        } else {
            format!("android.permission.{s}")
        }
    };
    let manifest = &mods["android"]["manifest"]["manifest"];
    if manifest.is_object() {
        for tag in ["uses-permission", "uses-permission-sdk-23"] {
            for v in manifest[tag].as_array().into_iter().flatten() {
                let attrs = &v["$"];
                if attrs["tools:node"] != "remove" {
                    if let Some(key) = field(&attrs["android:name"]) {
                        a.android_perm(&key)
                    }
                }
            }
        }
    } else {
        for k in c["android"]["permissions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            a.android_perm(&normalize(k))
        }
    }
    for k in c["android"]["blockedPermissions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        a.perms.remove(&(normalize(k), "en".into()));
    }
    (i, a)
}
pub fn read(dir: &Path) -> Result<Value, String> {
    read_project(dir, true)
}
pub fn read_static(dir: &Path) -> Result<Value, String> {
    read_project(dir, false)
}
fn read_project(path: &Path, allow_exec: bool) -> Result<Value, String> {
    let dir = std::path::absolute(path).map_err(|e| e.to_string())?;
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let pkg = data(dir.join("package.json"));
    let mut deps = ["dependencies", "devDependencies"]
        .iter()
        .flat_map(|k| {
            pkg[*k]
                .as_object()
                .into_iter()
                .flat_map(|m| m.keys().map(String::as_str))
        })
        .collect::<Vec<_>>();
    deps.sort();
    let has = |s: &str| dir.join(s).exists();
    let stack = if deps.contains(&"expo") {
        "expo"
    } else if deps.contains(&"react-native") {
        "react-native"
    } else if has("pubspec.yaml") {
        "flutter"
    } else if files(&dir, |n| n == "build.gradle.kts", 2)
        .iter()
        .any(|p| re!(r"(?i)kotlin\W{0,2}multiplatform").is_match(&text(p)))
    {
        "kmp"
    } else if has("Package.swift") || !files(&dir, |n| n == "project.pbxproj", 3).is_empty() {
        "swift"
    } else if [
        "settings.gradle",
        "settings.gradle.kts",
        "build.gradle",
        "build.gradle.kts",
    ]
    .into_iter()
    .any(has)
    {
        "kotlin"
    } else {
        return Err(format!(
            "No app project found in {}. Run Keelmark in your app's folder, or try --demo.",
            dir.display()
        ));
    };
    let pubspec = text(dir.join("pubspec.yaml"));
    let mut needs: Vec<(&str, String)> = vec![];
    if stack == "react-native" {
        needs.extend(
            deps.iter().filter_map(|d| {
                scan::library_need(d).map(|key| (key, format!("package.json: {d}")))
            }),
        );
    } else if stack == "flutter" {
        needs.extend(
            re!(r"(?m)^  ([a-z_0-9]+):")
                .captures_iter(&pubspec)
                .filter_map(|c| {
                    scan::library_need(&c[1]).map(|key| (key, format!("pubspec.yaml: {}", &c[1])))
                }),
        );
    }
    deps.retain(|d|re!("(?i)sentry|posthog|firebase|amplitude|mixpanel|segment|onesignal|branch|appsflyer|adjust|facebook|fbsdk|google-mobile-ads|admob|revenuecat|purchases|datadog|bugsnag|instabug|clevertap|braze|intercom").is_match(d));
    let mut name = dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut notes = vec![];
    let mut status = "ok";
    let mut stores = vec![];
    let mut runtime = None;
    let (i, a, version);
    if stack == "expo" {
        let c = expo(&dir, allow_exec, &mut notes)?;
        if !notes.is_empty() {
            status = "partial"
        }
        notes.push(MERGE.into());
        name = field(&c["slug"])
            .or_else(|| field(&c["name"]))
            .unwrap_or(name);
        runtime = field(&c["runtimeVersion"]);
        version = field(&c["version"]);
        if let Some(arr) = c["platforms"].as_array() {
            for p in arr {
                match p.as_str() {
                    Some("ios") => stores.push("ios"),
                    Some("android") => stores.push("android"),
                    _ => {}
                }
            }
        } else {
            stores.extend(["ios", "android"])
        }
        let (mut left, mut right) = expo_sides(&dir, &c);
        let ignored = text(dir.join(".gitignore"));
        for (folder, side) in [("ios", &mut left), ("android", &mut right)] {
            if has(folder)
                && !ignored
                    .lines()
                    .any(|l| l.trim().trim_matches('/') == folder)
            {
                let mut native = if folder == "ios" {
                    ios(&dir.join(folder), &dir)
                } else {
                    android(&dir.join(folder))?
                };
                if native.found {
                    // Local Expo modules are built into the app too.
                    if let (Some(hits), Some(modules)) = (&mut native.scanned, side.scanned.take())
                    {
                        for (all, more) in hits.iter_mut().zip(modules) {
                            for (key, at) in more {
                                all.entry(key).or_insert(at);
                            }
                        }
                        native.privacy.append(&mut side.privacy);
                    }
                    if native.id.is_none() {
                        native.id = side.id.take();
                    }
                    *side = native;
                    notes.push(format!("Read {folder}/ instead of the Expo config: the folder is committed, so builds use it."));
                }
            }
        }
        i = left;
        a = right;
    } else {
        if stack == "swift"
            || (stack != "kotlin" && (has("ios") || stack == "kmp" && has("iosApp")))
        {
            stores.push("ios")
        }
        if matches!(stack, "kotlin" | "kmp") || stack != "swift" && has("android") {
            stores.push("android")
        }
        i = match stack {
            "kotlin" => Side::default(),
            "swift" | "kmp" => ios(&dir, &dir),
            _ => ios(&dir.join("ios"), &dir),
        };
        a = match stack {
            "swift" => Side::default(),
            "kotlin" | "kmp" => android(&dir)?,
            _ => android(&dir.join("android"))?,
        };
        version = i.version.clone().or_else(|| a.version.clone());
        if stack == "swift" && !i.found {
            status = "partial";
            notes.push(
                "Found the Xcode project but no Info.plist or project.pbxproj to read.".into(),
            )
        }
        if !matches!(stack, "swift" | "kotlin") {
            notes.push(MERGE.into())
        }
    }
    let mut app = json!({"name":name,"stack":stack});
    if let Some(id) = &i.id {
        app["iosBundleId"] = json!(id)
    }
    if let Some(id) = &a.id {
        app["androidPackage"] = json!(id)
    }
    let mut snapshots = vec![];
    for store in &stores {
        let side = if *store == "ios" { &i } else { &a };
        let mut snapshot = json!({"app":name,"store":store,"level":"project","version":side.version.as_ref().or(version.as_ref()),"build":side.build,"runtimeVersion":runtime,"permissions":side.perms.values().collect::<Vec<_>>(),"sdks":deps,"capturedAt":now,"partial":(status == "partial").then_some(true)});
        if *store == "android" {
            snapshot["targetSdk"] = json!(side.target);
            snapshot["formFactor"] = json!(side.form);
        } else {
            snapshot["infoPlist"] = json!(side.plist);
            snapshot["unsure"] = json!(side.unsure.then_some(true));
            snapshot["appTargets"] = json!(side.apps);
            snapshot["privacyCategories"] = json!(side.privacy);
            if let Some([permissions, apis]) = &side.scanned {
                let code = permissions.iter().map(|(key, at)| (*key, at, "code"));
                let libraries = needs
                    .iter()
                    .filter(|(key, _)| !permissions.contains_key(key))
                    .map(|(key, at)| (*key, at, "dependency"));
                snapshot["uses"] = code
                    .chain(libraries)
                    .map(|(key, at, source)| json!({"key":key,"evidence":at,"source":source,"configured":side.configured.contains(key)}))
                    .collect();
                snapshot["apiUses"] = apis
                    .iter()
                    .map(|(category, at)| json!({"category":category,"evidence":at}))
                    .collect();
            }
        }
        snapshot
            .as_object_mut()
            .unwrap()
            .retain(|_, v| !v.is_null());
        snapshots.push(snapshot)
    }
    if stores.contains(&"ios") && stores.contains(&"android") {
        stores.push("both")
    }
    Ok(
        json!({"source":"project","status":status,"snapshots":snapshots,"notes":notes,"readAt":now,"dir":dir,"app":app,"stores":stores}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn static_checks_never_call_expo() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::write(dir.join("package.json"), r#"{"dependencies":{"expo":"1"}}"#).unwrap();
        fs::write(dir.join("app.json"),r#"{"expo":{"platforms":["ios"],"ios":{"infoPlist":{"NSCameraUsageDescription":"test"}}}}"#).unwrap();
        fs::create_dir_all(dir.join("node_modules/.bin")).unwrap();
        for name in ["expo", "expo.cmd"] {
            fs::write(
                dir.join("node_modules/.bin").join(name),
                "invalid executable",
            )
            .unwrap();
        }
        let result = read_static(dir).unwrap();
        assert_eq!(result["stores"], json!(["ios"]));
        assert_eq!(result["snapshots"][0]["permissions"][0]["purpose"], "test");
        assert!(result["notes"][0].as_str().unwrap().contains("skip Expo"));
        fs::write(dir.join("app.config.ts"), "").unwrap();
        assert!(read_static(dir).is_err());
    }
    #[test]
    fn platforms_follow_the_project_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::create_dir(dir.join("iosApp")).unwrap();
        fs::write(
            dir.join("build.gradle.kts"),
            r#"plugins { kotlin("multiplatform") }"#,
        )
        .unwrap();
        let result = read(dir).unwrap();
        assert_eq!(result["app"]["stack"], "kmp");
        assert_eq!(result["stores"], json!(["ios", "android", "both"]));
        fs::write(
            dir.join("package.json"),
            r#"{"dependencies":{"react-native":"1"}}"#,
        )
        .unwrap();
        fs::create_dir(dir.join("android")).unwrap();
        let result = read(dir).unwrap();
        assert_eq!(result["app"]["stack"], "react-native");
        assert_eq!(result["stores"], json!(["android"]));
    }
    #[test]
    fn reads_real_projects() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packages/core/test/fixtures");
        for (fixture, stack, build) in [
            ("swift-app", "swift", "7"),
            ("kotlin-app", "kotlin", "12"),
            ("expo-static", "expo", "82"),
        ] {
            let result = read(&root.join(fixture)).unwrap();
            assert_eq!(result["app"]["stack"], stack);
            assert_eq!(result["snapshots"][0]["build"], build);
        }
        assert!(read(&root.join("not-an-app"))
            .unwrap_err()
            .starts_with("No app project found"));
    }
}
