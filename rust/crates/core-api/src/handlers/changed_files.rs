//! Changed files that are kept until they are saved (ADR-0061).

use fdash_application::use_cases::{MoreSteps, NewChanges, SaveRequest};
use fdash_contracts::{
    AddChangedStepsRequest, ChangedFileContentDto, ChangedFiles, ChangedStepsAdded,
    ClaimChangedFileRequest, DiscardChangedFileQuery, IdParams, KeepChangedFileRequest,
    SaveChangedFileRequest,
};
use fdash_domain::{ChangedFileId, DomainError};

use super::Handled;
use crate::dispatch::{Context, Input, Reply};
use crate::mapping::{changed_file_to_dto, save_outcome_to_dto, step_to_dto, steps_from_dto};
use crate::wire::{from_path_dto, sha256_from_text, text_encoding_from_dto};

pub(super) async fn list(api: &Context, input: Input) -> Handled {
    let list = &api.use_cases.list_changed_files;
    let kept = list.execute(input.caller()?).await?;
    let in_use = kept.in_use.iter().map(|id| id.as_str().into());
    Ok(Reply::new(ChangedFiles {
        items: kept.files.iter().map(changed_file_to_dto).collect(),
        in_use: in_use.collect(),
    }))
}

pub(super) async fn keep(api: &Context, mut input: Input) -> Handled {
    let request: KeepChangedFileRequest = input.body()?;
    let original = sha256_from_text(&request.original)?;
    let replaces = request.replaces.map(|replaces| {
        let id = ChangedFileId::parse(&replaces.id)?;
        Ok::<_, DomainError>((id, replaces.claim))
    });
    let new = NewChanges {
        path: from_path_dto(&request.path)?,
        plugin_id: request.plugin,
        view: request.view,
        original,
        encoding: request.encoding.map(text_encoding_from_dto),
        steps: steps_from_dto(request.steps)?,
        replaces: replaces.transpose()?,
    };
    let keep = &api.use_cases.keep_changed_file;
    let kept = keep.execute(input.caller()?, new).await?;
    Ok(Reply::new(changed_file_to_dto(&kept)))
}

pub(super) async fn get(api: &Context, mut input: Input) -> Handled {
    let id = id_of(&mut input)?;
    let get = &api.use_cases.get_changed_file;
    let content = get.execute(input.caller()?, &id).await?;
    Ok(Reply::new(ChangedFileContentDto {
        file: changed_file_to_dto(&content.file),
        steps: content.steps.iter().map(step_to_dto).collect(),
    }))
}

pub(super) async fn claim(api: &Context, mut input: Input) -> Handled {
    let id = id_of(&mut input)?;
    let ClaimChangedFileRequest { view } = input.body()?;
    let claim = &api.use_cases.claim_changed_file;
    let claimed = claim.execute(input.caller()?, &id, view).await?;
    Ok(Reply::new(changed_file_to_dto(&claimed)))
}

pub(super) async fn add_steps(api: &Context, mut input: Input) -> Handled {
    let id = id_of(&mut input)?;
    let request: AddChangedStepsRequest = input.body()?;
    let more = MoreSteps {
        claim: request.claim,
        steps: steps_from_dto(request.steps)?,
    };
    let add = &api.use_cases.add_changed_steps;
    let last_step = add.execute(input.caller()?, &id, more).await?;
    Ok(Reply::new(ChangedStepsAdded { last_step }))
}

pub(super) async fn save(api: &Context, mut input: Input) -> Handled {
    let id = id_of(&mut input)?;
    let request: SaveChangedFileRequest = input.body()?;
    let request = SaveRequest {
        claim: request.claim,
        up_to: request.last_step,
        plugin_id: request.plugin,
        is_direct: request.directly,
        shown: request.sha256.map(|it| sha256_from_text(&it)).transpose()?,
    };
    let save = &api.use_cases.save_changed_file;
    let outcome = save.execute(input.caller()?, &id, request).await?;
    Ok(Reply::new(save_outcome_to_dto(outcome)))
}

pub(super) async fn discard(api: &Context, mut input: Input) -> Handled {
    let id = id_of(&mut input)?;
    let DiscardChangedFileQuery { claim, last_step } = input.query()?;
    // Its digits are checked, and all of them fit.
    let last_step = last_step.and_then(|digits| digits.parse().ok());
    let discard = &api.use_cases.discard_changed_file;
    let discarded = discard.execute(input.caller()?, &id, claim.as_deref(), last_step);
    discarded.await?;
    Ok(Reply::empty())
}

fn id_of(input: &mut Input) -> Result<ChangedFileId, DomainError> {
    let id = input.params::<IdParams>()?.id;
    ChangedFileId::parse(&id)
}

#[cfg(test)]
mod tests {
    use fdash_application::changed_files::{
        CHANGED_STEP_EXTRA_BYTES, MAX_CHANGED_FILE_BYTES, MAX_CHANGED_STEPS_BYTES,
        MAX_CHANGED_TEXT_BYTES,
    };

    #[test]
    fn the_core_and_the_contracts_have_the_same_limits() {
        let core = [
            MAX_CHANGED_FILE_BYTES,
            MAX_CHANGED_TEXT_BYTES,
            MAX_CHANGED_STEPS_BYTES,
            CHANGED_STEP_EXTRA_BYTES,
        ];
        let contracts = [
            fdash_contracts::CHANGED_FILE_MAX_BYTES,
            fdash_contracts::CHANGED_TEXT_MAX_BYTES,
            fdash_contracts::CHANGED_STEPS_MAX_BYTES,
            fdash_contracts::CHANGED_STEP_EXTRA_BYTES,
        ];
        assert_eq!(core, contracts);
    }
}
