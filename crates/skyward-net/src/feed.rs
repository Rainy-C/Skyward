//! Skyward's own releases, as a file on the project's object storage says:
//! which is the newest, and the zip in it for one phone.
//!
//! The file is a small JSON document, kept beside the zips it names:
//!
//! ```json
//! {
//!   "version": "0.5.1",
//!   "builds": [
//!     {
//!       "device": "warsaw",
//!       "name": "skyward-v0.5.1-warsaw-OS4.0.8.0.XHPCNXM.zip",
//!       "url": "https://example.invalid/skyward/skyward-v0.5.1-warsaw-OS4.0.8.0.XHPCNXM.zip",
//!       "size": 43492845,
//!       "sha256": "…"
//!     }
//!   ]
//! }
//! ```

use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;

/// Where the release file is, beside the zips it names.
pub const LATEST: &str = "https://pub-10b040d8497045ee912d221ff3d1dce6.r2.dev/skyward/latest.json";

/// The newest release, as the build of Skyward that asked sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newest {
    /// Its version, such as 0.5.1.
    pub version: String,
    /// It is newer than the build that asked.
    pub newer: bool,
    /// Its zip for the phone; none when it has none.
    pub build: Option<Build>,
}

/// A phone's zip in a release, which holds Skyward's image for the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// The zip's own name, such as
    /// skyward-v0.5.1-warsaw-OS4.0.8.0.XHPCNXM.zip.
    pub name: String,
    /// Where the file is, which is where it is downloaded from.
    pub url: String,
    /// The same, kept apart as the link a release hands out.
    pub link: String,
    pub size: u64,
    /// Its SHA-256, in hex.
    pub sha256: String,
}

impl Build {
    /// Where to download the zip from, in the order to try: the address a
    /// caller was given for it, then its own.
    pub fn sources(&self, located: Option<String>) -> Vec<String> {
        located.into_iter().chain([self.link.clone()]).collect()
    }
}

#[derive(Deserialize)]
struct Feed {
    version: String,
    #[serde(default)]
    builds: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    device: String,
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

/// The newest release that `answer`, the release file's text, tells of, and
/// its zip for the phone `codename` names, as the build of version `running`
/// sees it.
pub fn newest(answer: &str, codename: &str, running: &str) -> Result<Newest> {
    let feed: Feed = serde_json::from_str(answer).context("read the release file")?;
    let version = feed.version;
    let newest = semver::Version::parse(&version).with_context(|| format!("the release file names {version}"))?;
    let this = semver::Version::parse(running).with_context(|| format!("this build's version is {running}"))?;
    // Each zip is named skyward-, the version, the phone's codename, and the
    // stock build the image is made on; the phone is found by its codename.
    let start = format!("skyward-v{version}-{codename}-");
    let build = match feed.builds.into_iter().find(|b| b.device == codename && b.name.starts_with(&start) && b.name.ends_with(".zip")) {
        None => None,
        Some(b) => {
            ensure!(b.sha256.len() == 64 && b.sha256.bytes().all(|c| c.is_ascii_hexdigit()), "the release file gives {} the SHA-256 {}", b.name, b.sha256);
            ensure!(!b.url.is_empty(), "the release file gives {} no address", b.name);
            Some(Build { sha256: b.sha256.to_lowercase(), name: b.name, url: b.url.clone(), link: b.url, size: b.size })
        }
    };
    Ok(Newest { version: version.to_string(), newer: newest > this, build })
}

/// Ask the release file for Skyward's newest release, and its zip for the
/// phone `codename` names, as the build of version `running`.
pub fn ask(agent: &ureq::Agent, codename: &str, running: &str) -> Result<Newest> {
    let mut response = agent
        .get(LATEST)
        .header("User-Agent", format!("Skyward/{running}"))
        .call()
        .with_context(|| format!("ask {LATEST}"))?;
    let status = response.status();
    let body = response.body_mut().read_to_string().with_context(|| format!("read the answer of {LATEST}"))?;
    if !status.is_success() {
        bail!("the release file answered {status}");
    }
    newest(&body, codename, running)
}

/// Where the file a build's `url` hands out is now. The file is served from
/// the address it names, which does not expire, so the address stands.
pub fn locate(_agent: &ureq::Agent, url: &str, _running: &str) -> Result<String> {
    ensure!(!url.is_empty(), "the release file gives no address");
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A release file as this project writes it, with a zip for one phone.
    const ANSWERED: &str = r#"{
        "version": "0.5.1",
        "builds": [
            {
                "device": "warsaw",
                "name": "skyward-v0.5.1-warsaw-OS4.0.8.0.XHPCNXM.zip",
                "url": "https://pub.invalid/skyward/skyward-v0.5.1-warsaw-OS4.0.8.0.XHPCNXM.zip",
                "size": 43492845,
                "sha256": "62b66f7d13a0eb6c9af3359b5ec6f9c223fd9a86b1f8abab3e9d2646cb2ce534"
            }
        ]
    }"#;

    #[test]
    fn the_newest_release_gives_the_zip_for_the_phone() {
        let n = newest(ANSWERED, "warsaw", "0.5.0").unwrap();
        assert_eq!(n.version, "0.5.1");
        assert!(n.newer);
        let build = n.build.unwrap();
        assert_eq!(build.name, "skyward-v0.5.1-warsaw-OS4.0.8.0.XHPCNXM.zip");
        assert_eq!(build.size, 43492845);
        assert_eq!(build.sha256, "62b66f7d13a0eb6c9af3359b5ec6f9c223fd9a86b1f8abab3e9d2646cb2ce534");
    }

    #[test]
    fn a_phone_is_found_by_its_codename() {
        assert_eq!(newest(ANSWERED, "warsaw", "0.5.0").unwrap().build.is_some(), true);
        assert_eq!(newest(ANSWERED, "nezha", "0.5.0").unwrap().build, None, "a phone the release has no zip for");
        assert_eq!(newest(ANSWERED, "wars", "0.5.0").unwrap().build, None, "the start of a codename");
    }

    #[test]
    fn a_release_is_newer_only_than_an_older_build() {
        assert!(!newest(ANSWERED, "warsaw", "0.5.1").unwrap().newer, "the same version");
        assert!(!newest(ANSWERED, "warsaw", "0.6.0").unwrap().newer, "a build ahead of every release");
        assert!(newest(ANSWERED, "warsaw", "0.5.1-rc.1").unwrap().newer, "a build before the release it led to");
    }

    #[test]
    fn a_zip_needs_its_sha256_and_a_release_its_version() {
        let unsummed = ANSWERED.replace("62b66f7d13a0eb6c9af3359b5ec6f9c223fd9a86b1f8abab3e9d2646cb2ce534", "abc");
        assert!(newest(&unsummed, "warsaw", "0.5.0").is_err(), "a sum that is not a SHA-256");
        let unversioned = ANSWERED.replace("\"version\": \"0.5.1\"", "\"version\": \"nightly\"");
        assert!(newest(&unversioned, "warsaw", "0.5.0").is_err());
        assert!(newest("{}", "warsaw", "0.5.0").is_err());
    }

    #[test]
    fn the_address_of_a_zip_stands() {
        let build = newest(ANSWERED, "warsaw", "0.5.0").unwrap().build.unwrap();
        let url = "https://pub.invalid/skyward/skyward-v0.5.1-warsaw-OS4.0.8.0.XHPCNXM.zip";
        assert_eq!(build.sources(None), [url], "the address the file names");
        let agent = crate::http::agent(Default::default());
        assert_eq!(locate(&agent, &build.url, "0.5.0").unwrap(), url, "the same address, kept");
    }
}
