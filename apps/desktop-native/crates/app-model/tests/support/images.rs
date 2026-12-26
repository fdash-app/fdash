//! Images for the core in memory: how large they are, and the renditions the core would offer of them.

use std::collections::{BTreeMap, BTreeSet};

use fdash_app_model::ContentHead;

const BUCKETS: [u64; 5] = [128, 256, 512, 1024, 2048];

#[derive(Debug, Clone)]
pub struct Images {
    /// By their path; any other is of 4000 x 3000 pixels.
    pub sizes: BTreeMap<String, (u64, u64)>,
    /// Files the core cannot make a rendition of, and those no plugin knows.
    pub broken: BTreeSet<String>,
    pub unknown: BTreeSet<String>,
    /// The setting "Image size" of the plugin.
    pub level: String,
    /// The tokens that hold now.
    pub token: u64,
    /// What every rendition consists of.
    pub bytes: Vec<u8>,
    /// Files the core learned the size of.
    known: BTreeSet<String>,
    /// `name@edge` of every rendition that was read.
    pub reads: Vec<String>,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            sizes: BTreeMap::new(),
            broken: BTreeSet::new(),
            unknown: BTreeSet::new(),
            level: "auto".to_owned(),
            token: 1,
            bytes: b"a picture".to_vec(),
            known: BTreeSet::new(),
            reads: Vec::new(),
        }
    }
}

impl Images {
    /// The hints for one file.
    pub fn offer(&mut self, path: &str, edge: u64, with_facts: bool) -> String {
        if self.unknown.contains(path) {
            return r#"{"items":[{"rendition":{"state":"none"}}]}"#.to_owned();
        }
        let edge = BUCKETS.into_iter().find(|bucket| *bucket >= edge);
        let edge = edge.unwrap_or(2048);
        if self.broken.contains(path) {
            return format!(r#"{{"items":[{{"rendition":{{"state":"failed","edge":{edge}}}}}]}}"#);
        }
        if with_facts {
            self.known.insert(path.to_owned());
        }
        let size = if self.known.contains(path) {
            let (width, height) = self.size(path);
            format!(r#","pixelSize":{{"width":{width},"height":{height}}}"#)
        } else {
            String::new()
        };
        let token = format!("{}:{edge}:{path}", self.token);
        format!(
            r#"{{"items":[{{"rendition":{{"state":"available","token":"{token}","edge":{edge}{size}}}}}]}}"#
        )
    }

    fn size(&self, path: &str) -> (u64, u64) {
        self.sizes.get(path).copied().unwrap_or((4000, 3000))
    }

    pub fn read(&mut self, token: &str) -> (ContentHead, Vec<u8>) {
        let head = |status| ContentHead {
            status,
            headers: Vec::new(),
        };
        let mut parts = token.splitn(3, ':');
        let [version, edge, path] = [(); 3].map(|()| parts.next().unwrap_or_default());
        if version != self.token.to_string() {
            let error = r#"{"error":{"code":"PERMISSION_DENIED","message":"old"}}"#;
            return (head(403), error.as_bytes().to_vec());
        }
        self.known.insert(path.to_owned());
        let name = path.rsplit('/').next().unwrap_or_default();
        self.reads.push(format!("{name}@{edge}"));
        (head(200), self.bytes.clone())
    }

    pub fn settings(&self) -> String {
        format!(
            r#"{{"revision":1,"schema":{{"type":"object","properties":{{}}}},"values":{{"imageSize":"{}"}},"sets":{{"phone":{{}}}},"secrets":{{}}}}"#,
            self.level
        )
    }
}
