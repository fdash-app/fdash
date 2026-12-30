//! Begins to keep the changes of a file.

use fdash_domain::{ChangedFileId, DomainError, DomainErrorCode, UserIdentity, VfsPath};
use fdash_encodings::TextEncoding;
use fdash_file_changes::sha256;

use super::UseCaseDeps;
use super::add_changed_steps::add_steps;
use crate::ChangedFileEnd;
use crate::changed_files::{
    MAX_CHANGED_FILE_BYTES, MAX_CHANGED_TEXT_BYTES, bytes_of, conflict, hex_of, is_missing,
    too_large, with_steps,
};
use crate::ports::{AccessAction, ChangedFile, ChangedFileClaim, KeptOriginal, KeptStep, KeptText};

/// The first changes of a file.
#[derive(Debug, Clone)]
pub struct NewChanges {
    pub path: VfsPath,
    pub plugin_id: String,
    pub view: String,
    /// The digest of the file as the view has it, which the steps begin from.
    pub original: [u8; 32],
    /// That of the original; `None`: an editor of bytes.
    pub encoding: Option<TextEncoding>,
    /// One at least. The first one follows the number that the original stands for.
    pub steps: Vec<KeptStep>,
    /// The record in whose place this one comes, and its claim.
    pub replaces: Option<(ChangedFileId, String)>,
}

/// The file on the disk that is to be kept.
struct Opened {
    path: VfsPath,
    bytes: Vec<u8>,
}

use_case! {
    /// Begins to keep a file with its first steps, when the file is still the one that the view has. The original is read once and a
    /// copy of it stays, so the text can be made again whatever happens to the file. The same request once more answers what is kept.
    KeepChangedFile
}

impl KeepChangedFile {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        new: NewChanges,
    ) -> Result<ChangedFile, DomainError> {
        let deps = &self.deps;
        deps.check_changed_files(identity, AccessAction::Write)
            .await?;
        deps.check_path(identity, AccessAction::Read, &new.path)
            .await?;
        deps.check_reads_for(identity, &new.plugin_id).await?;
        let number = new
            .steps
            .first()
            .and_then(|first| first.step.number.checked_sub(1));
        let base = number.ok_or_else(|| {
            let message = "The first step of a file is needed, with a number from 1 on";
            DomainError::new(DomainErrorCode::ValidationError, message)
        })?;
        // One that a save made longer than an editor opens stays an original, also of the text that takes the place of its changes.
        let most = if base == 0 && new.replaces.is_none() {
            MAX_CHANGED_FILE_BYTES
        } else {
            MAX_CHANGED_TEXT_BYTES
        };
        let mut opened = self.open(identity, &new.path, most).await;
        let path = opened.as_ref().map_or(&new.path, |opened| &opened.path);
        if let Some(known) = self.kept_before(identity, path, &new, base).await? {
            return Ok(known);
        }
        let files = &deps.changed_files;
        let _lock = match &new.replaces {
            Some((id, _)) => Some(files.lock(id).await),
            None => None,
        };
        let replaced = self.replaced(identity, &new).await?;
        if new.replaces.is_some() {
            // A save may have written the file until now.
            opened = self.open(identity, &new.path, most).await;
        }
        let (path, original) = self.original(opened, &new, replaced.as_ref()).await?;
        if replaced.as_ref().is_some_and(|it| it.path != path) {
            let message = "Changes can only take the place of others of the same file";
            return Err(DomainError::new(DomainErrorCode::ValidationError, message));
        }
        let now = deps.clock.now();
        let size = u64::try_from(original.len()).unwrap_or(u64::MAX);
        let file = ChangedFile {
            id: ChangedFileId::parse(&deps.ids.next())?,
            owner_id: identity.id.clone(),
            path: path.clone(),
            plugin_id: new.plugin_id.clone(),
            encoding: new.encoding,
            original: KeptOriginal {
                sha256: new.original,
                size,
                step: base,
            },
            last_step: base,
            size,
            steps_bytes: 0,
            claim: ChangedFileClaim {
                id: deps.ids.next(),
                view: new.view.clone(),
            },
            started_at: replaced.as_ref().map_or(now, |file| file.started_at),
            changed_at: now,
            used_at: now,
            saving: None,
            tried: None,
        };
        let file = with_steps(file, &new.steps, now)?;
        let text = KeptText {
            original,
            steps: new.steps.clone(),
        };
        let place = replaced.as_ref().map(|file| &file.id);
        if !files.store().create(&file, &text, place).await? {
            // Another request was faster, maybe this one sent twice.
            let known = self.kept_before(identity, &path, &new, base).await?;
            return known.ok_or_else(|| conflict("alreadyChanged", ALREADY_CHANGED, []));
        }
        if let Some(replaced) = replaced {
            files.publish_end(replaced, ChangedFileEnd::Replaced);
        }
        files.publish(file.clone());
        Ok(file)
    }

    async fn open(
        &self,
        identity: &UserIdentity,
        path: &VfsPath,
        most: u64,
    ) -> Result<Opened, DomainError> {
        let file = self.deps.readable_file(identity, path).await?;
        let path = file.entry.path;
        let bytes = if file.size > most {
            None
        } else {
            bytes_of(&*file.provider, &path, most).await?
        };
        let Some((bytes, _)) = bytes else {
            let message = format!("Changes are kept of files with at most {most} bytes");
            return Err(too_large(&message));
        };
        Ok(Opened { path, bytes })
    }

    /// What is kept of this path already: the answer when it is what this very view began, else a conflict.
    async fn kept_before(
        &self,
        identity: &UserIdentity,
        path: &VfsPath,
        new: &NewChanges,
        base: u64,
    ) -> Result<Option<ChangedFile>, DomainError> {
        let files = &self.deps.changed_files;
        let replaced = new.replaces.as_ref().map(|(id, _)| id);
        let known = files.store().at_path(&identity.id, path).await?;
        let Some(known) = known.filter(|known| Some(&known.id) != replaced) else {
            return Ok(None);
        };
        let _lock = files.lock(&known.id).await;
        let known = match files.owned(&identity.id, &known.id).await {
            Err(error) if is_missing(&error) => return Ok(None),
            known => known?,
        };
        let begun = (known.original.sha256, known.original.step, known.encoding);
        if known.claim.view != new.view || begun != (new.original, base, new.encoding) {
            let id = [("id", known.id.as_str().into())];
            return Err(conflict("alreadyChanged", ALREADY_CHANGED, id));
        }
        let now = self.deps.clock.now();
        let steps = new.steps.clone();
        let kept = add_steps(files, known, steps, now).await?;
        Ok(Some(kept))
    }

    /// The record that goes for this one; `None` when there is none any more, which is what the view wants.
    async fn replaced(
        &self,
        identity: &UserIdentity,
        new: &NewChanges,
    ) -> Result<Option<ChangedFile>, DomainError> {
        let Some((id, claim)) = &new.replaces else {
            return Ok(None);
        };
        let deps: &UseCaseDeps = &self.deps;
        let files = &deps.changed_files;
        let replaced = match files.claimed(&identity.id, id, claim).await {
            Err(error) if is_missing(&error) => return Ok(None),
            replaced => replaced?,
        };
        let Some(replaced) = files.settled(replaced).await? else {
            return Ok(None);
        };
        deps.end_pending_plan(&replaced).await?;
        Ok(Some(replaced))
    }

    /// The bytes that the steps begin from: the file as it is now, or what the replaced record began from.
    async fn original(
        &self,
        opened: Result<Opened, DomainError>,
        new: &NewChanges,
        replaced: Option<&ChangedFile>,
    ) -> Result<(VfsPath, Vec<u8>), DomainError> {
        let found = opened.map(|opened| (sha256(&opened.bytes), opened));
        if let Ok((digest, opened)) = &found
            && *digest == new.original
        {
            return Ok((opened.path.clone(), opened.bytes.clone()));
        }
        if let Some(replaced) = replaced
            && replaced.original.sha256 == new.original
            && let Some(text) = self.deps.changed_files.store().text(&replaced.id).await?
        {
            return Ok((replaced.path.clone(), text.original));
        }
        let (digest, _) = found?;
        let message = "The file is not the one that was opened any more";
        let digest = [("sha256", hex_of(&digest).into())];
        Err(conflict("changed", message, digest))
    }
}

