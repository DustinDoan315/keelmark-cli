//! What each rule means, in words. The checks themselves are in engine.rs.

pub struct Rule {
    pub id: &'static str,
    pub store: &'static str,
    pub title: &'static str,
    pub why: &'static str,
    pub fix: &'static str,
    pub closes: &'static str,
    pub good: &'static str,
    pub bad: &'static str,
    pub docs: &'static str,
}

const PURPOSE_DOCS: &str =
    "https://developer.apple.com/documentation/uikit/requesting-access-to-protected-resources";
const PURPOSE_CLOSES: &str = "The purpose string says what the app does with the data";

/// In the order they run.
pub const RULES: &[Rule] = &[
    Rule {
        id: "AP-031",
        store: "ios",
        title: "The build has a different purpose string than the project",
        why: "Users and App Review see the text in the build, not the text in your project. A config plugin or an old build often replaces it.",
        fix: "Make a new build, and check that a config plugin doesn't replace the text",
        closes: "A new build reaches the store with the project text",
        good: "Project and build both say \"Scan receipts to add them to your expenses.\"",
        bad: "The project explains the use, but the build says \"Allow App to access your camera\".",
        docs: PURPOSE_DOCS,
    },
    Rule {
        id: "AP-R03",
        store: "ios",
        title: "A purpose string names the permission, not the purpose",
        why: "App Review rejects purpose strings that don't explain the use (Guideline 5.1.1).",
        fix: "Say what the app does with the data, with an example",
        closes: PURPOSE_CLOSES,
        good: "Scan receipts to add them to your expenses.",
        bad: "Allow App to access your camera",
        docs: "https://developer.apple.com/app-store/review/guidelines/#data-collection-and-storage",
    },
    Rule {
        id: "AP-030",
        store: "ios",
        title: "A purpose string is empty",
        why: "App Review rejects empty purpose strings, and the upload can fail (ITMS-90683).",
        fix: "Say what the app does with the data",
        closes: PURPOSE_CLOSES,
        good: "Scan receipts to add them to your expenses.",
        bad: "An empty string",
        docs: PURPOSE_DOCS,
    },
    Rule {
        id: "AP-032",
        store: "ios",
        title: "The app uses a permission without a purpose string",
        why: "iOS stops an app that asks for a permission without its purpose string, and the upload can fail (ITMS-90683).",
        fix: "Add the key to the app's Info.plist and say what the app does with the data",
        closes: "The purpose string is in the project and the build",
        good: "NSCameraUsageDescription = Scan receipts to add them to your expenses.",
        bad: "Code opens the camera, but Info.plist has no NSCameraUsageDescription.",
        docs: PURPOSE_DOCS,
    },
    Rule {
        id: "AP-040",
        store: "ios",
        title: "A required-reason API is not declared",
        why: "Apple says App Store Connect doesn't accept apps that use these APIs without a declared reason (ITMS-91053). Some still get through, so this is a warning.",
        fix: "Add this category to PrivacyInfo.xcprivacy with the reason on Apple's list that matches how the app uses it",
        closes: "The app's PrivacyInfo.xcprivacy lists the category with a reason",
        good: "PrivacyInfo.xcprivacy lists NSPrivacyAccessedAPICategoryUserDefaults with a reason that is true for the app.",
        bad: "Code uses UserDefaults, but the app's privacy manifest doesn't mention it.",
        docs: "https://developer.apple.com/documentation/bundleresources/describing-use-of-required-reason-api",
    },
    Rule {
        id: "AN-012",
        store: "android",
        title: "A permission needs a Play Console declaration",
        why: "Google Play rejects releases that use this permission without an approved declaration.",
        fix: "File the declaration in Play Console (App content), or remove the permission",
        closes: "The declaration is approved in Play Console (App content), or the permission is removed",
        good: "Use the system photo picker, which needs no permission.",
        bad: "READ_MEDIA_IMAGES is in the manifest and no declaration was filed.",
        docs: "https://support.google.com/googleplay/android-developer/answer/9888170",
    },
    Rule {
        id: "AN-013",
        store: "android",
        title: "The app targets an old Android version",
        why: "Google Play doesn't accept new apps or updates below its target API level.",
        fix: "Raise targetSdk, test on that Android version, and build again",
        closes: "The build targets the API level Google Play requires",
        good: "targetSdk = 36",
        bad: "targetSdk = 34",
        docs: "https://developer.android.com/google/play/requirements/target-sdk",
    },
];

pub fn find(id: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.id.eq_ignore_ascii_case(id))
}

pub fn explain(id: &str) -> Result<String, String> {
    let r = find(id).ok_or_else(|| {
        let known: Vec<_> = RULES.iter().map(|r| r.id).collect();
        format!("No rule {id}. Known rules: {}", known.join(", "))
    })?;
    Ok(format!(
        "{} · {}\n\nWhy   {}\nFix   {}\nGood  {}\nBad   {}\nDocs  {}",
        r.id, r.title, r.why, r.fix, r.good, r.bad, r.docs
    ))
}
