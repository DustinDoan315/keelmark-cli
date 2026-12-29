use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::Value;
use std::{env, fs, io::Write, path::PathBuf};
const KEY: &str = "j9ZmHBDttrCgkaO2bMk06yKKfl7USU5_vYqQejaQrd8";
fn verify(token: &str, key: &str, allow: bool) -> Result<Value, &'static str> {
    let parts: Vec<_> = token.trim().split('.').collect();
    let ["KM1", body, sig] = parts.as_slice() else {
        return Err("Not a Keelmark licence key");
    };
    let bad = "The signature does not match; the key was changed or is not ours";
    let raw: [u8; 32] = B64
        .decode(key)
        .map_err(|_| bad)?
        .try_into()
        .map_err(|_| bad)?;
    let signature = Signature::from_slice(&B64.decode(sig).map_err(|_| bad)?).map_err(|_| bad)?;
    VerifyingKey::from_bytes(&raw)
        .map_err(|_| bad)?
        .verify_strict(format!("KM1.{body}").as_bytes(), &signature)
        .map_err(|_| bad)?;
    let invalid = "The key is signed but unreadable";
    let data: Value =
        serde_json::from_slice(&B64.decode(body).map_err(|_| invalid)?).map_err(|_| invalid)?;
    if data["v"] != 1
        || !matches!(data["plan"].as_str(), Some("pro" | "agency"))
        || data["email"].as_str().unwrap_or_default().is_empty()
    {
        return Err("Unknown licence format");
    }
    if data["test"] == true && !allow {
        return Err("This key came from a test-mode order");
    }
    Ok(data)
}
fn directory() -> Result<PathBuf, String> {
    let var = |k: &str| env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(p) = var("KEELMARK_HOME") {
        return Ok(p);
    }
    let h = env::home_dir().ok_or("No home directory")?;
    Ok(match env::consts::OS {
        "macos" => h.join("Library/Application Support/Keelmark"),
        "windows" => var("LOCALAPPDATA")
            .unwrap_or_else(|| h.join("AppData/Local"))
            .join("Keelmark"),
        _ => var("XDG_DATA_HOME")
            .unwrap_or_else(|| h.join(".local/share"))
            .join("keelmark"),
    })
}
pub fn execute(activate: Option<String>) -> Result<(), String> {
    let dir = directory()?;
    let file = dir.join("licence.key");
    let saving = activate.is_some();
    let Some(token) = activate
        .or_else(|| env::var("KEELMARK_LICENCE").ok().filter(|v| !v.is_empty()))
        .or_else(|| fs::read_to_string(&file).ok())
    else {
        println!("Free plan. Activate Pro with: keelmark licence activate <key>");
        return Ok(());
    };
    let prefix = if saving {
        "Licence not activated"
    } else {
        "The saved licence is not valid"
    };
    let d = verify(
        &token,
        KEY,
        env::var("KEELMARK_ALLOW_TEST_LICENCE").as_deref() == Ok("1"),
    )
    .map_err(|e| format!("{prefix}: {e}."))?;
    let plan = if d["plan"] == "pro" { "Pro" } else { "Agency" };
    let email = d["email"].as_str().unwrap_or_default();
    let until = d["updatesUntil"].as_str().ok_or("Missing renewal date")?;
    let date = until.get(..10).ok_or("Invalid renewal date")?;
    let expiry = chrono::DateTime::parse_from_rfc3339(until).map_err(|_| "Invalid renewal date")?;
    if saving {
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        writeln!(tmp, "{}", token.trim()).map_err(|e| e.to_string())?;
        tmp.persist(&file).map_err(|e| e.to_string())?;
        println!(
            "Keelmark {plan} activated for {email}.\nUpdates included until {date}. Saved to {}",
            file.display()
        );
    } else {
        let founding = if d["founding"] == true {
            " (founding)"
        } else {
            ""
        };
        println!("Keelmark {plan}{founding} · {email}");
        if chrono::Utc::now() <= expiry {
            println!("Updates included until {date}.")
        } else {
            println!("Updates ended {date}. Pro keeps working; renew for new rules.")
        }
    }
    Ok(())
}
#[test]
fn typescript_test_key() {
    let token="KM1.eyJ2IjoxLCJwbGFuIjoicHJvIiwiZW1haWwiOiJ0ZXN0QGV4YW1wbGUub3JnIiwidGVzdCI6dHJ1ZSwidXBkYXRlc1VudGlsIjoiMjAyMS0wMS0wMVQwMDowMDowMFoifQ.7OBpkLq_kKvz8fisPXUhnqPcPGIBlENotOL5YYSVOtSlM7YU0k2T2Xr-PlnE_SGL66AEQYcanAeaVyBg0DgHBA";
    let public = "7_pACJSw4J8IMxrGW19KfXZDf_5pTZCCZPFG6Ek1XQc";
    assert_eq!(verify(token, public, true).unwrap()["plan"], "pro");
    assert!(verify(token, public, false).is_err());
    assert!(verify(token, KEY, true).is_err());
}

#[test]
fn matches_webhook_verification_key() {
    let source = include_str!("../../packages/licence/src/public-key.ts");
    assert!(source.contains(&format!("export const LICENCE_PUBLIC_KEY = '{KEY}';")));
}
