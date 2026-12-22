//! The model each project last used, across a relaunch: its new sessions start with it, so a
//! project stays on the account it is used with. A project's worktrees share its entry, and a
//! folder outside a project has its own. Like [`super::saved`], one small app-wide row that
//! drops the entries written longest ago.

use opencode_kit::model::ModelRef;
use serde_json::{Value, json};

use super::{PickerHost, Route};
use crate::App;

const GLOBAL: &str = "opencode.global.dat";
const KEY: &str = "rune.project-model";
const LIMIT: usize = 128;

impl App {
    /// What the open session or draft's model is kept under: its project's id, else its folder.
    pub(super) fn picker_project_scope(&self) -> &str {
        let session = match rune::Tracked::untracked(&self.route) {
            Route::Session { id, .. } => self.session_untracked(id),
            _ => None,
        };
        let (project, dir) = match session {
            Some(s) => (self.project_for_session(s), s.directory.as_str()),
            None => (self.draft_project(), self.draft_dir()),
        };
        project.map(|p| p.id.as_str()).filter(|id| !id.is_empty() && *id != "global").unwrap_or(dir)
    }
}

/// At launch: what each project last used.
pub(crate) fn restore(s: &mut App) {
    let Some(Value::Object(saved)) = crate::storage::json(GLOBAL, KEY) else { return };
    for (project, entry) in saved {
        let text = |key: &str| entry[key].as_str().unwrap_or_default().to_owned();
        let model = ModelRef { id: text("id"), provider: text("providerID"), variant: String::new() };
        if !model.id.is_empty() && !model.provider.is_empty() {
            s.composer_ext.pickers.set_project_model(&project, model);
        }
    }
}

/// The open session or draft's model was picked: its project starts with it from now on.
pub(crate) fn save(s: &mut App) {
    let project = s.picker_project_scope().to_owned();
    // A subagent's model is its own, not what the project's sessions run with.
    if project.is_empty() || s.picker_subagent().is_some() {
        return;
    }
    let model = s.selection().model;
    if model.id.is_empty() {
        return;
    }
    if s.persists() {
        let entry = json!({ "providerID": model.provider, "id": model.id, "at": *s.now_ms });
        let project = project.clone();
        crate::storage::update(GLOBAL, KEY, move |saved| {
            saved.insert(project, entry);
            while saved.len() > LIMIT {
                let Some(oldest) = saved.iter().min_by_key(|(_, e)| e["at"].as_i64().unwrap_or(0)).map(|(k, _)| k.clone()) else { break };
                saved.remove(&oldest);
            }
        });
    }
    s.composer_ext.pickers.set_project_model(&project, model);
}

/// A prompt goes out: a project with no model yet keeps the one it was first used with, so a pick
/// made in another project does not move it.
pub(crate) fn save_first(s: &mut App) {
    if !s.composer_ext.pickers.has_project_model(s.picker_project_scope()) {
        save(s);
    }
}
