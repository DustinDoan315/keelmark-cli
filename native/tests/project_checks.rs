use keelmark::project::read_static;
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn expo(dir: &Path) {
    fs::write(dir.join("package.json"), r#"{"dependencies":{"expo":"1"}}"#).unwrap();
    let config = json!({"expo": {
        "name": "Demo",
        "ios": {"bundleIdentifier": "old.ios"},
        "android": {"package": "old.android"}
    }});
    fs::write(dir.join("app.json"), config.to_string()).unwrap();
}
fn manifest(dir: &Path, xml: &str) {
    let root = dir.join("android/app/src/main");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("AndroidManifest.xml"), xml).unwrap();
}
#[test]
fn explicit_wrong_build_fails_but_discovery_skips() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    expo(dir);
    for (flag, name) in [("--ipa", "glimpsed.ipa"), ("--aab", "app-release.aab")] {
        let src = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../packages/core/test/fixtures/expo-static")
            .join(name);
        let file = dir.join(name);
        fs::copy(src, &file).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_keelmark"))
            .args(["check", "--json", "--project"])
            .arg(dir)
            .arg(flag)
            .arg(file)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("but this project is"));
    }
    let output = Command::new(env!("CARGO_BIN_EXE_keelmark"))
        .args(["check", "--ci", "--project"])
        .arg(dir)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .matches("Skipped ")
            .count(),
        2
    );
}
#[test]
fn native_ids_override_expo_with_fallback() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    expo(dir);
    fs::create_dir(dir.join("ios")).unwrap();
    let file = dir.join("ios/Info.plist");
    plist::to_file_xml(&file, &json!({"CFBundleIdentifier":"new.ios"})).unwrap();
    manifest(dir, r#"<manifest package="new.android"/>"#);
    let app = &read_static(dir).unwrap()["app"];
    assert_eq!(app["iosBundleId"], "new.ios");
    assert_eq!(app["androidPackage"], "new.android");
    fs::write(
        dir.join("android/app/build.gradle.kts"),
        r#"applicationId = "gradle.android""#,
    )
    .unwrap();
    assert_eq!(
        read_static(dir).unwrap()["app"]["androidPackage"],
        "gradle.android"
    );
    fs::remove_file(dir.join("android/app/build.gradle.kts")).unwrap();
    plist::to_file_xml(
        file,
        &json!({"CFBundleIdentifier":"$(PRODUCT_BUNDLE_IDENTIFIER)"}),
    )
    .unwrap();
    manifest(dir, "<manifest/>");
    let app = &read_static(dir).unwrap()["app"];
    assert_eq!(app["iosBundleId"], "old.ios");
    assert_eq!(app["androidPackage"], "old.android");
}
#[test]
fn manifest_resolves_namespaces_entities_and_removals() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("package.json"),
        r#"{"dependencies":{"react-native":"1"}}"#,
    )
    .unwrap();
    manifest(
        dir,
        r#"<manifest package='com.example' xmlns:a='http://schemas.android.com/apk/res/android' xmlns:t='http://schemas.android.com/tools'>
<!-- <uses-permission a:name='ignore'/> -->
<uses-permission a:name='android.permission.READ_MEDIA_&#86;IDEO'/>
<uses-permission-sdk-23 a:name="android.permission.READ_SMS"/>
<uses-permission a:name='android.permission.READ_SMS' t:node='remove'/>
</manifest>"#,
    );
    let p = read_static(dir).unwrap();
    assert_eq!(p["app"]["androidPackage"], "com.example");
    let perms: &Value = &p["snapshots"][0]["permissions"];
    assert_eq!(
        perms,
        &json!([{"key":"android.permission.READ_MEDIA_VIDEO","locale":"en"}])
    );
}

#[test]
fn single_quoted_permission_reaches_the_report_and_malformed_xml_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    expo(dir);
    manifest(
        dir,
        r#"<manifest xmlns:android='http://schemas.android.com/apk/res/android'>
        <uses-permission android:name='android.permission.READ_MEDIA_VIDEO'/>
    </manifest>"#,
    );
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_keelmark"))
            .args(["check", "--project"])
            .arg(dir)
            .arg("--json")
            .output()
            .unwrap()
    };
    let valid = run();
    assert!(valid.status.success());
    let result: Value = serde_json::from_slice(&valid.stdout).unwrap();
    assert_eq!(result["warnings"], 1);
    assert_eq!(result["findings"][0]["ruleId"], "AN-012");
    manifest(dir, "<manifest>");
    let invalid = run();
    assert_eq!(invalid.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("AndroidManifest.xml"));
}
