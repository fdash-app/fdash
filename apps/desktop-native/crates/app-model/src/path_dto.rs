//! Paths and names between their wire form and the domain (ADR-0004).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fdash_contracts::{MountDto, PathSegmentBytes, PathSegmentDto, VfsPathDto};
use fdash_domain::{DomainError, EntryName, MountSpec, ProviderId, RootId, VfsPath};

pub fn to_dto(path: &VfsPath) -> VfsPathDto {
    let mount = path.mount().map(|mount| MountDto {
        source: Box::new(to_dto(&mount.source)),
        provider_id: mount.provider_id.to_string(),
    });
    VfsPathDto {
        root_id: path.root_id().to_string(),
        mount: mount.map(Box::new),
        segments: path.segments().iter().map(name_to_dto).collect(),
    }
}

pub fn from_dto(dto: &VfsPathDto) -> Result<VfsPath, DomainError> {
    let root_id = RootId::parse(&dto.root_id)?;
    let root = match &dto.mount {
        None => VfsPath::root(root_id),
        Some(mount) => VfsPath::mount_root(MountSpec {
            source: from_dto(&mount.source)?,
            provider_id: ProviderId::parse(&mount.provider_id)?,
        })?,
    };
    let names = dto.segments.iter().map(name_from_dto);
    Ok(root.with_segments(names.collect::<Result<Vec<_>, _>>()?))
}

pub fn name_to_dto(name: &EntryName) -> PathSegmentDto {
    match name.as_str() {
        Some(text) => PathSegmentDto::Text(text.into()),
        None => PathSegmentDto::Bytes(PathSegmentBytes {
            bytes: STANDARD.encode(name.as_bytes()),
        }),
    }
}

pub fn name_from_dto(name: &PathSegmentDto) -> Result<EntryName, DomainError> {
    match name {
        PathSegmentDto::Text(text) => EntryName::from_text(text),
        // Bytes that are no base64 become an empty name, which the domain refuses.
        PathSegmentDto::Bytes(name) => {
            EntryName::from_bytes(&STANDARD.decode(&name.bytes).unwrap_or_default())
        }
    }
}
