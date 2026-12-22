//! The accounts of Claude Agent. All of them are signed in at once, each in its own login folder.
//! One added next to the original login has a short id, such as `work`, that its connection and its
//! models carry (`packages/core/src/plugin/provider/claude-agent/account.ts`).

pub use opencode_kit::model::CLAUDE_AGENT as PROVIDER;

/// The product's name, as the server names a login without a name. It is not translated.
pub const TITLE: &str = "Claude Agent";

/// The server's id for the first login, which no added account can take.
const ORIGINAL: &str = "original";

/// An added account's login folder.
pub fn folder(account: &str) -> String {
    format!("~/.claude-{account}")
}

/// The command that signs in to `account`; none is the original login.
pub fn login_command(account: Option<&str>) -> String {
    match account {
        None => "claude auth login".to_owned(),
        Some(name) if cfg!(target_os = "windows") => format!("$env:CLAUDE_CONFIG_DIR = \"$HOME\\.claude-{name}\"; claude auth login"),
        Some(name) => format!("CLAUDE_CONFIG_DIR=\"$HOME/.claude-{name}\" claude auth login"),
    }
}

/// The id for an account the user calls `name`, unlike every id `taken`.
pub fn id_for(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    // A name in another script leaves nothing to build a folder name from.
    let slug = if slug.is_empty() { "account" } else { slug };
    let taken = |id: &str| id == ORIGINAL || taken(id);
    if !taken(slug) {
        return slug.to_owned();
    }
    (2_u32..).map(|n| format!("{slug}-{n}")).find(|id| !taken(id)).unwrap_or_else(|| slug.to_owned())
}

/// The heading over an account's models: "Claude Agent · Work".
pub fn heading(label: &str) -> String {
    if label == TITLE { TITLE.to_owned() } else { format!("{TITLE} · {label}") }
}
