//! The model a new session starts with in a project that used one before: that model, else
//! another of the same account. A project never moves to another account by itself.

use opencode_kit::model::{Model, ModelRef};

use crate::Pickers;
use crate::presets::state::model_account_str;

impl Pickers {
    /// Whether `project` has a model of its own to start with.
    pub fn has_project_model(&self, project: &str) -> bool {
        self.project_models.contains_key(project)
    }

    /// Sets the model `project` last used.
    pub fn set_project_model(&mut self, project: &str, model: ModelRef) {
        self.project_models.insert(project.to_owned(), model);
    }

    /// [`Self::fallback_model_ref`] for a session in `project`: the model it last used, then the
    /// configured, a recent or the first model of the same account. With none of them listed the
    /// saved model stays, which shows as unavailable.
    pub fn project_model_ref(&self, project: &str) -> Option<(&str, &str, &str)> {
        let Some(saved) = self.project_models.get(project) else { return self.fallback_model_ref() };
        let own = (saved.provider.as_str(), saved.id.as_str(), "");
        let models = &self.catalog.models;
        if models.find_ref(&saved.provider, &saved.id).is_some() {
            return Some(own);
        }
        let account = Model::new(&saved.provider, &saved.id, "", "");
        let account = crate::groups::provider_account(self, account.account_id());
        let same = |m: &&Model| !m.is_speed() && model_account_str(self, m) == account;
        let configured = self
            .catalog
            .configured
            .as_ref()
            .and_then(|c| models.find_ref(&c.provider, &c.id).filter(same).map(|m| (m, c.variant.as_str())));
        let found = configured
            .or_else(|| self.prefs.recent.iter().find_map(|k| models.find_key(self.standard_key_ref(k)).filter(same)).map(|m| (m, "")))
            .or_else(|| models.iter().filter(same).find(|m| self.visible(m)).map(|m| (m, "")));
        let Some((m, variant)) = found else { return Some(own) };
        let (provider, id) = self.remembered_speed_parts(m.provider(), m.id());
        Some((provider, id, variant))
    }

    /// Owned [`Self::project_model_ref`].
    pub fn project_model(&self, project: &str) -> Option<ModelRef> {
        self.project_model_ref(project).map(|(provider, id, variant)| ModelRef {
            id: id.to_owned(),
            provider: provider.to_owned(),
            variant: variant.to_owned(),
        })
    }
}
