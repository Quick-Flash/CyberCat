//! GitHub prerelease selection and bounded, checksum-verified APK downloads.
//! Ported from Roamlog (`~/dev/traveler/src/updates.rs`).
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

const REPO: &str = "https://github.com/Quick-Flash/CyberCat";
const APK_NAME: &str = "cybercat.apk";
const MAX_APK: u64 = 256 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub code: u64,
    pub tag: String,
    pub notes: String,
    pub url: String,
    pub digest: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    browser_download_url: String,
    digest: Option<String>,
    size: u64,
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(seconds)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .https_only(true)
        .build()
        .into()
}

/// The newest release newer than `current`, or None.
pub fn latest(current: u64) -> Result<Option<Update>, String> {
    let bytes = release_list()?;
    select(&bytes, current)
}

fn release_list() -> Result<Vec<u8>, String> {
    let mut reply = agent(30)
        .get("https://api.github.com/repos/Quick-Flash/CyberCat/releases?per_page=100")
        .header("User-Agent", "CyberCat-updater")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let bytes = reply
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn select(bytes: &[u8], current: u64) -> Result<Option<Update>, String> {
    let releases: Vec<Release> = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    Ok(releases
        .into_iter()
        .filter_map(|r| {
            if r.draft || !r.prerelease {
                return None;
            }
            let mut parts = r.tag_name.split('-');
            if parts.next() != Some("nightly") {
                return None;
            }
            let code = parts.next()?.parse::<u64>().ok()?;
            if code <= current
                || code > 2_100_000_000
                || !r
                    .tag_name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                return None;
            }
            let asset = r
                .assets
                .into_iter()
                .find(|a| a.name == APK_NAME && a.state == "uploaded")?;
            let digest = asset.digest?.strip_prefix("sha256:")?.to_ascii_lowercase();
            if digest.len() != 64
                || !digest.bytes().all(|b| b.is_ascii_hexdigit())
                || asset.size == 0
                || asset.size > MAX_APK
                || asset.browser_download_url
                    != format!("{REPO}/releases/download/{}/{APK_NAME}", r.tag_name)
            {
                return None;
            }
            Some(Update {
                code,
                tag: r.tag_name,
                notes: r.body.unwrap_or_default(),
                url: asset.browser_download_url,
                digest,
                size: asset.size,
            })
        })
        .max_by_key(|u| u.code))
}

fn copy_verified(
    mut reader: impl Read,
    mut writer: impl Write,
    update: &Update,
) -> Result<(), String> {
    let mut hash = Sha256::new();
    let mut count = 0u64;
    let mut buf = [0u8; 65536];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > update.size || count > MAX_APK {
            return Err("APK download exceeds expected size".into());
        }
        hash.update(&buf[..n]);
        writer.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    if count != update.size || format!("{:x}", hash.finalize()) != update.digest {
        return Err("APK checksum/size mismatch; update discarded".into());
    }
    Ok(())
}

