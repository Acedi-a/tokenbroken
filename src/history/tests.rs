use super::*;

#[test]
fn codex_ignores_repeated_snapshots_and_uses_the_turn_model() {
    let input = br#"{"type":"turn_context","payload":{"model":"gpt-6.1-sol"}}
{"type":"event_msg","timestamp":"2026-11-27T18:00:00Z","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":42,"cached_input_tokens":40,"output_tokens":7},"total_token_usage":{"input_tokens":42,"cached_input_tokens":40,"output_tokens":7}}}}
{"type":"event_msg","timestamp":"2026-11-27T18:01:00Z","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":42,"cached_input_tokens":40,"output_tokens":7},"total_token_usage":{"input_tokens":42,"cached_input_tokens":40,"output_tokens":7}}}}
"#;
    let rows = codex(&input[..], "fixture").unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].model, "gpt-6.1-sol");
    assert_eq!(rows[0].tokens.total(), 49);
    assert_eq!(rows[0].tokens.input, 2);
}

#[test]
fn omp_imports_replies_and_auxiliary_calls_separately_from_pi() {
    let input = br#"{"type":"session","version":3,"id":"omp-session","cwd":"/tmp/demo"}
{"type":"message","id":"reply","timestamp":"2026-12-04T15:48:13.264Z","message":{"role":"assistant","provider":"anthropic","model":"claude-sonnet","usage":{"input":10,"output":20,"cacheRead":30,"cacheWrite":40,"totalTokens":100,"reasoningTokens":8,"cost":{"input":0.01,"output":0.02,"cacheRead":0.03,"cacheWrite":0.04,"total":0.1}}}}
{"type":"model_usage","id":"title","timestamp":"2026-12-04T15:48:14Z","purpose":"title","provider":"openrouter","model":"vendor/model","usage":{"input":5,"output":3,"cost":{"total":0}}}
{"type":"model_usage","id":"aborted","timestamp":"2026-12-04T15:48:15Z","usage":{"input":0,"output":0}}
{"type":"message","id":"tool","timestamp":"2026-12-04T15:48:16Z","message":{"role":"toolResult","usage":{"input":1000}}}
"#;
    let rows = messages::read_messages(&input[..], "fallback".into(), Format::Omp).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.agent == Agent::Omp
        && row.session == "omp-session"
        && row.project.as_deref() == Some("/tmp/demo")));
    let reply = &rows[0];
    assert_eq!(reply.model, "anthropic/claude-sonnet");
    assert_eq!(
        reply.tokens,
        Tokens {
            input: 10,
            output: 20,
            read: 30,
            write: 40
        }
    );
    assert_eq!(reply.reported, Some(0.1));
    assert_eq!(reply.reported_parts, Some([0.01, 0.02, 0.03, 0.04]));
    let title = &rows[1];
    assert_eq!(title.model, "vendor/model");
    assert_eq!(title.source_provider.as_deref(), Some("openrouter"));
    assert_eq!(title.tokens.total(), 8);
    assert_eq!(title.reported, None);
    let mut combined = rows.clone();
    combined.extend(rows);
    let mut pi_row = combined[0].clone();
    pi_row.agent = Agent::Pi;
    combined.push(pi_row);
    assert_eq!(deduplicate(combined).len(), 3);
}

#[test]
fn message_import_skips_damaged_lines_and_keeps_valid_records() {
    let input = br#"{"type":"session","sessionId":"session-1","projectPath":"/tmp/project"}
{"type":"message","usage": broken}
{"type":"message","timestamp":"invalid","message":{"role":"assistant","usage":{"input":99}}}
{"type":"message","id":"valid","timestamp":"2026-12-04T15:48:13Z","message":{"role":"assistant","model":"demo","usage":{"input":12,"output":3}}}
"#;
    for (format, agent) in [(Format::Pi, Agent::Pi), (Format::Omp, Agent::Omp)] {
        let rows = messages::read_messages(&input[..], "fallback".into(), format).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].agent, agent);
        assert_eq!(rows[0].session, "session-1");
        assert_eq!(rows[0].project.as_deref(), Some("/tmp/project"));
        assert_eq!(rows[0].tokens.total(), 15);
    }
}

#[test]
fn identities_can_link_across_antigravity_steps_and_generations() {
    let row = |id: &str, aliases: &[&str], input: u64| {
        let mut record = Record::new(
            Agent::Antigravity,
            1,
            "fixture",
            "gemini",
            id.into(),
            Tokens {
                input,
                ..Tokens::default()
            },
        );
        record.aliases = aliases.iter().map(|value| value.to_string()).collect();
        record
    };
    let result = deduplicate(vec![
        row("a", &["request-a"], 1),
        row("b", &["request-b"], 2),
        row("c", &["request-a", "request-b"], 3),
        row("d", &["request-b"], 4),
    ]);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].tokens.input, 4);
}
