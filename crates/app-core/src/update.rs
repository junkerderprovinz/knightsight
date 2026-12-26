//! Whether GitHub has a newer release than the running version.

use serde::Deserialize;

pub const LATEST: &str = "https://api.github.com/repos/junkerderprovinz/knightsight/releases/latest";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// The version of the latest release in GitHub's answer when it is newer than `current`.
pub fn newer(answer: &str, current: &str) -> Option<String> {
    let release: Release = serde_json::from_str(answer).ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    let latest = release.tag_name.trim_start_matches('v');
    (version(latest)? > version(current)?).then(|| latest.to_owned())
}

/// A version as major, minor, patch and whether it is a release, so 2.0.0-dev comes before 2.0.0.
fn version(text: &str) -> Option<(u64, u64, u64, bool)> {
    let (numbers, pre) = match text.split_once('-') {
        Some((numbers, _)) => (numbers, true),
        None => (text, false),
    };
    let mut parts = numbers.split('.').map(str::parse::<u64>);
    let major = parts.next()?.ok()?;
    let minor = parts.next().unwrap_or(Ok(0)).ok()?;
    let patch = parts.next().unwrap_or(Ok(0)).ok()?;
    Some((major, minor, patch, !pre))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str) -> String {
        format!(r#"{{"tag_name": "{tag}", "name": "KnightSight {tag}", "draft": false, "prerelease": false}}"#)
    }

    #[test]
    fn a_higher_release_is_newer() {
        assert_eq!(newer(&answer("v2.0.1"), "2.0.0"), Some("2.0.1".into()));
        assert_eq!(newer(&answer("v2.1.0"), "2.0.9"), Some("2.1.0".into()));
        assert_eq!(newer(&answer("3.0.0"), "2.12.4"), Some("3.0.0".into()));
    }

    #[test]
    fn the_same_or_an_older_release_is_not() {
        assert_eq!(newer(&answer("v2.0.0"), "2.0.0"), None);
        assert_eq!(newer(&answer("v1.1.7"), "2.0.0"), None);
    }

    #[test]
    fn a_release_beats_its_own_development_version() {
        assert_eq!(newer(&answer("v2.0.0"), "2.0.0-dev"), Some("2.0.0".into()));
        assert_eq!(newer(&answer("v1.1.7"), "2.0.0-dev"), None);
    }

    #[test]
    fn drafts_prereleases_and_odd_answers_bring_nothing() {
        assert_eq!(newer(r#"{"tag_name": "v9.0.0", "prerelease": true}"#, "2.0.0"), None);
        assert_eq!(newer(r#"{"tag_name": "v9.0.0", "draft": true}"#, "2.0.0"), None);
        assert_eq!(newer(r#"{"message": "API rate limit exceeded"}"#, "2.0.0"), None);
        assert_eq!(newer(&answer("nightly"), "2.0.0"), None);
        assert_eq!(newer("<html>", "2.0.0"), None);
    }
}
