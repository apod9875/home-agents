//! Who gets notified of a message. No database or network here.

use ha_protocol::{Member, MemberRef, MemberType, Reason, Style};

pub struct Turn<'a> {
    pub sender: &'a MemberRef,
    pub mentions: &'a [MemberRef],
    /// Who wrote the message being replied to.
    pub replied_to: Option<&'a MemberRef>,
    /// Every active agent in the chat, in joining order.
    pub agents: &'a [String],
    pub direct: bool,
}

/// The agents to notify, each once, with the strongest reason first.
pub fn notify(style: &Style, turn: &Turn) -> Vec<(String, Reason)> {
    let mut out: Vec<(String, Reason)> = Vec::new();
    let mut add = |id: &str, reason: Reason| {
        let is_sender = turn.sender.kind == MemberType::Agent && turn.sender.id == id;
        if !is_sender && turn.agents.iter().any(|a| a == id) && !out.iter().any(|(seen, _)| seen == id) {
            out.push((id.to_owned(), reason));
        }
    };

    let mentioned: Vec<&str> =
        turn.mentions.iter().filter(|m| m.kind == MemberType::Agent).map(|m| m.id.as_str()).collect();
    for id in &mentioned {
        add(id, Reason::Mention);
    }
    if let Some(author) = turn.replied_to.filter(|m| m.kind == MemberType::Agent) {
        add(&author.id, Reason::Reply);
    }
    if turn.direct {
        for id in turn.agents {
            add(id, Reason::Direct);
        }
        return out;
    }

    let from_person = turn.sender.kind == MemberType::Person;
    // A person who names an agent is talking to that agent, not to the whole line-up.
    if from_person && !mentioned.is_empty() {
        return out;
    }
    match style {
        Style::OnCall | Style::Custom { .. } => {}
        Style::Coordinator { lead } => add(lead, Reason::Style),
        Style::MakerReviewer { maker, reviewer } => {
            if from_person {
                add(maker, Reason::Style);
            } else if turn.sender.id == *maker {
                add(reviewer, Reason::Style);
            }
        }
        Style::Relay { order } => {
            let next = if from_person {
                order.first()
            } else {
                order.iter().position(|id| *id == turn.sender.id).and_then(|i| order.get(i + 1))
            };
            if let Some(id) = next {
                add(id, Reason::Style);
            }
        }
        // Agents only answer people here, or every reply would set off all the others.
        Style::RoundTable => {
            if from_person {
                for id in turn.agents {
                    add(id, Reason::Style);
                }
            }
        }
    }
    out
}

/// Agents a style depends on. Each must be in the group.
pub fn required_agents(style: &Style) -> Vec<&str> {
    match style {
        Style::OnCall | Style::RoundTable | Style::Custom { .. } => vec![],
        Style::Coordinator { lead } => vec![lead],
        Style::MakerReviewer { maker, reviewer } => vec![maker, reviewer],
        Style::Relay { order } => order.iter().map(String::as_str).collect(),
    }
}

/// The style to use after an agent leaves the group.
pub fn without_agent(style: Style, agent_id: &str) -> Style {
    match style {
        Style::Relay { mut order } => {
            order.retain(|id| id != agent_id);
            if order.is_empty() { Style::OnCall } else { Style::Relay { order } }
        }
        other if required_agents(&other).contains(&agent_id) => Style::OnCall,
        other => other,
    }
}

