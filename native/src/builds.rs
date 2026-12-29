use crate::project::{declared_reasons, form_factor};
use chrono::{SecondsFormat, Utc};
use prost::Message;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};
use zip::ZipArchive;
type BuildResult<T> = Result<T, Box<dyn std::error::Error>>;
const MERGE:&str="Libraries can add Android permissions when the app is built; checking the .aab sees the final list.";
const PLACES: &[&str] = &[
    "",
    "build",
    "dist",
    "ios/build",
    "android/app/build/outputs/bundle/release",
    "app/build/outputs/bundle/release",
    "androidApp/build/outputs/bundle/release",
    "composeApp/build/outputs/bundle/release",
    "build/app/outputs/bundle/release",
];

fn newest(dir: &Path, kind: &str) -> Option<(PathBuf, SystemTime)> {
    let mut found = None;
    for place in PLACES {
        let Ok(files) = dir.join(place).read_dir() else {
            continue;
        };
        let mut paths: Vec<_> = files
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == kind))
            .collect();
        paths.sort();
        for path in paths {
            let Ok(info) = path.metadata() else { continue };
            let Ok(time) = info.modified() else { continue };
            if info.is_file() && found.as_ref().is_none_or(|(_, t)| time > *t) {
                found = Some((path, time))
            }
        }
    }
    found
}

fn ago(time: SystemTime) -> String {
    let mins = (time.elapsed().unwrap_or_default().as_secs() + 30) / 60;
    let hours = (mins + 30) / 60;
    match mins {
        0 => "just now".into(),
        1..60 => format!("{mins} min ago"),
        _ if hours < 48 => format!("{hours} h ago"),
        _ => format!("{} days ago", (hours + 12) / 24),
    }
}

pub fn read(dir: &Path, app: &Value, ipa: Option<&str>, aab: Option<&str>, auto: bool) -> Value {
    let mut targets = vec![];
    for (ios, opt) in [(true, ipa), (false, aab)] {
        if let Some(p) = opt.filter(|s| !s.is_empty()) {
            targets.push((
                ios,
                std::path::absolute(p).unwrap_or_else(|_| p.into()),
                None,
            ));
        } else if auto {
            if let Some((path, time)) = newest(dir, if ios { "ipa" } else { "aab" }) {
                targets.push((ios, path, Some(time)));
            }
        }
    }
    targets.sort_by_key(|t| t.2.is_some());
    let mut snapshots = vec![];
    let mut used = vec![];
    let mut notes = vec![];
    let mut errors = vec![];
    for (ios, path, time) in targets {
        let shown = if time.is_some() {
            path.strip_prefix(dir).unwrap_or(&path)
        } else {
            &path
        }
        .display();
        let mut build = match archive(&path, ios) {
            Ok(b) => b,
            Err(e) => {
                let message = format!("Couldn't read {shown}: {e}");
                if time.is_none() {
                    errors.push(message.clone());
                }
                notes.push(message);
                continue;
            }
        };
        if let (Some(expected), Some(id)) = (
            app[if ios { "iosBundleId" } else { "androidPackage" }].as_str(),
            build["id"].as_str(),
        ) {
            if expected != id && !expected.is_empty() && !id.is_empty() {
                let message =
                    format!("Skipped {shown}: it's {id}, but this project is {expected}.");
                if time.is_none() {
                    errors.push(message.clone());
                }
                notes.push(message);
                continue;
            }
        }
        let mut parts = vec![];
        if let Some(v) = build["version"].as_str() {
            parts.push(v.to_string());
        }
        if let Some(b) = build["build"].as_str() {
            parts.push(format!("build {b}"));
        }
        if parts.is_empty() {
            parts.push("no version".into())
        }
        if let Some(t) = time {
            parts.push(format!("built {}", ago(t)))
        }
        notes.push(format!("Read {shown} ({}).", parts.join(", ")));
        used.push(path);
        build["store"] = json!(if ios { "ios" } else { "android" });
        build["level"] = json!("submitted-build");
        build["app"] = app["name"].clone();
        build["sdks"] = json!([]);
        build["capturedAt"] = json!(Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true));
        build
            .as_object_mut()
            .unwrap()
            .retain(|k, v| k != "id" && !v.is_null());
        snapshots.push(build);
    }
    json!({"notes":notes,"snapshots":snapshots,"used":used,"errors":errors})
}

