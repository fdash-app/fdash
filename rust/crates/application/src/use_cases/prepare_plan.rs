//! Makes a plan of what the user asked for and keeps it for the preview.

use fdash_domain::{
    ConflictPolicy, DomainError, EntryName, Plan, PlanId, TransferKind, TransferPlanInput,
    UserIdentity, VfsPath, build_create_folder_plan, build_create_folders_plan, build_delete_plan,
    build_rename_plan, build_transfer_plan,
};

use crate::ports::StoredPlan;

/// What the user asked for; each kind becomes a plan through the domain's plan builder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanRequest {
    Transfer {
        kind: TransferKind,
        sources: Vec<VfsPath>,
        target_dir: VfsPath,
        conflict_policy: ConflictPolicy,
        /// A copy into the folder of its source makes `name - Copy` there; refused without (a paste
        /// asks for it, the copy dialog does not).
        copies_beside_sources: bool,
    },
    CreateFolder {
        parent: VfsPath,
        name: EntryName,
    },
    /// A folder tree below `parent` in one job (folders dropped from the computer).
    CreateFolders {
        parent: VfsPath,
        folders: Vec<Vec<EntryName>>,
    },
    Rename {
        path: VfsPath,
        new_name: EntryName,
    },
    Delete {
        paths: Vec<VfsPath>,
    },
}

use_case! {
    /// Builds a plan for a core action (brief 5.3), checks access, validates it, checks that its
    /// paths exist, and keeps it as a pending plan for preview and submission. Nothing changes on
    /// disk.
    PreparePlan
}

impl PreparePlan {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        request: PlanRequest,
    ) -> Result<StoredPlan, DomainError> {
        let id = PlanId::parse(&self.deps.ids.next())?;
        let beside = match &request {
            PlanRequest::Transfer {
                target_dir,
                copies_beside_sources: true,
                ..
            } => Some(target_dir.clone()),
            _ => None,
        };
        let mut plan = build(id, request)?;
        if let Some(target_dir) = beside {
            plan = self
                .deps
                .copy_beside_sources(identity, &target_dir, plan)
                .await?;
        }
        let plan = self.deps.checked_plan(identity, plan).await?;
        Ok(self.deps.plans.put(plan, &identity.id).await)
    }
}

fn build(id: PlanId, request: PlanRequest) -> Result<Plan, DomainError> {
    match request {
        PlanRequest::Transfer {
            kind,
            sources,
            target_dir,
            conflict_policy,
            copies_beside_sources: _,
        } => build_transfer_plan(TransferPlanInput {
            id,
            kind,
            sources: &sources,
            target_dir: &target_dir,
            conflict_policy,
        }),
        PlanRequest::CreateFolder { parent, name } => {
            Ok(build_create_folder_plan(id, &parent, &name))
        }
        PlanRequest::CreateFolders { parent, folders } => {
            build_create_folders_plan(id, &parent, &folders)
        }
        PlanRequest::Rename { path, new_name } => build_rename_plan(id, &path, new_name),
        PlanRequest::Delete { paths } => build_delete_plan(id, &paths),
    }
}