/// Members named as `@Name` in the text. The longest name wins, so `@Ann Lee`
/// doesn't also mention `Ann`.
pub fn find_mentions(text: &str, members: &[Member]) -> Vec<MemberRef> {
    let mut found: Vec<MemberRef> = Vec::new();
    for (at, _) in text.match_indices('@') {
        // `mail@Ann` is an address, not a mention.
        if text[..at].chars().next_back().is_some_and(char::is_alphanumeric) {
            continue;
        }
        let rest = &text[at + 1..];
        let matches = |name: &str| {
            let mut chars = rest.chars();
            let same = name.chars().all(|n| chars.next().is_some_and(|c| c.to_lowercase().eq(n.to_lowercase())));
            same && !chars.next().is_some_and(|c| c.is_alphanumeric() || c == '_')
        };
        let longest = members.iter().filter(|m| matches(&m.name)).map(|m| m.name.chars().count()).max();
        for member in members.iter().filter(|m| Some(m.name.chars().count()) == longest && matches(&m.name)) {
            let member = MemberRef { kind: member.kind, id: member.id.clone() };
            if !found.contains(&member) {
                found.push(member);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str) -> MemberRef {
        MemberRef { kind: MemberType::Agent, id: id.into() }
    }

    fn person() -> MemberRef {
        MemberRef { kind: MemberType::Person, id: "p".into() }
    }

    fn ids(style: &Style, sender: &MemberRef, mentions: &[MemberRef], replied_to: Option<&MemberRef>) -> Vec<String> {
        let agents = ["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let turn = Turn { sender, mentions, replied_to, agents: &agents, direct: false };
        notify(style, &turn).into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn sty_1_6_on_call_and_custom_notify_only_named_agents() {
        for style in [Style::OnCall, Style::Custom { instructions: "Be brief".into() }] {
            assert!(ids(&style, &person(), &[], None).is_empty());
            assert_eq!(ids(&style, &person(), &[agent("b")], None), ["b"]);
            assert_eq!(ids(&style, &agent("b"), &[], Some(&agent("c"))), ["c"]);
            assert!(ids(&style, &agent("b"), &[agent("b"), agent("outsider")], None).is_empty());
        }
    }

    #[test]
    fn sty_2_coordinator() {
        let style = Style::Coordinator { lead: "a".into() };
        assert_eq!(ids(&style, &person(), &[], None), ["a"]);
        assert_eq!(ids(&style, &agent("a"), &[agent("b")], None), ["b"]);
        assert_eq!(ids(&style, &agent("b"), &[], None), ["a"]);
    }

    #[test]
    fn sty_3_maker_then_reviewer() {
        let style = Style::MakerReviewer { maker: "a".into(), reviewer: "b".into() };
        assert_eq!(ids(&style, &person(), &[], None), ["a"]);
        assert_eq!(ids(&style, &agent("a"), &[], None), ["b"]);
        assert!(ids(&style, &agent("b"), &[], None).is_empty());
    }

    #[test]
    fn sty_4_relay_follows_the_order_and_ends() {
        let style = Style::Relay { order: vec!["c".into(), "a".into()] };
        assert_eq!(ids(&style, &person(), &[], None), ["c"]);
        assert_eq!(ids(&style, &agent("c"), &[], None), ["a"]);
        assert!(ids(&style, &agent("a"), &[], None).is_empty());
        assert!(ids(&style, &agent("b"), &[], None).is_empty());
    }

    #[test]
    fn sty_5_round_table() {
        assert_eq!(ids(&Style::RoundTable, &person(), &[], None), ["a", "b", "c"]);
        assert!(ids(&Style::RoundTable, &agent("a"), &[], None).is_empty());
    }

    #[test]
    fn sty_8_a_person_naming_an_agent_reaches_only_that_agent() {
        for style in [Style::RoundTable, Style::Coordinator { lead: "a".into() }] {
            assert_eq!(ids(&style, &person(), &[agent("c")], None), ["c"]);
        }
    }

    #[test]
    fn styles_survive_an_agent_leaving() {
        let relay = Style::Relay { order: vec!["a".into(), "b".into()] };
        assert_eq!(without_agent(relay, "a"), Style::Relay { order: vec!["b".into()] });
        assert_eq!(without_agent(Style::Coordinator { lead: "a".into() }, "a"), Style::OnCall);
        assert_eq!(without_agent(Style::RoundTable, "a"), Style::RoundTable);
    }

    #[test]
    fn msg_3_mentions_in_text() {
        let member = |id: &str, name: &str| Member { kind: MemberType::Agent, id: id.into(), name: name.into() };
        let members = [member("1", "Ann"), member("2", "Ann Lee"), member("3", "سارة")];
        let found = |text: &str| find_mentions(text, &members).into_iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(found("hi @ann, and @Ann Lee!"), ["1", "2"]);
        assert_eq!(found("@سارة مرحبا"), ["3"]);
        assert!(found("@Anna mail@Ann @").is_empty());
    }
}
