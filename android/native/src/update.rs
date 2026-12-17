use serde_json::Value;
use std::borrow::Cow;
use std::cmp::Ordering;

#[derive(Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub file_name: String,
    pub release_notes: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReleaseLookup {
    Available(UpdateInfo),
    UpToDate,
    Failed(&'static str),
}

fn components(version: &str) -> Option<Vec<i64>> {
    let version = version.trim();
    let version = version.strip_prefix('v').unwrap_or(version);
    let version = version.split_once('-').map_or(version, |(main, _)| main);
    version
        .split('.')
        .map(|part| part.parse::<i64>().ok())
        .collect()
}

/// Numeric dotted comparison, with missing components treated as zero.
pub fn is_newer(remote: &str, current: &str) -> bool {
    let (Some(remote), Some(current)) = (components(remote), components(current)) else {
        return false;
    };
    let count = remote.len().max(current.len());
    let padded = |parts: Vec<_>| parts.into_iter().chain(std::iter::repeat(0)).take(count);
    padded(remote).cmp(padded(current)) == Ordering::Greater
}

fn opt_string<'a>(value: &'a Value, key: &str) -> Cow<'a, str> {
    match value.get(key) {
        Some(Value::String(value)) => Cow::Borrowed(value),
        None | Some(Value::Null) => Cow::Borrowed(""),
        Some(other) => Cow::Owned(other.to_string()),
    }
}

fn select_apk(assets: &Value) -> Option<&Value> {
    let mut first_apk = None;
    for asset in assets.as_array()? {
        let name = opt_string(asset, "name").trim().to_ascii_lowercase();
        if !name.ends_with(".apk") {
            continue;
        }
        if name.contains("arm64-v8a") {
            return Some(asset);
        }
        first_apk.get_or_insert(asset);
    }
    first_apk
}

pub fn parse_latest(payload: &str, current: &str) -> ReleaseLookup {
    let Ok(release @ Value::Object(_)) = serde_json::from_str(payload) else {
        return ReleaseLookup::Failed("版本信息解析失败");
    };
    let tag = opt_string(&release, "tag_name");
    let tag = tag.trim();
    if tag.is_empty() {
        return ReleaseLookup::Failed("最新版本缺少版本号");
    }
    if components(tag).is_none() {
        return ReleaseLookup::Failed("最新版本号无效");
    }
    if !is_newer(tag, current) {
        return ReleaseLookup::UpToDate;
    }
    let Some(asset) = select_apk(&release["assets"]) else {
        return ReleaseLookup::Failed("最新版本没有提供安装包");
    };
    let url = opt_string(asset, "browser_download_url");
    let url = url.trim();
    if !url.starts_with("https://") {
        return ReleaseLookup::Failed("安装包下载地址无效");
    }
    ReleaseLookup::Available(UpdateInfo {
        version: tag.strip_prefix('v').unwrap_or(tag).to_owned(),
        download_url: url.to_owned(),
        file_name: opt_string(asset, "name").trim().to_owned(),
        release_notes: opt_string(&release, "body").trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_numeric_segments_and_ignores_suffixes() {
        for (remote, current) in [
            ("0.1.10", "0.1.9"),
            ("0.2", "0.1.9"),
            ("1.0.0.1", "1.0.0"),
            ("v0.2.0", "0.1.0"),
            ("0.2.0-beta", "0.1.0"),
        ] {
            assert!(is_newer(remote, current));
        }
        for (remote, current) in [
            ("0.1.9", "0.1.10"),
            ("0.1", "0.1.0"),
            ("latest", "0.1.0"),
            ("0.2.x", "0.1.0"),
        ] {
            assert!(!is_newer(remote, current));
        }
        assert!(components("latest").is_none());
        assert!(components("0.2.x").is_none());
        assert!(components("v").is_none());
        assert!(components("0.2.0-beta").is_some());
    }

    #[test]
    fn prefers_arm64_and_falls_back_to_the_first_apk() {
        let payload = r#"{"tag_name":"v0.2.0","body":"- 修复若干问题","assets":[
            {"name":"notes.txt","browser_download_url":"https://example.com/n.txt"},
            {"name":"Hydrogen-universal.APK","browser_download_url":"https://example.com/u.apk"},
            {"name":"Hydrogen-arm64-v8a.apk","browser_download_url":"https://example.com/a.apk"}
        ]}"#;
        let ReleaseLookup::Available(info) = parse_latest(payload, "0.1.0") else {
            panic!("expected an APK");
        };
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.release_notes, "- 修复若干问题");
        assert_eq!(info.download_url, "https://example.com/a.apk");
        let fallback = payload.replace("Hydrogen-arm64-v8a.apk", "notes.zip");
        let ReleaseLookup::Available(info) = parse_latest(&fallback, "0.1.0") else {
            panic!("expected an APK");
        };
        assert_eq!(info.download_url, "https://example.com/u.apk");
    }

    #[test]
    fn keeps_up_to_date_and_malformed_release_outcomes_distinct() {
        for tag in ["v0.1.0", "0.0.9"] {
            assert_eq!(
                parse_latest(&format!(r#"{{"tag_name":"{tag}"}}"#), "0.1.0"),
                ReleaseLookup::UpToDate
            );
        }
        for (payload, message) in [
            ("not json", "版本信息解析失败"),
            (r#"{"assets":[]}"#, "最新版本缺少版本号"),
            (r#"{"tag_name":"latest"}"#, "最新版本号无效"),
            (r#"{"tag_name":"0.2.x"}"#, "最新版本号无效"),
            (r#"{"tag_name":"v"}"#, "最新版本号无效"),
            (
                r#"{"tag_name":"v0.2.0","assets":[{"name":"readme.md"}]}"#,
                "最新版本没有提供安装包",
            ),
            (
                r#"{"tag_name":"v0.2.0","assets":[{"name":"x.apk","browser_download_url":" "}]}"#,
                "安装包下载地址无效",
            ),
            (
                r#"{"tag_name":"v0.2.0","assets":[{"name":"x.apk",
                    "browser_download_url":"http://example.com/x.apk"}]}"#,
                "安装包下载地址无效",
            ),
        ] {
            assert_eq!(
                parse_latest(payload, "0.1.0"),
                ReleaseLookup::Failed(message)
            );
        }
    }
}
