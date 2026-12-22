//! The model list's account groups: which are folded, shared by the preset menu, the model dialog
//! and the narrow drawer. A project mostly stays on one account, so only the group of the account
//! in use starts open, and Favorites and Recent list that account's models alone: nothing near
//! the top of the list switches accounts.

use std::collections::HashSet;

use opencode_kit::model::{CLAUDE_AGENT, Model, ModelRef};
use opencode_ui::palette::Pal;
use rune::{Color, El, icon, row, text};
use rune_theme_opencode::icons as ic;

use crate::presets::account_of_str;
use crate::presets::state::{listed_models, model_account_str};
use crate::{FAVORITES, FREE, Item, Pickers, RECENT};

/// What starts a group header's place in the highlight, among the models' `provider:id` keys.
const FOLD: &str = "fold:";

/// Which groups are open while the list is. Cleared when it closes.
#[derive(Debug, Default)]
pub struct Folds {
    /// The account in use when the list opened. A pick can leave the preset menu open, and the
    /// rows must not move under the pointer, so it stays until the list opens again.
    home: String,
    /// Groups the person opened or folded since.
    toggled: HashSet<String>,
}

impl Folds {
    pub(crate) fn start(&mut self, home: String) {
        self.home = home;
        self.toggled.clear();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_clear(&self) -> bool {
        self.home.is_empty() && self.toggled.is_empty() && self.toggled.capacity() == 0
    }

    pub(crate) fn home(&self) -> &str {
        &self.home
    }

    pub(crate) fn is_open(&self, account: &str, group: &str) -> bool {
        (account == self.home) != self.toggled.contains(group)
    }

    pub(crate) fn toggle(&mut self, group: &str) {
        if !self.toggled.remove(group) {
            self.toggled.insert(group.to_owned());
        }
    }

    pub(crate) fn estimated_bytes(&self) -> usize {
        self.toggled.iter().map(String::capacity).fold(
            self.home.capacity().saturating_add(self.toggled.capacity().saturating_mul(size_of::<String>() + 1)),
            usize::saturating_add,
        )
    }
}

/// The account whose group starts open: the one `model` runs on, else the first listed.
pub(crate) fn home_of(pk: &Pickers, model: &ModelRef) -> String {
    let std_key = pk.standard_key(&model.key());
    if let Some(m) = pk.catalog.models.find_key(&std_key) {
        return model_account_str(pk, m).to_owned();
    }
    let listed = listed_models(pk);
    // Its model may be gone while its account still lists others, or the models not here yet.
    if !model.provider.is_empty() && (listed.is_empty() || listed.iter().any(|m| m.provider() == model.provider)) {
        let own = Model::new(&model.provider, &model.id, "", "");
        return provider_account(pk, own.account_id()).to_owned();
    }
    listed.into_iter().min_by(|a, b| crate::host::cmp_provider_rank(a, b)).map(|m| model_account_str(pk, m).to_owned()).unwrap_or_default()
}

/// What a group of `m`'s account says. A Claude account is named within its provider.
pub(crate) fn heading(m: &Model) -> String {
    if m.provider() == CLAUDE_AGENT { opencode_ui::claude_accounts::heading(&m.group) } else { m.group.to_string() }
}

/// The provider whose mark stands for `group`.
pub(crate) fn mark_id(group: &str) -> &str {
    match group {
        FREE => "opencode",
        group => group.split_once(":@").map_or(group, |(provider, _)| provider),
    }
}

/// The account of a provider's own login, or of a group already named for its account.
pub(crate) fn provider_account<'a>(pk: &Pickers, provider: &'a str) -> &'a str {
    account_of_str(provider, pk.catalog.provider_integrations.get(provider).map(String::as_str), false)
}

fn searching(pk: &Pickers) -> bool {
    !pk.search.text.trim().is_empty()
}

/// Whether the dialog's or drawer's group `group` can fold: a search shows what it finds in every
/// account, and Favorites and Recent always show.
pub(crate) fn foldable(pk: &Pickers, group: &str) -> bool {
    !searching(pk) && group != FAVORITES && group != RECENT
}

pub(crate) fn group_open(pk: &Pickers, group: &str) -> bool {
    if !foldable(pk, group) {
        return true;
    }
    let account = if group == FREE { "free" } else { provider_account(pk, group) };
    pk.folds.is_open(account, group)
}

pub(crate) fn fold_key(group: &str) -> String {
    [FOLD, group].concat()
}

/// The group whose header `key` highlights.
pub(crate) fn folded_group(key: &str) -> Option<&str> {
    key.strip_prefix(FOLD)
}

/// Where the arrows stop in the dialog: each foldable group's header, then its rows while open.
pub(crate) fn stops(pk: &Pickers, items: &[Item]) -> Vec<String> {
    let mut out = Vec::with_capacity(items.len());
    let (mut group, mut open) = ("", true);
    for item in items {
        if item.group != group {
            group = &item.group;
            open = group_open(pk, group);
            if foldable(pk, group) {
                out.push(fold_key(group));
            }
        }
        if open {
            out.push(item.key.clone());
        }
    }
    out
}

/// A group's name and chevron, which fold it on a press. The search keeps the focus, so the
/// arrows light it (`lit`) and Enter presses it.
#[inline(never)]
pub(crate) fn header(p: &Pal, group: &str, label: &str, font: rune::TextStyle, ink: Color, open: bool, lit: bool) -> El {
    let chevron = opencode_ui::style::turn_icon(
        icon(&ic::CHEVRON_DOWN, 14.0).color(p.icon_muted),
        if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 },
    )
    .mirror_in_rtl()
    .a11y_hidden();
    row()
        .key(fold_key(group))
        .role("button")
        .label(label.to_owned())
        .expanded(open)
        .tab_index(-1)
        .preserve_focus_on_press(true)
        .shrink()
        .min_w(0.0)
        .px(4.0)
        .ml(-4.0)
        .gap(2.0)
        .center_y()
        .radius(4.0)
        .fill(if lit { p.pressed } else { Color::TRANSPARENT })
        .hover(p.hover)
        .press(p.pressed)
        .child(text(label.to_owned()).font(font).color(ink).shrink().min_w(0.0).truncate_fade().help_when_truncated(label).help_above())
        .child(chevron)
}
