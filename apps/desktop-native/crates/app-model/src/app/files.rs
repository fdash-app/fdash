//! Copy, move, delete, rename and new folder: each opens its dialog, whose answer becomes a plan of the core.

use fdash_contracts::TransferPlanRequestKind;
use fdash_domain::{VfsPath, encode_segment};

use super::App;
use crate::dialog::{CANCEL, CONFIRM, Choice, Dialog, DialogPart, Field, Purpose, Tone};
use crate::place::place_text;
use crate::workspace::Side;

/// The names a question lists before it only counts.
const LISTED_NAMES: usize = 5;

/// The choices of the copy dialog, by their names in the contract.
const POLICIES: [&str; 5] = ["ask", "overwrite", "overwriteIfNewer", "skip", "rename"];

impl App {
    fn file_dialog(&self, action: &str, tone: Tone, purpose: Purpose) -> Dialog {
        let title = self.texts.get(&format!("fileActions.{action}.title"));
        let confirm = self.texts.get(&format!("fileActions.{action}.confirm"));
        Dialog::new(title, purpose)
            .button(CANCEL, self.texts.get("fileActions.cancel"), Tone::Plain)
            .button(CONFIRM, confirm, tone)
    }

    pub(super) fn ask_transfer(&mut self, kind: TransferPlanRequestKind) {
        let side = self.workspace.active;
        let sources = self.chosen_paths(side);
        let target = self.workspace.panel(side.other()).active().place();
        self.ask_transfer_of(kind, sources, target.as_ref());
    }

    fn ask_transfer_of(
        &mut self,
        kind: TransferPlanRequestKind,
        sources: Vec<VfsPath>,
        target: Option<&VfsPath>,
    ) {
        if sources.is_empty() {
            return;
        }
        let question = format!("fileActions.{}.question", kind.as_str());
        let lines = vec![self.texts.plural(&question, sources.len() as u64, &[])];
        let options = POLICIES.map(|policy| {
            (
                policy.to_owned(),
                self.texts.get(&format!("fileActions.policies.{policy}")),
            )
        });
        let items = self.listed_items(&sources);
        let purpose = Purpose::Transfer { kind, sources };
        let dialog = Dialog {
            lines,
            items,
            field: Some(Field {
                label: self.texts.get("fileActions.target"),
                text: target.map(ToString::to_string).unwrap_or_default(),
            }),
            choice: Some(Choice {
                label: self.texts.get("fileActions.policy"),
                options: options.into(),
                chosen: 0,
            }),
            ..self.file_dialog(kind.as_str(), Tone::Primary, purpose)
        };
        // The target is most often right, so Enter or a click on the button is the next step.
        let confirm = DialogPart::Button(dialog.default_button());
        self.dialog = Some(Dialog {
            focus: confirm,
            ..dialog
        });
    }

    /// The names of what an action is about, the first ones when there are many.
    fn listed_items(&self, paths: &[VfsPath]) -> Vec<String> {
        let names = paths.iter().filter_map(VfsPath::name).take(LISTED_NAMES);
        let mut names: Vec<_> = names.map(ToString::to_string).collect();
        let more = paths.len().saturating_sub(LISTED_NAMES);
        if more > 0 {
            names.push(self.texts.plural("fileActions.more", more as u64, &[]));
        }
        names
    }

    pub(super) fn ask_delete(&mut self) {
        let paths = self.chosen_paths(self.workspace.active);
        if paths.is_empty() {
            return;
        }
        let question = "fileActions.delete.question";
        let dialog = Dialog {
            lines: vec![self.texts.plural(question, paths.len() as u64, &[])],
            items: self.listed_items(&paths),
            ..self.file_dialog("delete", Tone::Danger, Purpose::Delete { paths })
        };
        self.dialog = Some(dialog.focused());
    }

    pub(super) fn ask_new_folder(&mut self) {
        let Some(parent) = self.workspace.active_tab().place() else {
            return;
        };
        let label = self.texts.get("fileActions.name");
        let dialog = Dialog {
            field: Some(Field {
                label,
                text: String::new(),
            }),
            ..self.file_dialog("mkdir", Tone::Primary, Purpose::CreateFolder { parent })
        };
        self.dialog = Some(dialog.focused());
    }

    pub(super) fn ask_rename(&mut self) {
        let side = self.workspace.active;
        let path = self
            .cursor_row(side)
            .and_then(|row| self.path_of(side, row));
        let Some((path, name)) = path.and_then(|path| Some((path.clone(), path.name()?.clone())))
        else {
            return;
        };
        let shown = name.to_string();
        let dialog = Dialog {
            field: Some(Field {
                label: self
                    .texts
                    .fill("fileActions.rename.field", &[("name", &shown)]),
                text: name
                    .as_str()
                    .map_or_else(|| encode_segment(&name), str::to_owned),
            }),
            ..self.file_dialog("rename", Tone::Primary, Purpose::Rename { path })
        };
        self.dialog = Some(dialog.focused());
    }

    pub(super) fn dropped(&mut self, from: Side, to: Side, row: Option<usize>, is_move: bool) {
        let view = self.view(to);
        let folder = view.zip(row).is_some_and(|(view, row)| {
            view.rows()
                .kind_at(row)
                .is_some_and(crate::listing::RowKind::is_folder)
        });
        let target = match row.filter(|_| folder) {
            Some(row) => self.path_of(to, row),
            None => self.workspace.panel(to).active().place(),
        };
        let sources = self.chosen_paths(from);
        let is_same = sources.iter().any(|source| {
            source.parent() == target
                || target
                    .as_ref()
                    .is_some_and(|target| source.contains(target))
        });
        if target.is_none() || is_same {
            return;
        }
        let kind = if is_move {
            TransferPlanRequestKind::Move
        } else {
            TransferPlanRequestKind::Copy
        };
        self.ask_transfer_of(kind, sources, target.as_ref());
    }

    pub(super) fn copy_path(&mut self, side: Side) {
        let text = place_text(&self.workspace.panel(side).active().place());
        self.effects.push(super::Effect::CopyText(text));
        self.tell(self.texts.get("pathMenu.copied"), super::MessageTone::Info);
    }
}
