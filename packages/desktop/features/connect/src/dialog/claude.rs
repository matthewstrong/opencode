//! Claude Agent's setup step: the check of `claude`, its timeout and the confirming read.

use super::connect::finish;
use super::{ClaudePhase, Dialog, Effect, Event, Provider, ReturnTo, Step, Transition, with_step, wrap};
use crate::machine::{self as conn, Event as ConnEvent, State as Conn};

pub(super) fn claude(d: &Dialog, p: &Provider, e: Event) -> Transition {
    match &p.step {
        Step::ClaudeName { connect } => naming(d, p, connect, e),
        Step::Claude { back, phase, account, name, connect } => checking(d, p, *back, phase, (account.as_ref(), name.as_ref()), connect, e),
        _ => (d.clone(), vec![]),
    }
}

fn naming(d: &Dialog, p: &Provider, connect: &Conn, e: Event) -> Transition {
    let Event::ClaudeNamed { account, name } = e else { return (d.clone(), vec![]) };
    let back = if p.accounts.count > 0 { ReturnTo::Accounts } else { ReturnTo::Picker };
    let step = Step::Claude { back, phase: ClaudePhase::Idle, account: Some(account), name: Some(name), connect: connect.clone() };
    (with_step(d, p, step), vec![])
}

fn checking(d: &Dialog, p: &Provider, back: ReturnTo, phase: &ClaudePhase, (account, name): (Option<&String>, Option<&String>), connect: &Conn, e: Event) -> Transition {
    let step = |phase: ClaudePhase, connect: &Conn| Step::Claude { back, phase, account: account.cloned(), name: name.cloned(), connect: connect.clone() };
    let set = |phase: ClaudePhase, effects: Vec<Effect>| (with_step(d, p, step(phase, connect)), effects);
    let same = (d.clone(), vec![]);
    match e {
        Event::AccountAdd if !claude_checking(phase, connect) && p.accounts.count > 0 => {
            (with_step(d, p, Step::ClaudeName { connect: connect.clone() }), vec![])
        }
        // Connecting again is what makes the server check `claude` again.
        Event::ClaudeCheck { replacing, label } => {
            if claude_checking(phase, connect) || matches!(connect, Conn::Loading { .. }) {
                return same;
            }
            let check = d.attempt + 1;
            // A login with a name keeps it, which connecting by the method would not.
            if let Some(label) = name.cloned().or(label) {
                let next = Dialog { attempt: check, ..with_step(d, p, step(ClaudePhase::Saving { check, replacing }, connect)) };
                return (next, vec![Effect::ClaudeSave { session: d.session, check, account: account.cloned(), label }]);
            }
            let (next, effects) = conn::transition(connect, ConnEvent::MethodSelected(0));
            if next == *connect {
                return same;
            }
            let step = step(ClaudePhase::Starting { check, replacing }, &next);
            (Dialog { attempt: check, ..with_step(d, p, step) }, wrap(d.session, &p.id, effects))
        }
        Event::ClaudeSaved { session, check, models, result } => {
            let ClaudePhase::Saving { check: current, replacing } = phase else { return same };
            if session != d.session || check != *current {
                return same;
            }
            if let Err(error) = result {
                return set(ClaudePhase::SaveFailed(error), vec![]);
            }
            // A first check that beat the read has nothing left to announce.
            if models && replacing.is_empty() {
                return set(ClaudePhase::Confirming { check }, vec![Effect::ClaudeConfirm { session, check }]);
            }
            let replace = if replacing.is_empty() { vec![] } else { vec![Effect::ClaudeReplace(replacing.clone())] };
            set(ClaudePhase::Checking { check }, [replace, vec![Effect::ClaudeTimer { session, check }]].concat())
        }
        Event::ClaudeStatus { problem, models } => match phase {
            ClaudePhase::Checking { check } | ClaudePhase::TimedOut { check } | ClaudePhase::Confirming { check } => {
                if problem {
                    return set(ClaudePhase::Idle, vec![]);
                }
                // A check that outlives the timeout can still finish.
                if matches!(phase, ClaudePhase::Confirming { .. }) || !models {
                    return same;
                }
                set(ClaudePhase::Confirming { check: *check }, vec![Effect::ClaudeConfirm { session: d.session, check: *check }])
            }
            _ => same,
        },
        Event::ClaudeTimedOut { session, check } if session == d.session && *phase == (ClaudePhase::Checking { check }) => {
            set(ClaudePhase::TimedOut { check }, vec![])
        }
        Event::ClaudeConfirmed { session, check, problem, has_models } if session == d.session && *phase == (ClaudePhase::Confirming { check }) => {
            if problem {
                return set(ClaudePhase::Idle, vec![]);
            }
            let (next, effects) = finish(d, p, has_models, None, ReturnTo::Picker);
            (next, [vec![Effect::Reveal(p.id.clone())], effects].concat())
        }
        _ => same,
    }
}

pub fn claude_checking(phase: &ClaudePhase, connect: &Conn) -> bool {
    matches!(phase, ClaudePhase::Saving { .. } | ClaudePhase::Checking { .. } | ClaudePhase::Confirming { .. }) || matches!(connect, Conn::Starting(_) | Conn::Refreshing(..))
}