/// Downloads the release APK into `directory`, verified against its digest.
pub fn download(update: &Update, directory: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let pending = directory.join("cybercat-update.apk.part");
    let final_path = directory.join("cybercat-update.apk");
    let result = (|| {
        let mut reply = agent(600)
            .get(&update.url)
            .header("User-Agent", "CyberCat-updater")
            .call()
            .map_err(|e| e.to_string())?;
        let mut file = fs::File::create(&pending).map_err(|e| e.to_string())?;
        copy_verified(reply.body_mut().as_reader(), &mut file, update)?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&pending, &final_path).map_err(|e| e.to_string())?;
        Ok(final_path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(pending);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(code: u64) -> serde_json::Value {
        let tag = format!("nightly-{code}-123-1");
        json!({"tag_name":tag,"draft":false,"prerelease":true,"body":"Changes","assets":[
            {"name":APK_NAME,"state":"uploaded","browser_download_url":format!("{REPO}/releases/download/{tag}/{APK_NAME}"),"digest":format!("sha256:{}","a".repeat(64)),"size":3}]})
    }

    fn choose(values: Vec<serde_json::Value>, current: u64) -> Option<Update> {
        select(&serde_json::to_vec(&values).unwrap(), current).unwrap()
    }

    #[test]
    fn selects_newest_version() {
        let found = choose(vec![release(1002), release(1005), release(1003)], 1001).unwrap();
        assert_eq!(found.code, 1005);
        assert!(choose(vec![release(1005)], 1005).is_none());
    }

    #[test]
    fn skips_drafts_and_bad_urls() {
        let mut draft = release(1009);
        draft["draft"] = json!(true);
        let mut url = release(1007);
        url["assets"][0]["browser_download_url"] = json!("https://evil.example/cybercat.apk");
        assert!(choose(vec![draft, url], 1000).is_none());
    }

    #[test]
    fn selects_matching_firmware_independent_of_apk() {
        let mut entry = release(1005);
        let tag = entry["tag_name"].as_str().unwrap().to_owned();
        let assets = entry["assets"].as_array_mut().unwrap();
        assets.clear();
        for name in [
            "cybercat-board3.bin",
            "cybercat-board3.manifest",
            "recovery-board3.bin",
            "recovery-board3.manifest",
        ] {
            assets.push(json!({"name":name,"state":"uploaded","browser_download_url":format!("{REPO}/releases/download/{tag}/{name}"),"digest":format!("sha256:{}","a".repeat(64)),"size":112}));
        }
        let bytes = serde_json::to_vec(&vec![entry]).unwrap();
        let found = select_firmware(&bytes, 1000, 3).unwrap().unwrap();
        assert_eq!(found.code, 1005);
        assert!(found.recovery.is_some());
        assert!(select_firmware(&bytes, 1000, 2).unwrap().is_none());
        assert!(select_firmware(&bytes, 1005, 3).unwrap().is_none());
    }

    #[test]
    fn checksum_mismatch_is_rejected() {
        let update = choose(vec![release(1005)], 1000).unwrap();
        assert!(copy_verified(&b"abc"[..], Vec::new(), &update).is_err());
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FirmwareUpdate {
    pub code: u64,
    pub image: Update,
    pub manifest: Update,
    pub recovery: Option<(Update, Update)>,
}

pub fn latest_firmware(current: u64, board: u8) -> Result<Option<FirmwareUpdate>, String> {
    select_firmware(&release_list()?, current, board)
}

fn select_firmware(
    bytes: &[u8],
    current: u64,
    board: u8,
) -> Result<Option<FirmwareUpdate>, String> {
    let board_name = match board {
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "1-ili9341",
        _ => return Ok(None),
    };
    let releases: Vec<Release> = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let image_name = format!("cybercat-board{board_name}.bin");
    let manifest_name = format!("cybercat-board{board_name}.manifest");
    Ok(releases
        .into_iter()
        .filter_map(|release| {
            if release.draft
                || !release.prerelease
                || !release
                    .tag_name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                return None;
            }
            let code = release
                .tag_name
                .strip_prefix("nightly-")?
                .split('-')
                .next()?
                .parse::<u64>()
                .ok()?;
            if code <= current || code > 2_100_000_000 {
                return None;
            }
            let asset = |name: &str, max: u64| {
                let a = release
                    .assets
                    .iter()
                    .find(|a| a.name == name && a.state == "uploaded")?;
                let digest = a
                    .digest
                    .as_ref()?
                    .strip_prefix("sha256:")?
                    .to_ascii_lowercase();
                if a.size == 0
                    || a.size > max
                    || digest.len() != 64
                    || !digest.bytes().all(|b| b.is_ascii_hexdigit())
                    || a.browser_download_url
                        != format!("{REPO}/releases/download/{}/{name}", release.tag_name)
                {
                    return None;
                }
                Some(Update {
                    code,
                    tag: release.tag_name.clone(),
                    notes: String::new(),
                    url: a.browser_download_url.clone(),
                    digest,
                    size: a.size,
                })
            };
            Some(FirmwareUpdate {
                code,
                image: asset(&image_name, 4 * 1024 * 1024)?,
                manifest: asset(&manifest_name, 112)?,
                recovery: asset(&format!("recovery-board{board_name}.manifest"), 112).zip(asset(
                    &format!("recovery-board{board_name}.bin"),
                    1024 * 1024,
                )),
            })
        })
        .max_by_key(|u| u.code))
}

pub fn download_firmware(update: &FirmwareUpdate, directory: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join("cybercat-firmware.bin");
    let mut output = fs::File::create(&path).map_err(|e| e.to_string())?;
    for asset in [&update.manifest, &update.image] {
        let mut response = agent(120)
            .get(&asset.url)
            .header("User-Agent", "CyberCat-updater")
            .call()
            .map_err(|e| e.to_string())?;
        copy_verified(response.body_mut().as_reader(), &mut output, asset)?;
    }
    output.sync_all().map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(target_os = "android")]
pub fn install_recovery(update: &FirmwareUpdate, address: &str, token: &str) -> Result<(), String> {
    let (manifest, image) = update
        .recovery
        .as_ref()
        .ok_or("Recovery release unavailable")?;
    if token.len() != 16 {
        return Err("Pair CyberCat before updating recovery".into());
    }
    let mut bundle = token.as_bytes().to_vec();
    for asset in [manifest, image] {
        let mut response = agent(120)
            .get(&asset.url)
            .header("User-Agent", "CyberCat-updater")
            .call()
            .map_err(|e| e.to_string())?;
        copy_verified(response.body_mut().as_reader(), &mut bundle, asset)?;
    }
    let host = url_for_device(address)?;
    let local: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .build()
        .into();
    local
        .post(format!("http://{host}/recovery-update"))
        .send(bundle.as_slice())
        .map_err(|e| format!("Recovery update failed: {e}"))?;
    Ok(())
}

#[cfg(target_os = "android")]
fn url_for_device(address: &str) -> Result<String, String> {
    let host = address
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/')
        .split(':')
        .next()
        .unwrap_or("");
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return Err("Invalid board address".into());
    }
    Ok(host.to_owned())
}
