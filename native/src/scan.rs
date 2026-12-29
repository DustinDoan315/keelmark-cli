//! Finds permission requests and required-reason APIs in the app's own Swift and Objective-C.
//! Only names that can't mean anything else are matched: a wrong blocker is worse than a miss.
use crate::project::{files, text};
use regex::{Regex, RegexSet};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::LazyLock,
};

const MAX_SOURCE: u64 = 2 * 1024 * 1024;

/// Info.plist key or privacy category → "path:line" of its first use.
pub type Hits = BTreeMap<&'static str, String>;

const PERMISSIONS: &[(&str, &str)] = &[
    (
        "NSCameraUsageDescription",
        r"AVCaptureDevice\s*\.\s*(?:requestAccess|default)\s*\([^)]*\.video\b|(?:requestAccessForMediaType|defaultDeviceWithMediaType):\s*AVMediaTypeVideo",
    ),
    (
        "NSMicrophoneUsageDescription",
        r"AVCaptureDevice\s*\.\s*(?:requestAccess|default)\s*\([^)]*\.audio\b|(?:requestAccessForMediaType|defaultDeviceWithMediaType):\s*AVMediaTypeAudio|\.\s*requestRecordPermission\b|\brequestRecordPermission:",
    ),
    (
        "NSLocationWhenInUseUsageDescription",
        r"\.\s*requestWhenInUseAuthorization\b|\brequestWhenInUseAuthorization\s*\]",
    ),
    (
        "NSLocationAlwaysAndWhenInUseUsageDescription",
        r"\.\s*requestAlwaysAuthorization\b|\brequestAlwaysAuthorization\s*\]",
    ),
    (
        "NSPhotoLibraryUsageDescription",
        r"\bPHPhotoLibrary\s*[.\s]\s*requestAuthorization",
    ),
    (
        "NSContactsUsageDescription",
        r"requestAccess\s*\(\s*for:\s*\.contacts\b|requestAccessForEntityType:\s*CNEntityTypeContacts",
    ),
    (
        "NSUserTrackingUsageDescription",
        r"\bATTrackingManager\s*[.\s]\s*requestTrackingAuthorization",
    ),
    (
        "NSSpeechRecognitionUsageDescription",
        r"\bSFSpeechRecognizer\s*[.\s]\s*requestAuthorization",
    ),
];

// Left out because the same names mean other things: creationDate, modificationDate, systemSize, stat.
const REASONS: &[(&str, &str)] = &[
    (
        "NSPrivacyAccessedAPICategoryUserDefaults",
        r"\bUserDefaults\s*[.(]|\bNSUserDefaults\b",
    ),
    (
        "NSPrivacyAccessedAPICategorySystemBootTime",
        r"\.\s*systemUptime\b|\bmach_absolute_time\s*\(",
    ),
    (
        "NSPrivacyAccessedAPICategoryDiskSpace",
        r"\bvolume(?:AvailableCapacity(?:ForImportantUsage|ForOpportunisticUsage)?|TotalCapacity)Key\b|\.\s*systemFreeSize\b|\bNSFileSystemFreeSize\b|\bf?stat(?:v)?fs\s*\(",
    ),
    (
        "NSPrivacyAccessedAPICategoryFileTimestamp",
        r"\.\s*(?:contentModificationDateKey|creationDateKey)\b|\bNSURL(?:ContentModification|Creation)DateKey\b|\.\s*fileModificationDate\b",
    ),
    (
        "NSPrivacyAccessedAPICategoryActiveKeyboards",
        r"\bactiveInputModes\b",
    ),
];