pub fn combined_notes(notes: &Value, builds: &Value) -> Value {
    let array = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let android = array(&builds["snapshots"])
        .iter()
        .any(|s| s["store"] == "android");
    Value::Array(
        array(notes)
            .into_iter()
            .filter(|s| !android || s != MERGE)
            .chain(array(&builds["notes"]))
            .collect(),
    )
}

// Never extract files onto disk. Cap actual decompressed bytes across all selected entries.
pub fn archive(path: &Path, ios: bool) -> BuildResult<Value> {
    let mut zip = ZipArchive::new(File::open(path)?)?;
    let mut left = 32 * 1024 * 1024u64;
    let mut files = BTreeMap::new();
    for name in zip.file_names() {
        if !ios {
            if name == "base/manifest/AndroidManifest.xml" {
                files.insert(name.to_string(), name.to_string());
            }
            continue;
        }
        let Some((bundle, rest)) = name
            .strip_prefix("Payload/")
            .and_then(|s| s.split_once('/'))
        else {
            continue;
        };
        if !bundle.ends_with(".app") {
            continue;
        }
        if matches!(
            rest,
            "Info.plist"
                | "Expo.plist"
                | "PrivacyInfo.xcprivacy"
                | "EXUpdates.bundle/app.manifest"
                | "app.manifest"
        ) || rest
            .strip_suffix(".lproj/InfoPlist.strings")
            .is_some_and(|l| !l.contains('/'))
            || rest.ends_with("/PrivacyInfo.xcprivacy")
            || rest.ends_with(".app/Info.plist")
            || rest.ends_with(".appex/Info.plist")
        {
            files.insert(rest.to_string(), name.to_string());
        }
    }
    let mut get = |name: &str| -> BuildResult<Vec<u8>> {
        let mut buf = vec![];
        let n = zip.by_name(name)?.take(left + 1).read_to_end(&mut buf)?;
        left = left
            .checked_sub(n as u64)
            .ok_or("Build metadata exceeds 32 MiB")?;
        Ok(buf)
    };
    if !ios {
        let name = files
            .values()
            .next()
            .ok_or("No base/manifest/AndroidManifest.xml inside; is this an .aab?")?;
        return android(&get(name)?);
    }
    let info = plist_dict(&get(files
        .get("Info.plist")
        .ok_or("No Payload/*.app/Info.plist inside; is this an .ipa?")?)?)?;
    let mut perms = BTreeMap::new();
    let mut add = |dict: &plist::Dictionary, locale: &str| {
        for (key, v) in dict {
            if key.starts_with("NS")
                && key.ends_with("UsageDescription")
                && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                if let Some(text) = v.as_string() {
                    perms.insert(
                        (key.clone(), locale.to_string()),
                        json!({"key":key,"purpose":text,"locale":locale}),
                    );
                }
            }
        }
    };
    add(&info, "en");
    let mut runtime = None;
    let mut update = None;
    let mut privacy = [vec![], vec![]];
    let mut reasons = BTreeMap::new();
    let mut nested = BTreeSet::new();
    for (rest, name) in files {
        if let Some(locale) = rest.strip_suffix(".lproj/InfoPlist.strings") {
            let bytes = get(&name)?;
            let dict = plist_dict(&bytes).unwrap_or_else(|_| strings(&bytes));
            add(&dict, if locale == "Base" { "en" } else { locale });
        } else if rest.ends_with("PrivacyInfo.xcprivacy") {
            if let Ok(v) = plist_json(&get(&name)?) {
                let found = declared_reasons(&v);
                privacy[usize::from(rest.contains('/'))].extend(found.keys().cloned());
                if !rest.contains('/') {
                    reasons = found;
                }
            }
        } else if rest.ends_with("/Info.plist") {
            // Watch apps, extensions and App Clips ask with their own text.
            if let Ok(dict) = plist_dict(&get(&name)?) {
                nested.extend(
                    dict.keys()
                        .filter(|k| k.ends_with("UsageDescription"))
                        .cloned(),
                );
            }
        } else if rest == "Expo.plist" {
            if let Ok(dict) = plist_dict(&get(&name)?) {
                runtime = field(&dict, "EXUpdatesRuntimeVersion");
            }
        } else if rest.ends_with("app.manifest") && update.is_none() {
            if let Ok(v) = serde_json::from_slice::<Value>(&get(&name)?) {
                update = match &v["id"] {
                    Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                };
            }
        }
    }
    Ok(
        json!({"id":field(&info,"CFBundleIdentifier"),"version":field(&info,"CFBundleShortVersionString"),"build":field(&info,"CFBundleVersion"),"runtimeVersion":runtime,"updateId":update,"privacyCategories":privacy[0],"nestedPrivacyCategories":privacy[1],"privacyReasons":reasons,"nestedPurposeKeys":nested,"permissions":perms.into_values().collect::<Vec<_>>()}),
    )
}

