//! Claude Agent's steps: another account's name, and the check of its `claude` login.

use opencode_kit::integration::{Connection, Integration};
use opencode_ui::claude_accounts;
use opencode_ui::palette::{Pal, kit};
use rune::{El, Tx, col, icon, row, text};
use rune_kit::{ButtonVariant, TextInput};
use rune_theme_opencode::icons as ic;

use super::{auth, open_url, step_text};
use crate::catalog;
use crate::dialog::{ClaudeTrouble, Event, Step};
use crate::ui::{self, BODY};
use crate::ConnectHost;

/// The added account the step checks; none for the original login.
fn account(host: &dyn ConnectHost) -> Option<&str> {
    match &host.connect().dialog()?.dialog.provider.as_ref()?.step {
        Step::Claude { account, .. } => account.as_deref(),
        _ => None,
    }
}

/// The stored logins of the account the step checks, the newest first.
fn logins(host: &dyn ConnectHost) -> Vec<&Connection> {
    let account = account(host);
    let listed = catalog::dialog_integration_of(host, claude_accounts::PROVIDER).map(Integration::accounts).unwrap_or_default();
    listed.into_iter().filter(|a| a.account.as_deref() == account).collect()
}

/// Whether the account the step checks has a login problem, and whether its models show.
pub(crate) fn standing(host: &dyn ConnectHost) -> (bool, bool) {
    let account = account(host);
    let models = crate::connection_models(host, claude_accounts::PROVIDER);
    let models = models.iter().any(|m| opencode_kit::model::claude_account(m.provider(), m.id()) == account);
    (logins(host).first().is_some_and(|a| a.status.is_some()), models)
}

fn submit_name(host: &mut dyn ConnectHost, tx: &mut Tx) {
    let name = host.connect().dialog().map_or(String::new(), |o| o.entry.text.trim().to_owned());
    if name.is_empty() {
        return;
    }
    let integration = catalog::dialog_integration_of(host, claude_accounts::PROVIDER);
    let account = claude_accounts::id_for(&name, |id| integration.is_some_and(|i| i.connections.iter().any(|c| c.account.as_deref() == Some(id))));
    tx.instant();
    crate::connect_event(host, Event::ClaudeNamed { account, name }, tx);
}

pub(super) fn name<H: ConnectHost + 'static>(s: &H, p: &Pal) -> El {
    let Some(open) = s.connect().dialog() else { return col() };
    let label = opencode_i18n::t!("rune.claudeAccount.name.label");
    let empty = open.entry.text.trim().is_empty();
    let field = TextInput::new(&open.entry)
        .large()
        .spellcheck(false)
        .placeholder(opencode_i18n::t!("rune.claudeAccount.name.placeholder"))
        .label(label)
        .width(None)
        .selection_style(p.field_selection)
        .on_edit_opt(|s: &mut H| s.connect_mut().entry_mut())
        .on_submit(|s: &mut H, tx: &mut Tx| submit_name(s, tx))
        .build(&kit(p))
        .key("connect-entry");
    let next = opencode_ui::widgets::not_allowed(
        ui::button(opencode_i18n::t!("common.continue"), ButtonVariant::Submit)
            .disabled(empty)
            .on_press(|s: &mut H, tx: &mut Tx| submit_name(s, tx))
            .build(&kit(p))
            .key("connect-submit"),
        empty,
    );
    let form = auth::build_entry_form_layout(p, label.into(), field, None, None, next);
    col().key("claude-account-name").px(8.0).gap(20.0)
        .child(step_text(p, opencode_i18n::t!("rune.claudeAccount.name.description").into()))
        .child(form)
}

#[inline(never)]
fn claude_setup_info(s: &dyn ConnectHost, trouble: ClaudeTrouble) -> (Option<String>, bool, String) {
    let logins = logins(s);
    let problem = logins.first().and_then(|a| a.status.clone());
    let words = match trouble {
        ClaudeTrouble::Save(error) => Some(opencode_i18n::t!("provider.connect.status.failed", error = error)),
        trouble => problem.as_ref().map(|st| st.message.clone()).or_else(|| {
            (trouble == ClaudeTrouble::TimedOut).then(|| opencode_i18n::t!("provider.connect.claudeAgent.timeout").to_owned())
        }),
    };
    let again = !logins.is_empty();
    let url = problem.and_then(|st| st.url).unwrap_or_else(|| "https://code.claude.com/docs/en/setup".into());
    (words, again, url)
}

#[inline(never)]
fn build_claude_layout(p: &Pal, added: bool, words: Option<String>, cmd_field: El, actions: El) -> El {
    let about = if added {
        opencode_i18n::t!("rune.claudeAccount.description")
    } else {
        opencode_i18n::t!("provider.connect.claudeAgent.description")
    };
    let mut e = col().key("claude-agent-setup").px(8.0).gap(20.0).child(step_text(p, about.into()));
    if let Some(w) = words {
        e = e.child(
            row().gap(8.0)
                .child(icon(&ic::CIRCLE_BAN_SIGN, 14.0).color(p.danger).mt(3.0))
                .child(text(w).role("alert").font(BODY).color(p.text).wrap().grow(1.0).shrink()),
        );
    }
    e.child(cmd_field).child(actions)
}

pub(super) fn check<H: ConnectHost + 'static>(s: &H, p: &Pal, checking: bool, can_check: bool, trouble: ClaudeTrouble) -> El {
    let account = account(s);
    let (words, again, url) = claude_setup_info(s, trouble);
    let cmd_field = auth::copy_field::<H>(
        p, "claude-command", None, Some(opencode_i18n::t!("provider.connect.claudeAgent.signIn.command")), None, claude_accounts::login_command(account),
    );
    let install = ui::button(opencode_i18n::t!("provider.connect.claudeAgent.install"), ButtonVariant::Ghost)
        .on_press(move |s: &mut H, tx: &mut Tx| open_url(s, &url, tx))
        .build(&kit(p));
    let primary = if checking {
        auth::wait_button(p, opencode_i18n::t!("provider.connect.claudeAgent.checking")).key("claude-checking")
    } else {
        let submit_label = if again {
            opencode_i18n::t!("provider.connect.claudeAgent.checkAgain")
        } else {
            opencode_i18n::t!("provider.connect.claudeAgent.connect")
        };
        opencode_ui::widgets::not_allowed(
            ui::button(submit_label, ButtonVariant::Submit)
                .disabled(!can_check)
                .on_press(|s: &mut H, tx: &mut Tx| trigger_claude_check(s, tx))
                .build(&kit(p))
                .key("connect-submit"),
            !can_check,
        )
    };
    // An account that needs its sign-in back opens here, not on its accounts list.
    let another = (again && !checking).then(|| {
        ui::button(opencode_i18n::t!("dialog.provider.accounts.add"), ButtonVariant::Ghost)
            .on_press(|s: &mut H, tx: &mut Tx| {
                tx.instant();
                crate::connect_event(s, Event::AccountAdd, tx);
            })
            .build(&kit(p))
            .key("claude-add-account")
    });
    let actions = ui::step_actions().children(another).child(install).child(primary);
    build_claude_layout(p, account.is_some(), words, cmd_field, actions)
}

fn trigger_claude_check(host: &mut dyn ConnectHost, tx: &mut Tx) {
    tx.instant();
    let accounts = logins(host);
    let label = accounts.first().map(|a| a.label.clone()).filter(|l| !l.is_empty());
    let replacing = accounts.iter().map(|a| a.id.clone()).collect();
    crate::connect_event(host, Event::ClaudeCheck { replacing, label }, tx);
}