type Patterns = Vec<(&'static str, Regex)>;
fn compile(list: &[(&'static str, &str)]) -> Patterns {
    list.iter()
        .map(|(key, p)| (*key, Regex::new(p).unwrap()))
        .collect()
}
static COMPILED: LazyLock<[Patterns; 2]> =
    LazyLock::new(|| [compile(PERMISSIONS), compile(REASONS)]);
/// Most files match nothing; this skips them before the slower clean-up.
static ANY: LazyLock<RegexSet> =
    LazyLock::new(|| RegexSet::new(PERMISSIONS.iter().chain(REASONS).map(|(_, p)| p)).unwrap());

/// Drop comments, string contents and macOS-only code, keeping line breaks so line numbers stay
/// right. Swift block comments nest; Objective-C ones don't.
fn code_only(source: &str, swift: bool) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(c) = rest.chars().next() {
        let skipped = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            comment_end(rest, swift)
        } else if swift && rest.starts_with("\"\"\"") {
            rest[3..].find("\"\"\"").map_or(rest.len(), |i| i + 6)
        } else if c == '"' {
            string_end(rest)
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        out.extend(rest[..skipped].chars().filter(|c| *c == '\n'));
        rest = &rest[skipped..];
    }
    without_mac_code(&out)
}
fn comment_end(s: &str, nests: bool) -> usize {
    let bytes = s.as_bytes();
    let (mut i, mut depth) = (2, 1);
    while i + 1 < bytes.len() {
        match &bytes[i..i + 2] {
            b"*/" => {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return i;
                }
            }
            b"/*" if nests => {
                depth += 1;
                i += 2;
            }
            _ => i += 1,
        }
    }
    s.len()
}
fn string_end(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if bytes.get(i + 1).is_some_and(u8::is_ascii) => i += 2,
            b'"' => return i + 1,
            b'\n' => return i,
            _ => i += 1,
        }
    }
    s.len()
}
fn without_mac_code(code: &str) -> String {
    let is_mac = |c: &str| {
        ["os(macOS)", "canImport(AppKit)", "TARGET_OS_OSX"]
            .iter()
            .any(|m| c.trim().starts_with(m))
    };
    let is_ios = |c: &str| {
        [
            "os(iOS)",
            "canImport(UIKit)",
            "!os(macOS)",
            "TARGET_OS_IPHONE",
            "TARGET_OS_IOS",
        ]
        .contains(&c.trim())
    };
    // For each open #if: is this branch macOS-only, and would its #else be?
    let mut open: Vec<(bool, bool)> = vec![];
    let mut out = String::with_capacity(code.len());
    for line in code.split_inclusive('\n') {
        let t = line.trim();
        if let Some(c) = t.strip_prefix("#if ") {
            open.push((is_mac(c), is_ios(c)));
        } else if let Some(c) = t.strip_prefix("#elseif ").or(t.strip_prefix("#elif ")) {
            if let Some(top) = open.last_mut() {
                *top = (is_mac(c), top.1 || is_ios(c));
            }
        } else if t.starts_with("#else") {
            if let Some(top) = open.last_mut() {
                top.0 = top.1;
            }
        } else if t.starts_with("#endif") {
            open.pop();
        } else if t.starts_with("#ifdef") || t.starts_with("#ifndef") {
            open.push((false, false));
        } else if !open.iter().any(|(mac, _)| *mac) {
            out.push_str(line);
            continue;
        }
        out.push('\n');
    }
    out
}

/// Permission requests and required-reason APIs under `root`; places are relative to `base`.
pub fn sources(root: &Path, base: &Path) -> [Hits; 2] {
    let is_source = |n: &str| [".swift", ".m", ".mm"].iter().any(|e| n.ends_with(e));
    let mut paths = files(root, is_source, 12);
    // Repos that ship both often keep the Mac app's code in a "macOS" folder.
    paths.retain(|p| {
        let inside = p.strip_prefix(root).unwrap_or(p);
        !inside.iter().any(|d| d.eq_ignore_ascii_case("macos"))
    });
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let mut hits = [Hits::new(), Hits::new()];
    std::thread::scope(|scope| {
        let parts: Vec<_> = paths
            .chunks(paths.len().div_ceil(threads).max(1))
            .map(|part| scope.spawn(move || scan(part, base)))
            .collect();
        // In file order, so the first use found is the same on every run.
        for part in parts {
            let found = part.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            for (all, new) in hits.iter_mut().zip(found) {
                for (key, place) in new {
                    all.entry(key).or_insert(place);
                }
            }
        }
    });
    hits
}
fn scan(paths: &[PathBuf], base: &Path) -> [Hits; 2] {
    let mut hits = [Hits::new(), Hits::new()];
    for path in paths {
        if path.metadata().is_ok_and(|m| m.len() > MAX_SOURCE) {
            continue;
        }
        let source = text(path);
        if !ANY.is_match(&source) {
            continue;
        }
        let code = code_only(&source, path.extension().is_some_and(|e| e == "swift"));
        let name = path.strip_prefix(base).unwrap_or(path);
        let name = name.to_string_lossy().replace('\\', "/");
        for (found, patterns) in hits.iter_mut().zip(COMPILED.iter()) {
            for (key, pattern) in patterns {
                if found.contains_key(key) {
                    continue;
                }
                if let Some(m) = pattern.find(&code) {
                    let line = code[..m.start()].matches('\n').count() + 1;
                    found.insert(key, format!("{name}:{line}"));
                }
            }
        }
    }
    hits
}

/// Libraries that always need a purpose string. Expo's plugins add their own.
pub fn library_need(name: &str) -> Option<&'static str> {
    Some(match name {
        "react-native-vision-camera" | "camera" | "mobile_scanner" => "NSCameraUsageDescription",
        "@react-native-community/geolocation" | "geolocator" => {
            "NSLocationWhenInUseUsageDescription"
        }
        "react-native-contacts" | "flutter_contacts" => "NSContactsUsageDescription",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_line_numbers_and_drops_noise() {
        let code = code_only(
            "/* a\nb */ let u = \"http://x\" // UserDefaults.standard\nfoo.bar",
            true,
        );
        assert_eq!(code.matches('\n').count(), 2);
        assert!(!code.contains("UserDefaults") && code.contains("foo.bar"));
    }
    #[test]
    fn matches_objective_c() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("A.m"), "[self.manager requestWhenInUseAuthorization];\n[AVCaptureDevice requestAccessForMediaType:AVMediaTypeVideo completionHandler:nil];\n[NSUserDefaults standardUserDefaults];").unwrap();
        let [perms, reasons] = sources(tmp.path(), tmp.path());
        assert_eq!(perms["NSLocationWhenInUseUsageDescription"], "A.m:1");
        assert_eq!(perms["NSCameraUsageDescription"], "A.m:2");
        assert_eq!(reasons.len(), 1);
    }
}