fn field(dict: &plist::Dictionary, name: &str) -> Option<String> {
    match dict.get(name)? {
        plist::Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        plist::Value::Integer(n) => Some(n.to_string()),
        _ => None,
    }
}
/// Crafted files nest deep enough to overflow the stack, so cap what could nest. main() runs on
/// a stack sized for this limit.
const MAX_PLIST_PARTS: usize = 40_000;
fn plist_dict(bytes: &[u8]) -> BuildResult<plist::Dictionary> {
    let parts = if bytes.starts_with(b"bplist") {
        // The trailer holds the number of objects as a big-endian u64.
        let count = bytes
            .len()
            .checked_sub(24)
            .and_then(|i| bytes.get(i..i + 8));
        count.map_or(0, |b| {
            b.iter()
                .fold(0usize, |n, b| n.saturating_mul(256) | usize::from(*b))
        })
    } else {
        bytes.iter().filter(|b| b"<({".contains(b)).count()
    };
    if parts > MAX_PLIST_PARTS {
        return Err("The property list is too complex".into());
    }
    plist::Value::from_reader(Cursor::new(bytes))?
        .into_dictionary()
        .ok_or("Expected a plist dictionary".into())
}
/// A property list as JSON. Dates and binary data become null; no check needs them.
pub(crate) fn plist_json(bytes: &[u8]) -> BuildResult<Value> {
    fn convert(v: plist::Value) -> Value {
        match v {
            plist::Value::Array(items) => items.into_iter().map(convert).collect(),
            plist::Value::Dictionary(d) => dict_json(d),
            plist::Value::Boolean(b) => json!(b),
            plist::Value::String(s) => json!(s),
            plist::Value::Integer(n) => json!(n.as_signed()),
            plist::Value::Real(n) => json!(n),
            _ => Value::Null,
        }
    }
    fn dict_json(d: plist::Dictionary) -> Value {
        Value::Object(d.into_iter().map(|(k, v)| (k, convert(v))).collect())
    }
    plist_dict(bytes).map(dict_json)
}
fn strings(bytes: &[u8]) -> plist::Dictionary {
    let text = if let Some(data) = bytes.strip_prefix(&[255, 254]) {
        String::from_utf16_lossy(
            &data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes(*b))
                .collect::<Vec<_>>(),
        )
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    let comments = regex::Regex::new(r"(?ms)/\*.*?\*/|^\s*//[^\n]*").unwrap();
    let clean = comments.replace_all(&text, "");
    let pairs =
        regex::Regex::new(r#""?([A-Za-z0-9_.-]+)"?\s*=\s*("(?:[^"\\]|\\.)*")\s*;"#).unwrap();
    pairs
        .captures_iter(&clean)
        .filter_map(|m| {
            Some((
                m[1].to_string(),
                plist::Value::String(serde_json::from_str(&m[2]).ok()?),
            ))
        })
        .collect()
}
// Subset of aapt2 Resources.proto. Only the manifest's immediate children matter.
#[derive(Message)]
struct Node {
    #[prost(message, optional, tag = "1")]
    element: Option<Element>,
}
#[derive(Message)]
struct Element {
    #[prost(string, tag = "3")]
    name: String,
    #[prost(message, repeated, tag = "4")]
    attributes: Vec<Attribute>,
    #[prost(message, repeated, tag = "5")]
    children: Vec<Node>,
}
#[derive(Message)]
struct Attribute {
    #[prost(string, tag = "1")]
    namespace: String,
    #[prost(string, tag = "2")]
    name: String,
    #[prost(string, tag = "3")]
    value: String,
    #[prost(message, optional, tag = "6")]
    compiled: Option<Item>,
}
#[derive(Message)]
struct Item {
    #[prost(message, optional, tag = "2")]
    text: Option<Text>,
    #[prost(message, optional, tag = "7")]
    primitive: Option<Primitive>,
}
#[derive(Message)]
struct Text {
    #[prost(string, tag = "1")]
    value: String,
}
#[derive(Clone, Message)]
struct Primitive {
    #[prost(uint64, optional, tag = "6")]
    decimal: Option<u64>,
    #[prost(bool, optional, tag = "8")]
    boolean: Option<bool>,
}
impl Element {
    fn attr(&self, key: &str) -> Option<String> {
        let ns = if key == "package" {
            ""
        } else {
            "http://schemas.android.com/apk/res/android"
        };
        let attr = self
            .attributes
            .iter()
            .find(|a| a.namespace == ns && a.name == key)?;
        if !attr.value.is_empty() {
            return Some(attr.value.clone());
        }
        let item = attr.compiled.as_ref()?;
        if let Some(t) = &item.text {
            return Some(t.value.clone());
        }
        let primitive = item.primitive.as_ref()?;
        primitive
            .decimal
            .map(|n| n.to_string())
            .or_else(|| primitive.boolean.map(|b| b.to_string()))
    }
}
fn android(bytes: &[u8]) -> BuildResult<Value> {
    let root = Node::decode(bytes)?
        .element
        .filter(|e| e.name == "manifest")
        .ok_or("Couldn't read the bundle's AndroidManifest")?;
    let keys: BTreeSet<_> = root
        .children
        .iter()
        .filter_map(|n| n.element.as_ref())
        .filter(|e| {
            matches!(
                e.name.as_str(),
                "uses-permission" | "uses-permission-sdk-23"
            )
        })
        .filter_map(|e| e.attr("name"))
        .collect();
    let named = |tag: &'static str| {
        root.children
            .iter()
            .filter_map(|n| n.element.as_ref())
            .filter(move |e| e.name == tag)
    };
    let target = named("uses-sdk")
        .find_map(|e| e.attr("targetSdkVersion"))
        .and_then(|v| v.parse::<u64>().ok());
    let form = named("uses-feature")
        .find_map(|e| form_factor(&e.attr("name")?, e.attr("required").as_deref()));
    Ok(
        json!({"targetSdk":target,"formFactor":form,"id":root.attr("package"),"version":root.attr("versionName"),"build":root.attr("versionCode"),"permissions":keys.into_iter().map(|key|json!({"key":key,"locale":"en"})).collect::<Vec<_>>()}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    const DIR: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../packages/core/test/fixtures/expo-static"
    );
    #[test]
    fn reads_bundles() {
        let result = read(
            Path::new(DIR),
            &json!({"name":"Glimpsed"}),
            None,
            None,
            true,
        );
        let builds = &result["snapshots"];
        assert_eq!(builds[0]["build"], "82", "{result}");
        assert_eq!(builds[0]["runtimeVersion"], "1.4.0");
        assert_eq!(builds[0]["permissions"][2]["locale"], "ja");
        assert_eq!(builds[1]["build"], "41");
        assert!(builds[1]["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["key"] == "android.permission.READ_MEDIA_VIDEO"));
        assert_eq!(combined_notes(&json!([MERGE]), &result), result["notes"]);
    }
    #[test]
    fn reads_target_api_and_form_factor() {
        let attribute = |name: &str, value: &str, primitive| Attribute {
            namespace: "http://schemas.android.com/apk/res/android".into(),
            name: name.into(),
            value: value.into(),
            compiled: Some(Item {
                text: None,
                primitive,
            }),
        };
        let node = |name: &str, attributes, children| Node {
            element: Some(Element {
                name: name.into(),
                attributes,
                children,
            }),
        };
        let number = Primitive {
            decimal: Some(35),
            boolean: None,
        };
        let no = Primitive {
            decimal: None,
            boolean: Some(false),
        };
        let watch = |required| {
            let sdk = attribute("targetSdkVersion", "", Some(number.clone()));
            let name = attribute("name", "android.hardware.type.watch", None);
            let feature = vec![name, attribute("required", "", required)];
            let children = vec![
                node("uses-sdk", vec![sdk], vec![]),
                node("uses-feature", feature, vec![]),
            ];
            android(&node("manifest", vec![], children).encode_to_vec()).unwrap()
        };
        assert_eq!(watch(None)["targetSdk"], 35);
        assert_eq!(watch(None)["formFactor"], "Wear OS");
        assert!(watch(Some(no))["formFactor"].is_null());
    }
    #[test]
    fn rejects_unreadable_and_skips_mismatched() {
        let result = read(
            Path::new(DIR),
            &json!({"androidPackage":"different"}),
            Some("absent.ipa"),
            None,
            true,
        );
        assert_eq!(result["errors"].as_array().unwrap().len(), 1);
        assert_eq!(result["used"], json!([]));
        assert_eq!(result["notes"].as_array().unwrap().len(), 2);
    }
}
