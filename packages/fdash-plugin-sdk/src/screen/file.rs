//! The files a screen is opened with, and their paths as JSON.
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};

use super::wire::json_text;
use crate::types::{MountStep, PathSegment, VfsPath};

/// A file or folder handed to the screen. As JSON it goes into the input of a task.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    /// Says which file it is, the same text for the same file: for the key of a row, and to compare.
    pub key: String,
    pub path: FilePath,
    pub display_name: String,
    pub kind: FileKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    File,
    Directory,
    Symlink,
    Other,
}

/// A path as the plugin's tasks take it: `path.into()` is the `VfsPath` of the host's functions.
#[derive(Debug, Clone)]
pub struct FilePath(pub VfsPath);

impl From<FilePath> for VfsPath {
    fn from(path: FilePath) -> Self {
        path.0
    }
}

impl File {
    /// `file`: `ScreenFile` of the contracts.
    pub(crate) fn told(file: &Value) -> Option<Self> {
        let path = FilePath(from_core(file.get("path")?)?);
        Some(Self {
            key: path.key(),
            path,
            display_name: file.get("displayName")?.as_str()?.to_owned(),
            kind: match file.get("kind")?.as_str()? {
                "file" => FileKind::File,
                "directory" => FileKind::Directory,
                "symlink" => FileKind::Symlink,
                "other" => FileKind::Other,
                _ => return None,
            },
        })
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn tell(&self) -> Value {
        json!({ "path": self.path.to_core(), "displayName": self.display_name, "kind": self.kind })
    }
}

impl FilePath {
    /// As the core writes it.
    pub(crate) fn told(path: &Value) -> Option<Self> {
        from_core(path).map(Self)
    }

    /// Of a root its id.
    pub(crate) fn name(&self) -> PathSegment {
        let name = self.0.segments.last().cloned();
        name.unwrap_or_else(|| PathSegment::Text(self.0.root_id.clone()))
    }

    /// Says which file it means, as [`File::key`] does.
    pub fn key(&self) -> String {
        let VfsPath {
            root_id,
            mounts,
            segments,
        } = &self.0;
        let mut all = vec![json!(root_id)];
        all.extend(mounts.iter().map(|mount| {
            let source = mount.source.iter().map(segment_to_core);
            Value::Array(
                [json!(mount.provider_id)]
                    .into_iter()
                    .chain(source)
                    .collect(),
            )
        }));
        all.push(segments.iter().map(segment_to_core).collect());
        json_text(&Value::Array(all))
    }

    /// As the core writes it, with the files that were opened as folders inside each other.
    pub(crate) fn to_core(&self) -> Value {
        let VfsPath {
            root_id,
            mounts,
            segments,
        } = &self.0;
        let mut mount = Value::Null;
        for step in mounts {
            let source = core_path(root_id, mount, &step.source);
            mount = json!({ "source": source, "providerId": step.provider_id });
        }
        core_path(root_id, mount, segments)
    }
}

/// A name for display: Unicode as it is, bytes that are not valid UTF-8 as `\xNN`. Never parse it back.
pub(crate) fn display(name: &PathSegment) -> String {
    let bytes = match name {
        PathSegment::Text(name) => return name.clone(),
        PathSegment::Bytes(bytes) => BASE64.decode(bytes).unwrap_or_default(),
    };
    let mut text = String::new();
    for chunk in bytes.utf8_chunks() {
        text.push_str(chunk.valid());
        for byte in chunk.invalid() {
            text.push_str(&format!("\\x{byte:02X}"));
        }
    }
    text
}

fn core_path(root: &str, mount: Value, segments: &[PathSegment]) -> Value {
    let segments: Value = segments.iter().map(segment_to_core).collect();
    match mount {
        Value::Null => json!({ "rootId": root, "segments": segments }),
        mount => json!({ "rootId": root, "mount": mount, "segments": segments }),
    }
}

fn segment_to_core(segment: &PathSegment) -> Value {
    match segment {
        PathSegment::Text(name) => json!(name),
        PathSegment::Bytes(bytes) => json!({ "bytes": bytes }),
    }
}

fn segment_from_core(segment: &Value) -> Option<PathSegment> {
    Some(match segment {
        Value::String(name) => PathSegment::Text(name.clone()),
        other => PathSegment::Bytes(other.get("bytes")?.as_str()?.to_owned()),
    })
}

fn from_core(path: &Value) -> Option<VfsPath> {
    let segments = path.get("segments")?.as_array()?.iter();
    let segments = segments.map(segment_from_core).collect::<Option<_>>()?;
    let root_id = path.get("rootId")?.as_str()?.to_owned();
    let mut mounts = vec![];
    if let Some(mount) = path.get("mount") {
        let source = from_core(mount.get("source")?)?;
        mounts = source.mounts;
        mounts.push(MountStep {
            source: source.segments,
            provider_id: mount.get("providerId")?.as_str()?.to_owned(),
        });
    }
    Some(VfsPath {
        root_id,
        mounts,
        segments,
    })
}

/// The form of the plugin interface, the same that a task in TypeScript has.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Path {
    root_id: String,
    mounts: Vec<Mount>,
    segments: Vec<Segment>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mount {
    source: Vec<Segment>,
    provider_id: String,
}

#[derive(Serialize, Deserialize)]
struct Segment {
    tag: String,
    val: String,
}

impl From<&PathSegment> for Segment {
    fn from(segment: &PathSegment) -> Self {
        let (tag, val) = match segment {
            PathSegment::Text(name) => ("text", name),
            PathSegment::Bytes(bytes) => ("bytes", bytes),
        };
        Self {
            tag: tag.to_owned(),
            val: val.clone(),
        }
    }
}

fn segments_of(told: Vec<Segment>) -> Result<Vec<PathSegment>, String> {
    let segment = |Segment { tag, val }| match tag.as_str() {
        "text" => Ok(PathSegment::Text(val)),
        "bytes" => Ok(PathSegment::Bytes(val)),
        other => Err(format!("A name of a path is no '{other}'")),
    };
    told.into_iter().map(segment).collect()
}

impl Serialize for FilePath {
    fn serialize<To: Serializer>(&self, to: To) -> Result<To::Ok, To::Error> {
        let VfsPath {
            root_id,
            mounts,
            segments,
        } = &self.0;
        let mounts = mounts.iter().map(|mount| Mount {
            source: mount.source.iter().map(Segment::from).collect(),
            provider_id: mount.provider_id.clone(),
        });
        let path = Path {
            root_id: root_id.clone(),
            mounts: mounts.collect(),
            segments: segments.iter().map(Segment::from).collect(),
        };
        path.serialize(to)
    }
}

impl<'de> Deserialize<'de> for FilePath {
    fn deserialize<From: Deserializer<'de>>(from: From) -> Result<Self, From::Error> {
        let path = Path::deserialize(from)?;
        let mounts = path.mounts.into_iter().map(|mount| {
            Ok(MountStep {
                source: segments_of(mount.source)?,
                provider_id: mount.provider_id,
            })
        });
        let mounts = mounts.collect::<Result<_, String>>();
        Ok(Self(VfsPath {
            root_id: path.root_id,
            mounts: mounts.map_err(From::Error::custom)?,
            segments: segments_of(path.segments).map_err(From::Error::custom)?,
        }))
    }
}