const ALREADY_CHANGED: &str = "There are unsaved changes of this file already";

#[cfg(test)]
mod tests {
    use fdash_domain::{ChangedFileId, UserIdentity};
    use fdash_encodings::TextEncoding;
    use fdash_file_changes::{Step, StepKind, sha256};
    use futures_util::future::join;

    use super::NewChanges;
    use crate::plugins::PluginPages;
    use crate::testing::{FixedAccessPolicy, TestCore, others_go_on, test_path};
    use crate::use_cases::UseCases;

    #[test]
    fn a_replacement_begins_from_the_file_as_it_is_when_its_turn_comes() {
        let core = TestCore::new(FixedAccessPolicy::allow());
        core.media.edit_file("/docs/a.txt", "abc");
        core.plugins.pages.lock().unwrap().push(PluginPages {
            plugin_id: "editor".to_owned(),
            version: "1.0.0".to_owned(),
            location: "editor".to_owned(),
            folders: Vec::new(),
            reads_files: true,
        });
        let deps = core.deps();
        let files = deps.changed_files.clone();
        let use_cases = UseCases::new(deps);
        let owner = UserIdentity::owner();
        let step = Step {
            number: 1,
            at: 0,
            went: 0,
            came: b"x".to_vec(),
            kind: StepKind::Typed,
            group: 1,
        };
        let new = |original: &str, replaces| NewChanges {
            path: test_path("/media/docs/a.txt"),
            plugin_id: "editor".to_owned(),
            view: "tab".to_owned(),
            original: sha256(original.as_bytes()),
            encoding: Some(TextEncoding::Utf8),
            steps: vec![step.clone().into()],
            replaces,
        };
        let keep = &use_cases.keep_changed_file;
        let file = core.run(keep.execute(&owner, new("abc", None))).unwrap();
        core.media.edit_file("/docs/a.txt", "theirs");
        let id: ChangedFileId = file.id.clone();
        let change_again = async {
            let _lock = files.lock(&id).await;
            others_go_on().await;
            core.media.edit_file("/docs/a.txt", "newer");
        };
        let replaces = Some((file.id.clone(), file.claim.id.clone()));
        let keep = keep.execute(&owner, new("theirs", replaces));
        let ((), kept) = core.run(join(change_again, keep));
        assert!(kept.is_err(), "{kept:?}");
        assert!(core.run(files.store().find(&id)).unwrap().is_some());
    }
}
