//! The owner's switch at a plugin: whether it may change files without the preview (ADR-0061, 4).

use std::sync::Arc;

use fdash_domain::{DomainError, DomainErrorCode};

use super::catalog::CatalogEntry;
use super::manager::{PluginManager, about, not_installed_yet};
use super::state_records::enabled_record;
use super::{PluginChanges, PluginView};
use crate::ports::PluginStateRecord;

impl PluginManager {
    /// Stored first: when that fails, nothing changes and the caller hears of it.
    pub(super) async fn switch_changes(
        &self,
        id: &str,
        changes: PluginChanges,
    ) -> Result<Arc<PluginView>, DomainError> {
        let _turn = self.changing.lock().await;
        let CatalogEntry { view, staged, .. } = self.entry(id)?;
        if staged {
            return Err(not_installed_yet(id));
        }
        if view.permissions.changes != PluginChanges::Direct {
            let message =
                format!("Every plan of plugin '{id}' is previewed; it asks for nothing else");
            return Err(about(DomainErrorCode::Conflict, message, id));
        }
        let previews_all = changes == PluginChanges::Preview;
        if previews_all == view.previews_all {
            return Ok(view);
        }
        let known = self.records.of(id);
        let record = PluginStateRecord {
            previews_all,
            ..known.unwrap_or_else(|| enabled_record(&view.plugin))
        };
        self.records.put(record).await?;
        let view = self.show(PluginView {
            previews_all,
            ..PluginView::clone(&view)
        });
        let fields = [
            ("pluginId", id.into()),
            ("changes", changes.as_str().into()),
        ];
        self.deps
            .logger
            .info("What a plugin may change without a preview changed", fields);
        Ok(view)
    }
}
