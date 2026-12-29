//! End-to-end checks: every test runs the real binary on a small project or snapshot file.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

const CAMERA: &str = "import AVFoundation\nlet camera = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)\n";

fn write(dir: &Path, name: &str, content: &str) {
    let file = dir.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}
fn keelmark(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_keelmark"))
        .args(args)
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().unwrap(), text)
}
fn check(dir: &Path) -> Value {
    let (_, out) = keelmark(&["check", "--json", "--project", dir.to_str().unwrap()]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}
fn snapshots(items: Value) -> Value {
    let tmp = TempDir::new().unwrap();
    write(tmp.path(), "s.json", &items.to_string());
    let file = tmp.path().join("s.json");
    let (_, out) = keelmark(&["check", "--json", "--snapshots", file.to_str().unwrap()]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}
fn snap(store: &str, level: &str, extra: Value) -> Value {
    let mut s = json!({"app":"a","store":store,"level":level,"capturedAt":"2026-12-28T00:00:00Z","permissions":[]});
    for (k, v) in extra.as_object().unwrap() {
        s[k] = v.clone();
    }
    s
}
fn rule<'a>(result: &'a Value, id: &str) -> Vec<&'a Value> {
    result["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["ruleId"] == id)
        .collect()
}
fn plist(entries: &str) -> String {
    format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>com.x.a</string>{entries}</dict></plist>")
}
fn swift(source: &str, entries: &str) -> TempDir {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    write(
        dir,
        "App.xcodeproj/project.pbxproj",
        "{ SDKROOT = iphoneos; }",
    );
    write(dir, "App/Info.plist", &plist(entries));
    write(dir, "App/A.swift", source);
    tmp
}
fn kotlin(gradle: &str, features: &str) -> TempDir {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    write(dir, "settings.gradle.kts", "include(\":app\")");
    write(
        dir,
        "app/build.gradle.kts",
        &format!("android {{ defaultConfig {{ applicationId = \"com.x.a\"\n{gradle}\n}} }}"),
    );
    write(dir, "app/src/main/AndroidManifest.xml", &format!("<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">{features}</manifest>"));
    tmp
}

// Verdict ------------------------------------------------------------------------------------

fn ready_ios(level: &str) -> Value {
    snap(
        "ios",
        level,
        json!({"uses":[],"apiUses":[],"privacyCategories":[]}),
    )
}
#[test]
fn ready_needs_a_build_for_every_store() {
    let both = snapshots(json!([
        ready_ios("project"),
        snap("ios", "submitted-build", json!({"privacyCategories":[]}))
    ]));
    assert_eq!(both["verdict"], "ready", "{both:#}");
    assert_eq!(both["exitCode"], 0);
    let project = snapshots(json!([ready_ios("project")]));
    assert_eq!(project["verdict"], "partial");
    assert_eq!(project["exitCode"], 0);
    for field in [
        "findings", "blockers", "warnings", "rulesRun", "notRun", "exitCode",
    ] {
        assert!(!project[field].is_null(), "0.4 field {field} is gone");
    }
}
#[test]
fn partial_project_is_never_ready() {
    let mut project = ready_ios("project");
    project["partial"] = json!(true);
    let r = snapshots(json!([
        project,
        snap("ios", "submitted-build", json!({"privacyCategories":[]}))
    ]));
    assert_eq!(r["verdict"], "partial");
}
#[test]
fn expo_without_dependencies_is_partial() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "package.json",
        r#"{"dependencies":{"expo":"54","expo-camera":"17"}}"#,
    );
    write(
        tmp.path(),
        "app.json",
        r#"{"expo":{"name":"Bare","slug":"bare"}}"#,
    );
    let (code, out) = keelmark(&["check", "--project", tmp.path().to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(
        out.contains("No blockers found · partial check") && !out.contains("Ready"),
        "{out}"
    );
}

// Report -------------------------------------------------------------------------------------

#[test]
fn demo_report_shows_both_texts_ids_and_fixes() {
    let (code, out) = keelmark(&["check", "--demo", "--ci"]);
    assert_eq!(code, 1);
    for part in [
        "Glimpsed reads your screenshots so you can search their text.",
        "Allow $(PRODUCT_NAME) to access your photos",
        "AP-031",
        "AP-R03",
        "fix ",
        "Build 82 has a different",
        "Not ready · 2 blockers",
    ] {
        assert!(out.contains(part), "missing {part:?} in\n{out}");
    }
    assert!(!out.contains('\u{1b}'));
    // The project text is already good, so there is nothing to paste.
    assert!(!out.contains("paste"), "{out}");
}
#[test]
fn project_text_cannot_write_terminal_codes() {
    let tmp = swift(
        "",
        "<key>NSCameraUsageDescription</key><string>TODO: \u{9b}31m x</string>",
    );
    let (_, out) = keelmark(&["check", "--project", tmp.path().to_str().unwrap()]);
    assert!(out.contains("TODO") && !out.contains('\u{9b}'), "{out:?}");
}

// AN-013 -------------------------------------------------------------------------------------

#[test]
fn target_api_below_36_blocks() {
    for form in [
        "targetSdk = 35",
        "targetSdkVersion 35",
        "targetSdkVersion(35)",
        "// targetSdk = 36\ntargetSdk = 35",
    ] {
        let r = check(kotlin(form, "").path());
        let found = rule(&r, "AN-013");
        assert_eq!(found.len(), 1, "{form}: {r:#}");
        assert_eq!(found[0]["id"], "AN-013:android:targetSdk");
        assert_eq!(found[0]["severity"], "blocker");
        assert_eq!(
            found[0]["title"],
            "The app targets API 35; Google Play requires 36"
        );
        assert_eq!(r["exitCode"], 1);
    }
    assert!(rule(&check(kotlin("targetSdk = 36", "").path()), "AN-013").is_empty());
}
#[test]
fn unknown_target_api_is_not_run() {
    for form in [
        "targetSdk = libs.versions.targetSdk.get().toInt()",
        "targetSdk = flutter.targetSdkVersion",
        "",
    ] {
        let r = check(kotlin(form, "").path());
        assert!(rule(&r, "AN-013").is_empty());
        assert!(
            r["notRun"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["ruleId"] == "AN-013"),
            "{form}: {r:#}"
        );
    }
}
#[test]
fn react_native_target_comes_from_the_root_gradle_file() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    write(
        dir,
        "package.json",
        r#"{"dependencies":{"react-native":"0.81"}}"#,
    );
    write(
        dir,
        "android/build.gradle",
        "buildscript { ext { targetSdkVersion = 35 } }",
    );
    write(dir, "android/app/build.gradle", "android { defaultConfig { applicationId \"com.x.a\"\n targetSdkVersion rootProject.ext.targetSdkVersion } }");
    assert_eq!(rule(&check(dir), "AN-013").len(), 1);
}
#[test]
fn the_build_decides_the_target_api() {
    let run = |project: u32, build: u32| {
        snapshots(json!([
            snap("android", "project", json!({"targetSdk":project})),
            snap("android", "submitted-build", json!({"targetSdk":build}))
        ]))
    };
    assert!(rule(&run(35, 36), "AN-013").is_empty());
    assert_eq!(rule(&run(36, 35), "AN-013")[0]["level"], "submitted-build");
}
#[test]
fn other_form_factors_only_warn() {
    let watch = "<uses-feature android:name=\"android.hardware.type.watch\"/>";
    let r = check(kotlin("targetSdk = 34", watch).path());
    assert_eq!(rule(&r, "AN-013")[0]["severity"], "warning");
    let phone_and_tv =
        "<uses-feature android:name=\"android.software.leanback\" android:required=\"false\"/>";
    let r = check(kotlin("targetSdk = 34", phone_and_tv).path());
    assert_eq!(rule(&r, "AN-013")[0]["severity"], "blocker");
}

// AP-032 -------------------------------------------------------------------------------------

#[test]
fn missing_purpose_string_blocks_with_a_place_and_a_paste() {
    let r = check(swift(CAMERA, "").path());
    let found = rule(&r, "AP-032");
    assert_eq!(found.len(), 1, "{r:#}");
    assert_eq!(found[0]["id"], "AP-032:ios:NSCameraUsageDescription");
    assert_eq!(found[0]["severity"], "blocker");
    assert_eq!(found[0]["evidence"], "App/A.swift:2");
    assert_eq!(found[0]["paste"]["into"], "App/Info.plist");
    assert!(found[0]["paste"]["text"]
        .as_str()
        .unwrap()
        .contains("<string>TODO: say what the camera is for</string>"));
    assert_eq!(r["exitCode"], 1);
    let good = "<key>NSCameraUsageDescription</key><string>Scan receipts to add them.</string>";
    assert!(rule(&check(swift(CAMERA, good).path()), "AP-032").is_empty());
}
#[test]
fn comments_strings_and_declarations_are_not_use() {
    let source = "// AVCaptureDevice.default(for: .video)\n/* UserDefaults.standard */\nlet s = \"UserDefaults.standard\"\nprotocol P { func requestWhenInUseAuthorization() }\nlet d = asset.creationDate\n";
    let r = check(swift(source, "").path());
    assert_eq!(r["blockers"], 0, "{r:#}");
}
#[test]
fn a_string_set_in_other_config_is_not_missing() {
    for file in ["App.xcconfig", "project.yml"] {
        let tmp = swift(CAMERA, "");
        write(
            tmp.path(),
            file,
            "INFOPLIST_KEY_NSCameraUsageDescription: Scan receipts",
        );
        assert!(rule(&check(tmp.path()), "AP-032").is_empty(), "{file}");
    }
}
#[test]
fn macos_only_projects_get_no_ios_blockers() {
    let tmp = swift(&format!("{CAMERA}let d = UserDefaults.standard\n"), "");
    write(
        tmp.path(),
        "App.xcodeproj/project.pbxproj",
        "{ SDKROOT = macosx; }",
    );
    let r = check(tmp.path());
    assert_eq!(r["blockers"], 0, "{r:#}");
    assert_eq!(r["verdict"], "partial");
}
#[test]
fn a_build_without_the_string_blocks() {
    let key = "NSCameraUsageDescription";
    let r = snapshots(json!([
        snap(
            "ios",
            "project",
            json!({"permissions":[{"key":key,"purpose":"Scan receipts."}],"uses":[{"key":key,"evidence":"A.swift:1","source":"code","configured":true}]})
        ),
        snap("ios", "submitted-build", json!({"build":"9"}))
    ]));
    assert_eq!(rule(&r, "AP-032")[0]["level"], "submitted-build", "{r:#}");
}
#[test]
fn photo_library_accepts_either_key() {
    let source = "PHPhotoLibrary.requestAuthorization(for: .addOnly) { _ in }";
    let add = "<key>NSPhotoLibraryAddUsageDescription</key><string>Save your edits.</string>";
    assert!(rule(&check(swift(source, add).path()), "AP-032").is_empty());
    assert_eq!(rule(&check(swift(source, "").path()), "AP-032").len(), 1);
}
#[test]
fn a_library_that_needs_a_string_warns() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    write(
        dir,
        "package.json",
        r#"{"dependencies":{"react-native":"1","react-native-vision-camera":"4"}}"#,
    );
    write(dir, "ios/App/Info.plist", &plist(""));
    let r = check(dir);
    assert_eq!(rule(&r, "AP-032")[0]["severity"], "warning", "{r:#}");
    assert_eq!(r["exitCode"], 0);

    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    write(dir, "pubspec.yaml", "dependencies:\n  camera: ^0.11.0\n");
    write(dir, "ios/Runner/Info.plist", &plist(""));
    assert_eq!(rule(&check(dir), "AP-032")[0]["severity"], "warning");
}

#[test]
fn custom_info_plist_names_are_read() {
    let tmp = swift(CAMERA, "");
    let dir = tmp.path();
    write(dir, "App.xcodeproj/project.pbxproj", "{ SDKROOT = iphoneos; INFOPLIST_FILE = \"$(SRCROOT)/Brand/Main.plist\"; INFOPLIST_FILE = App/Info.plist; }");
    let good = "<key>NSCameraUsageDescription</key><string>Scan receipts.</string>";
    write(dir, "Brand/Main.plist", &plist(good));
    let r = check(dir);
    assert!(rule(&r, "AP-032").is_empty(), "{r:#}");
}
#[test]
fn paste_goes_into_the_app_not_an_extension() {
    let tmp = swift(CAMERA, "");
    let extension = plist("<key>NSExtension</key><dict/>");
    write(tmp.path(), "Action/Info.plist", &extension);
    let r = check(tmp.path());
    assert_eq!(rule(&r, "AP-032")[0]["paste"]["into"], "App/Info.plist");
}
#[test]
fn a_build_may_match_any_variant_of_the_text() {
    let key = "NSCameraUsageDescription";
    let tmp = swift("", &format!("<key>{key}</key><string>Alpha text.</string>"));
    let dir = tmp.path();
    let text = |s: &str| format!("<key>{key}</key><string>{s}</string>");
    write(dir, "Zeta/Info.plist", &plist(&text("Release text.")));
    let run = |built: &str| {
        let build = ipa(dir, "a.ipa", "com.x.a", "1", &text(built), "");
        let (_, out) = keelmark(&[
            "check",
            "--json",
            "--project",
            dir.to_str().unwrap(),
            "--ipa",
            &build,
        ]);
        let r: Value = serde_json::from_str(&out).unwrap();
        rule(&r, "AP-031").len()
    };
    assert_eq!(run("Release text."), 0);
    assert_eq!(run("Alpha text."), 0);
    assert_eq!(run("Something else."), 1);
}

// AP-040 -------------------------------------------------------------------------------------

const DEFAULTS: &str = "let d = UserDefaults.standard\n";
fn privacy(reasons: &str) -> String {
    format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>NSPrivacyAccessedAPITypes</key><array><dict><key>NSPrivacyAccessedAPIType</key><string>NSPrivacyAccessedAPICategoryUserDefaults</string><key>NSPrivacyAccessedAPITypeReasons</key><array>{reasons}</array></dict></array></dict></plist>")
}
#[test]
fn undeclared_required_reason_api_warns() {
    let tmp = swift(DEFAULTS, "");
    let r = check(tmp.path());
    let found = rule(&r, "AP-040");
    assert_eq!(
        found[0]["id"],
        "AP-040:ios:NSPrivacyAccessedAPICategoryUserDefaults"
    );
    assert_eq!(found[0]["evidence"], "App/A.swift:1");
    assert_eq!(found[0]["severity"], "warning");
    write(tmp.path(), "App/PrivacyInfo.xcprivacy", &privacy(""));
    assert_eq!(rule(&check(tmp.path()), "AP-040").len(), 1);
    write(
        tmp.path(),
        "App/PrivacyInfo.xcprivacy",
        &privacy("<string>CA92.1</string>"),
    );
    assert!(rule(&check(tmp.path()), "AP-040").is_empty());
}
#[test]
fn the_build_manifest_decides() {
    let cat = "NSPrivacyAccessedAPICategoryUserDefaults";
    let run = |build: Value| {
        snapshots(json!([
            snap(
                "ios",
                "project",
                json!({"uses":[],"apiUses":[{"category":cat,"evidence":"A.swift:1"}],"privacyCategories":[cat]})
            ),
            snap("ios", "submitted-build", build)
        ]))
    };
    let r = run(json!({"privacyCategories":[]}));
    assert_eq!(rule(&r, "AP-040")[0]["level"], "submitted-build", "{r:#}");
    assert!(rule(&run(json!({"privacyCategories":[cat]})), "AP-040").is_empty());
    // A framework target ships its own manifest inside the app.
    let nested = json!({"privacyCategories":[],"nestedPrivacyCategories":[cat]});
    assert!(rule(&run(nested), "AP-040").is_empty());
}

// Fix text and explain -------------------------------------------------------------------------

#[test]
fn unfinished_todo_text_blocks_but_a_todo_app_does_not() {
    let run = |text: &str| {
        check(
            swift(
                "",
                &format!("<key>NSCameraUsageDescription</key><string>{text}</string>"),
            )
            .path(),
        )
    };
    assert_eq!(
        rule(&run("TODO: say what the camera is for"), "AP-R03").len(),
        1
    );
    assert!(rule(&run("Todo lists can include photos you take."), "AP-R03").is_empty());
}
#[test]
fn expo_paste_goes_into_app_json() {
    let tmp = TempDir::new().unwrap();
    write(
        tmp.path(),
        "package.json",
        r#"{"dependencies":{"expo":"54"}}"#,
    );
    write(
        tmp.path(),
        "app.json",
        r#"{"expo":{"name":"A","ios":{"infoPlist":{"NSCameraUsageDescription":""}}}}"#,
    );
    let r = check(tmp.path());
    assert_eq!(
        rule(&r, "AP-030")[0]["paste"],
        json!({"into":"app.json, under expo.ios.infoPlist","text":"\"NSCameraUsageDescription\": \"TODO: say what the camera is for\""})
    );
}
#[test]
fn every_finding_has_a_reason_and_explain_covers_every_rule() {
    let (_, out) = keelmark(&["check", "--demo", "--json"]);
    let r: Value = serde_json::from_str(&out).unwrap();
    for f in r["findings"].as_array().unwrap() {
        assert!(f["why"].is_string() && f["fix"].is_string());
        assert!(f["docs"].as_str().unwrap().starts_with("https://"));
    }
    for id in [
        "AP-030", "AP-031", "AP-032", "AP-R03", "AP-040", "AN-012", "an-013",
    ] {
        let (code, out) = keelmark(&["explain", id]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("https://") && out.contains("Good"), "{out}");
    }
    let (code, out) = keelmark(&["explain", "AP-999"]);
    assert_eq!(code, 2);
    assert!(out.contains("AP-032"));
}

// Diff ---------------------------------------------------------------------------------------

fn ipa(dir: &Path, name: &str, id: &str, version: &str, entries: &str, reasons: &str) -> String {
    use std::io::Write;
    let path = dir.join(name);
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let info = format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleShortVersionString</key><string>{version}</string>{entries}</dict></plist>");
    for (file, content) in [
        ("Info.plist", info),
        ("PrivacyInfo.xcprivacy", privacy(reasons)),
    ] {
        zip.start_file(
            format!("Payload/A.app/{file}"),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path.to_str().unwrap().to_owned()
}
#[test]
fn diff_lists_what_changed_between_two_builds() {
    let tmp = TempDir::new().unwrap();
    let photo = |s: &str| format!("<key>NSPhotoLibraryUsageDescription</key><string>{s}</string>");
    let old = ipa(
        tmp.path(),
        "old.ipa",
        "com.x.a",
        "1.3",
        &format!(
            "{}<key>NSContactsUsageDescription</key><string>Find friends.</string>",
            photo("Pick a photo.")
        ),
        "<string>CA92.1</string>",
    );
    let new = ipa(
        tmp.path(),
        "new.ipa",
        "com.x.a",
        "1.4",
        &format!(
            "{}<key>NSMicrophoneUsageDescription</key><string>Record notes.</string>",
            photo("Search your photos.")
        ),
        "",
    );
    let (code, out) = keelmark(&["diff", &old, &new, "--json"]);
    assert_eq!(code, 0, "{out}");
    let r: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(r["old"]["version"], "1.3");
    let got: Vec<_> = r["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            format!(
                "{} {}",
                c["change"].as_str().unwrap(),
                c["key"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            "removed NSContactsUsageDescription",
            "added NSMicrophoneUsageDescription",
            "changed NSPhotoLibraryUsageDescription",
            "removed NSPrivacyAccessedAPICategoryUserDefaults",
        ]
    );
    let (_, text) = keelmark(&["diff", &old, &new]);
    for part in ["1.3", "1.4", "Pick a photo.", "Search your photos."] {
        assert!(text.contains(part), "{text}");
    }
    let (code, text) = keelmark(&["diff", &old, &old]);
    assert_eq!(code, 0);
    assert!(text.contains("No changes"), "{text}");
}
#[test]
fn diff_refuses_builds_that_cannot_be_compared() {
    let tmp = TempDir::new().unwrap();
    let a = ipa(tmp.path(), "a.ipa", "com.x.a", "1", "", "");
    let b = ipa(tmp.path(), "b.ipa", "com.x.b", "1", "", "");
    let aab = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../packages/core/test/fixtures/expo-static/app-release.aab"
    );
    for (old, new) in [
        (&*a, &*b),
        (&a, aab),
        (&a, "missing.ipa"),
        ("a.txt", "b.txt"),
    ] {
        let (code, out) = keelmark(&["diff", old, new]);
        assert_eq!(code, 2, "{old} {new}: {out}");
        assert!(!out.contains("subcommand"), "{out}");
    }
}

// Found in review: block only when sure --------------------------------------------------------

/// Extra files for a project: path and content.
type Files<'a> = &'a [(&'a str, &'a str)];
const CAMERA_TEXT: &str = "<key>NSCameraUsageDescription</key><string>Scan receipts.</string>";
fn blockers(r: &Value) -> u64 {
    r["blockers"].as_u64().unwrap()
}
fn not_run(r: &Value, id: &str) -> bool {
    let list = r["notRun"].as_array().unwrap();
    list.iter().any(|n| n["ruleId"] == id)
}
/// An .ipa with these extra files under Payload/A.app/.
fn ipa_with(dir: &Path, entries: &str, extra: &[(&str, String)]) -> String {
    use std::io::Write;
    let path = dir.join("built.ipa");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let main = ("Info.plist", plist(entries));
    for (file, content) in [main].iter().chain(extra) {
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(format!("Payload/A.app/{file}"), options)
            .unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path.to_str().unwrap().to_owned()
}
#[test]
fn kotlin_multiplatform_from_the_template_checks_both_stores() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    let plugins = "plugins { alias(libs.plugins.kotlinMultiplatform) }";
    write(dir, "shared/build.gradle.kts", plugins);
    write(
        dir,
        "iosApp/iosApp.xcodeproj/project.pbxproj",
        "{ SDKROOT = iphoneos; }",
    );
    let app = "android { defaultConfig { applicationId = \"com.x.a\"\ntargetSdk = 30 } }";
    write(dir, "androidApp/build.gradle.kts", app);
    let r = check(dir);
    assert_eq!(rule(&r, "AN-013").len(), 1, "{r:#}");
}
#[test]
fn expo_without_plugins_never_blocks_on_missing_text() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    write(dir, "package.json", r#"{"dependencies":{"expo":"54"}}"#);
    write(
        dir,
        "app.json",
        r#"{"expo":{"name":"A","plugins":[["expo-camera",{"cameraPermission":"Scan."}]]}}"#,
    );
    write(dir, "modules/cam/ios/Cam.swift", CAMERA);
    let r = check(dir);
    assert_eq!(blockers(&r), 0, "{r:#}");
    assert!(not_run(&r, "AP-032"));
}
#[test]
fn a_committed_expo_folder_still_scans_local_modules() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    write(dir, "package.json", r#"{"dependencies":{"expo":"54"}}"#);
    write(
        dir,
        "app.json",
        r#"{"expo":{"name":"A","platforms":["ios"]}}"#,
    );
    write(dir, "modules/cam/ios/Cam.swift", CAMERA);
    write(dir, "ios/A/Info.plist", &plist(""));
    ipa_with(dir, "", &[]);
    let r = check(dir);
    assert_eq!(rule(&r, "AP-032")[0]["severity"], "blocker", "{r:#}");
}
#[test]
fn text_in_a_nested_bundle_of_the_build_counts() {
    let tmp = swift("recorder.requestRecordPermission { _ in }", "");
    let text = "<key>NSMicrophoneUsageDescription</key><string>Record notes.</string>";
    write(tmp.path(), "Watch/Info.plist", &plist(text));
    ipa_with(tmp.path(), "", &[("Watch/W.app/Info.plist", plist(text))]);
    let r = check(tmp.path());
    assert_eq!(blockers(&r), 0, "{r:#}");
}
#[test]
fn another_app_in_the_repo_only_warns() {
    let tmp = swift("", "");
    let dir = tmp.path();
    let two = "{ SDKROOT = iphoneos; productType = \"com.apple.product-type.application\"; productType = \"com.apple.product-type.application\"; }";
    write(dir, "App.xcodeproj/project.pbxproj", two);
    write(dir, "Sample/B.swift", CAMERA);
    write(dir, "Sample/Info.plist", &plist(CAMERA_TEXT));
    ipa_with(dir, "", &[]);
    let r = check(dir);
    assert_eq!(rule(&r, "AP-032")[0]["severity"], "warning", "{r:#}");
    assert_eq!(blockers(&r), 0);
    // The code may be this app's own, so it can't say "Ready".
    assert_eq!(r["verdict"], "partial", "{r:#}");
    let (_, out) = keelmark(&["check", "--project", dir.to_str().unwrap()]);
    assert!(out.contains("several apps"), "{out}");
}
#[test]
fn a_macos_folder_is_not_ios_code() {
    let tmp = swift("", "");
    write(tmp.path(), "macOS/App/Camera.swift", CAMERA);
    let r = check(tmp.path());
    assert_eq!(rule(&r, "AP-032").len(), 0, "{r:#}");
}
#[test]
fn unusual_places_for_the_text_never_block() {
    let base = "SDKROOT = iphoneos;";
    let good = plist(CAMERA_TEXT);
    let cases: [(&str, String, Files); 9] = [
        ("conditional key", format!("{{ {base} \"INFOPLIST_KEY_NSCameraUsageDescription[sdk=iphoneos*]\" = \"Scan.\"; }}"), &[]),
        ("conditional file", format!("{{ {base} \"INFOPLIST_FILE[sdk=iphoneos*]\" = \"App/App-iOS.plist\"; }}"), &[("App/App-iOS.plist", &good)]),
        ("variable name", format!("{{ {base} INFOPLIST_FILE = \"App/$(TARGET_NAME)-Info.plist\"; }}"), &[("App/Main-Info.plist", &good)]),
        ("file in xcconfig", format!("{{ {base} }}"), &[("A.xcconfig", "INFOPLIST_FILE = App/App-Info.plist\n"), ("App/App-Info.plist", &good)]),
        ("skipped folder", format!("{{ {base} INFOPLIST_FILE = Support/debug/App.plist; }}"), &[("Support/debug/App.plist", &good)]),
        ("data value", format!("{{ {base} }}"), &[("App/Info.plist", "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>X</key><data>AAAA</data><key>NSCameraUsageDescription</key><string>Scan.</string></dict></plist>")]),
        ("preprocessed", format!("{{ {base} }}"), &[("App/Info.plist", "#if X\n<plist><dict><key>NSCameraUsageDescription</key><string>Scan &</string></dict></plist>\n#endif")]),
        ("tuist helper", format!("{{ {base} }}"), &[("Tuist/ProjectDescriptionHelpers/P.swift", "let i = [\"NSCameraUsageDescription\": \"Scan.\"]")]),
        ("project.yaml", format!("{{ {base} }}"), &[("project.yaml", "NSCameraUsageDescription: Scan.")]),
    ];
    for (name, pbxproj, extra) in cases {
        let tmp = swift(CAMERA, "");
        write(tmp.path(), "App.xcodeproj/project.pbxproj", &pbxproj);
        for (file, content) in extra {
            write(tmp.path(), file, content);
        }
        let r = check(tmp.path());
        assert_eq!(blockers(&r), 0, "{name}: {r:#}");
    }
}
#[test]
fn mac_only_settings_and_mac_only_code_never_block() {
    for (pbxproj, xcconfig) in [
        ("{ SDKROOT = auto; SUPPORTED_PLATFORMS = macosx; }", ""),
        ("{ }", "SDKROOT = macosx\n"),
    ] {
        let tmp = swift(CAMERA, "");
        write(tmp.path(), "App.xcodeproj/project.pbxproj", pbxproj);
        write(tmp.path(), "A.xcconfig", xcconfig);
        assert_eq!(blockers(&check(tmp.path())), 0, "{pbxproj}{xcconfig}");
    }
    for source in [
        format!("#if os(macOS)\n#if DEBUG\nlet x = 1\n#endif\n{CAMERA}#endif\n"),
        format!("#if os(iOS)\nlet x = 1\n#else\n{CAMERA}#endif\n"),
        format!("/* old\n/* note */\n{CAMERA}*/\n"),
    ] {
        assert_eq!(blockers(&check(swift(&source, "").path())), 0, "{source}");
    }
    let ios = format!("#if os(macOS)\nlet x = 1\n#else\n{CAMERA}#endif\n");
    assert_eq!(blockers(&check(swift(&ios, "").path())), 1);
}
#[test]
fn several_target_numbers_are_not_guessed() {
    for gradle in [
        "lint { targetSdk = 34 }\ntargetSdk = 36",
        "targetSdk = libs.versions.target.get().toInt()\ntestOptions { targetSdk = 34 }",
        "targetSdk = 36\nproductFlavors { create(\"legacy\") { targetSdk = 30 } }",
    ] {
        let r = check(kotlin(gradle, "").path());
        assert!(
            rule(&r, "AN-013").is_empty() && not_run(&r, "AN-013"),
            "{gradle}: {r:#}"
        );
    }
}
#[test]
fn the_app_module_is_the_one_checked() {
    let module = |api: u32| {
        format!("android {{ defaultConfig {{ applicationId = \"com.x.d\"\ntargetSdk = {api} }} }}")
    };
    let tmp = kotlin("targetSdk = 36", "");
    write(tmp.path(), "app-demo/build.gradle.kts", &module(34));
    assert_eq!(blockers(&check(tmp.path())), 0);

    let tmp = kotlin("targetSdk = 34", "");
    let watch = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><uses-feature android:name=\"android.hardware.type.watch\"/></manifest>";
    write(tmp.path(), "wear/build.gradle.kts", &module(34));
    write(tmp.path(), "wear/src/main/AndroidManifest.xml", watch);
    assert_eq!(blockers(&check(tmp.path())), 1);

    let removed = "<uses-feature xmlns:tools=\"http://schemas.android.com/tools\" android:name=\"android.hardware.type.watch\" tools:node=\"remove\"/>";
    assert_eq!(
        blockers(&check(kotlin("targetSdk = 34", removed).path())),
        1
    );
}
#[test]
fn deeply_nested_files_fail_cleanly() {
    let deep = format!(
        "<?xml version=\"1.0\"?><plist version=\"1.0\">{}{}</plist>",
        "<array>".repeat(40_000),
        "</array>".repeat(40_000)
    );
    let tmp = swift("", "");
    write(tmp.path(), "App/PrivacyInfo.xcprivacy", &deep);
    ipa_with(tmp.path(), "", &[("PrivacyInfo.xcprivacy", deep.clone())]);
    let (code, out) = keelmark(&["check", "--project", tmp.path().to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    let tmp = TempDir::new().unwrap();
    write(tmp.path(), "App.xcodeproj/project.pbxproj", "{ }");
    write(tmp.path(), "App/Info.plist", &deep);
    let (code, out) = keelmark(&["check", "--project", tmp.path().to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
}
#[test]
fn a_translation_alone_is_not_the_purpose_string() {
    let tmp = swift(CAMERA, CAMERA_TEXT);
    let ja = "\"NSCameraUsageDescription\" = \"x\";".to_owned();
    ipa_with(tmp.path(), "", &[("ja.lproj/InfoPlist.strings", ja)]);
    assert_eq!(rule(&check(tmp.path()), "AP-032").len(), 1);
}
#[test]
fn text_from_string_files_of_any_target_matches_the_build() {
    let strings = |s: &str| format!("\"NSCameraUsageDescription\" = \"{s}\";");
    let tmp = swift("", CAMERA_TEXT);
    let dir = tmp.path();
    write(dir, "App/en.lproj/InfoPlist.strings", &strings("App text."));
    write(
        dir,
        "Widget/en.lproj/InfoPlist.strings",
        &strings("Widget text."),
    );
    ipa_with(
        dir,
        CAMERA_TEXT,
        &[("en.lproj/InfoPlist.strings", strings("App text."))],
    );
    assert_eq!(blockers(&check(dir)), 0);

    let tmp = swift("", CAMERA_TEXT);
    let dir = tmp.path();
    write(
        dir,
        "App/InfoPlist.xcstrings",
        r#"{"strings":{"NSCameraUsageDescription":{"localizations":{"en":{"stringUnit":{"value":"Catalog text."}}}}}}"#,
    );
    ipa_with(
        dir,
        CAMERA_TEXT,
        &[("en.lproj/InfoPlist.strings", strings("Catalog text."))],
    );
    let r = check(dir);
    assert_eq!(blockers(&r), 0, "{r:#}");
}
#[test]
fn small_review_fixes() {
    let run = |text: &str| {
        check(
            swift(
                "",
                &format!("<key>NSCameraUsageDescription</key><string>{text}</string>"),
            )
            .path(),
        )
    };
    assert_eq!(blockers(&run("TODO+ uses the camera to attach photos.")), 0);
    assert_eq!(blockers(&run("TODO")), 1);

    let tmp = TempDir::new().unwrap();
    let a = ipa(
        tmp.path(),
        "a.IPA",
        "com.x.a",
        "1",
        "",
        "<string>CA92.1</string>",
    );
    let b = ipa(
        tmp.path(),
        "b.ipa",
        "com.x.a",
        "2",
        "",
        "<string>1C8F.1</string>",
    );
    let (code, out) = keelmark(&["diff", &a, &b]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("CA92.1") && out.contains("1C8F.1"), "{out}");

    let tmp = swift("", "");
    let bad = ipa(tmp.path(), "bad.ipa", "com.\u{202e}\u{9b}31m", "1", "", "");
    let (code, out) = keelmark(&[
        "check",
        "--project",
        tmp.path().to_str().unwrap(),
        "--ipa",
        &bad,
    ]);
    assert_eq!(code, 2);
    assert!(
        !out.contains('\u{9b}') && !out.contains('\u{202e}'),
        "{out:?}"
    );
}
