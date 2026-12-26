use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::ctl::CtlError;
use crate::ctl::commands::common::detail;
use crate::ctl::commands::git_files::util::{Out, db_effect, db_read, effect, json_of, need};
use crate::ctl::precheck::PrecheckOutcome;
use crate::db::{CrossSessionThread, Database};
use crate::mcp::messaging::{
    ConversationThread, clear_conversations_and_emit, conversation_messages,
    conversations_with_pending, mark_conversation_seen, mark_thread_seen_core,
    send_to_session_with,
};
use crate::mcp::{CallerInfo, DaemonContext};

const DOMAIN_FAILURES: [&str; 7] = [
    "cross_session_disabled",
    "empty_message",
    "self_send",
    "inactive_target",
    "thread_not_found",
    "not_a_participant",
    "hop_limit_reached",
];

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Option<Out> {
    Some(match name {
        "crosssession.threads" => threads(ctx).await,
        "crosssession.thread-messages" => thread_messages(ctx, args).await,
        "crosssession.conversations" => conversations(ctx).await,
        "crosssession.conversation-messages" => conversation_thread_messages(ctx, args).await,
        "crosssession.mark-seen" => mark_seen(ctx, args).await,
        "crosssession.unread-counts" => unread_counts(ctx).await,
        "crosssession.live-sessions" => live_sessions(ctx),
        "crosssession.send" => send(ctx, caller, args).await,
        "crosssession.clear" => clear(ctx, args).await,
        _ => return None,
    })
}

/// A thread with an archived session does not exist here. The gate of `ctl::archived` reads
/// `session_id` and `workspace_id` only, and these commands name sessions in other arguments.
///
/// The messaging cores match a conversation by its ids joined with `|`, so one argument can carry
/// several ids.
fn any_archived(db: &Database, participants: &[String]) -> anyhow::Result<bool> {
    for id in participants.iter().flat_map(|ids| ids.split('|')) {
        if db.session_archived(id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn visible_threads(db: &Database) -> anyhow::Result<Vec<CrossSessionThread>> {
    let mut visible = Vec::new();
    for thread in db.cross_session_all_threads()? {
        if !any_archived(db, &thread.participants)? {
            visible.push(thread);
        }
    }
    Ok(visible)
}

fn visible_thread(db: &Database, id: &str) -> anyhow::Result<Option<CrossSessionThread>> {
    Ok(match db.get_cross_session_thread(id)? {
        Some(thread) if !any_archived(db, &thread.participants)? => Some(thread),
        _ => None,
    })
}

async fn threads(ctx: &DaemonContext) -> Out {
    let listed = db_read(ctx, visible_threads).await?;
    Ok(json!({"threads": json_of(&listed)?}))
}

async fn thread_messages(ctx: &DaemonContext, args: &Value) -> Out {
    let id = need(args, "thread_id")?.to_string();
    let lookup = id.clone();
    let found = db_read(ctx, move |db| {
        Ok(match visible_thread(db, &lookup)? {
            Some(_) => Some(db.cross_session_messages_for_thread(&lookup)?),
            None => None,
        })
    })
    .await?;
    let messages = found.ok_or_else(|| {
        CtlError::new("thread_not_found", format!("no thread `{id}`"))
            .with_hint("run `crosssession.threads` to see the ids")
    })?;
    Ok(json!({"thread_id": id, "messages": json_of(&messages)?}))
}

async fn conversations(ctx: &DaemonContext) -> Out {
    let listed = db_read(ctx, |db| {
        let mut visible = Vec::new();
        for conversation in conversations_with_pending(db)? {
            if !any_archived(db, &conversation.participants)? {
                visible.push(conversation);
            }
        }
        Ok(visible)
    })
    .await?;
    Ok(json!({"conversations": json_of(&listed)?}))
}

fn participants_arg(args: &Value) -> Result<Vec<String>, CtlError> {
    let list = args
        .get("participants")
        .and_then(Value::as_array)
        .ok_or_else(|| CtlError::new("invalid_args", "`participants` is required"))?;
    list.iter()
        .map(|id| {
            id.as_str().map(str::to_string).ok_or_else(|| {
                CtlError::new("invalid_args", "`participants` must hold session ids")
            })
        })
        .collect()
}

async fn conversation_thread_messages(ctx: &DaemonContext, args: &Value) -> Out {
    let participants = participants_arg(args)?;
    let rows = db_read(ctx, move |db| {
        if any_archived(db, &participants)? {
            return Ok(Vec::new());
        }
        conversation_messages(db, &participants)
    })
    .await?;
    let threads: Vec<ConversationThread> = rows
        .into_iter()
        .map(|(thread, messages)| ConversationThread { thread, messages })
        .collect();
    Ok(json!({"threads": json_of(&threads)?}))
}

async fn mark_seen(ctx: &DaemonContext, args: &Value) -> Out {
    let app = ctx.ctl.ports.app.clone();
    if let Some(id) = args.get("thread_id").and_then(Value::as_str) {
        let thread = id.to_string();
        let marked = db_effect(ctx, move |db| {
            if let Some(thread) = db.get_cross_session_thread(&thread)?
                && any_archived(db, &thread.participants)?
            {
                return Ok(false);
            }
            mark_thread_seen_core(db, &thread)?;
            Ok(true)
        })
        .await?;
        if marked {
            app.emit("crossmsg:human-seen", json!({"thread_id": id}));
        }
        return Ok(json!({"thread_id": id, "marked": true}));
    }
    let participants = participants_arg(args)
        .map_err(|_| CtlError::new("invalid_args", "pass `thread_id` or `participants`"))?;
    let ids = db_effect(ctx, move |db| {
        if any_archived(db, &participants)? {
            return Ok(Vec::new());
        }
        mark_conversation_seen(db, &participants, crate::mcp::messaging::now_secs())
    })
    .await?;
    if !ids.is_empty() {
        app.emit("crossmsg:human-seen", json!({"thread_ids": ids}));
    }
    Ok(json!({"thread_ids": ids, "marked": true}))
}

async fn unread_counts(ctx: &DaemonContext) -> Out {
    let counts = db_read(ctx, |db| {
        let visible: HashSet<String> = visible_threads(db)?.into_iter().map(|t| t.id).collect();
        let mut counts: HashMap<String, u32> = HashMap::new();
        for message in db.cross_session_unseen_messages()? {
            if visible.contains(&message.thread_id) {
                *counts.entry(message.to_session).or_default() += 1;
            }
        }
        Ok(counts)
    })
    .await?;
    Ok(json!({"counts": counts}))
}

fn live_sessions(ctx: &DaemonContext) -> Out {
    let mut ids: Vec<String> = ctx.agents.live_session_ids().into_iter().collect();
    ids.sort();
    Ok(json!({"session_ids": ids}))
}

fn refusal(reason: &'static str, answer: &Value) -> CtlError {
    let hint = answer.get("hint").and_then(Value::as_str);
    let error = CtlError::new(reason, hint.unwrap_or("the message was not sent"));
    match hint {
        Some(text) => error.with_hint(text.to_string()),
        None => error,
    }
}

async fn send(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let sender = caller.session.clone().ok_or_else(|| {
        CtlError::new(
            "no_session",
            "cross-session messages are sent from an agent session",
        )
        .with_hint("run this from an agent session inside Nergal")
    })?;
    let to = need(args, "to")?.to_string();
    let text = need(args, "text")?.to_string();
    let thread = args
        .get("thread_id")
        .and_then(Value::as_str)
        .map(str::to_string);
    let handle = ctx.ctl.config.clone();
    let cfg = handle.load_read_only().cross_session;
    let enabled: crate::mcp::messaging::EnabledSource =
        Arc::new(move || handle.load_read_only().cross_session.enabled);
    let daemon = ctx.clone();
    let answer = effect(None, move || {
        send_to_session_with(
            &daemon,
            &cfg,
            &sender,
            &to,
            &text,
            thread.as_deref(),
            enabled,
        )
        .map_err(|error| format!("{error:#}"))
    })
    .await?;
    let status = answer
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if let Some(reason) = DOMAIN_FAILURES.iter().find(|reason| **reason == status) {
        return Err(refusal(reason, &answer));
    }
    Ok(answer)
}

fn conversations_arg(args: &Value) -> Result<Vec<Vec<String>>, CtlError> {
    let list = args
        .get("conversations")
        .and_then(Value::as_array)
        .ok_or_else(|| CtlError::new("invalid_args", "`conversations` is required"))?;
    list.iter()
        .map(|conversation| {
            conversation
                .as_array()
                .ok_or_else(|| {
                    CtlError::new("invalid_args", "each conversation is a list of session ids")
                })?
                .iter()
                .map(|id| {
                    id.as_str().map(str::to_string).ok_or_else(|| {
                        CtlError::new("invalid_args", "a conversation holds session ids")
                    })
                })
                .collect()
        })
        .collect()
}

pub(super) fn precheck_clear(args: &Value) -> Result<PrecheckOutcome, CtlError> {
    let conversations = conversations_arg(args)?;
    let mut details = vec![detail(
        "Conversations",
        &format!("{} to delete with all their messages", conversations.len()),
    )];
    for conversation in &conversations {
        details.push(detail("Between", &conversation.join(" + ")));
    }
    Ok(PrecheckOutcome {
        details,
        ..PrecheckOutcome::default()
    })
}

async fn clear(ctx: &DaemonContext, args: &Value) -> Out {
    let conversations = conversations_arg(args)?;
    let delivery = ctx.delivery.clone();
    let deleted = db_effect(ctx, move |db| {
        let mut visible = Vec::new();
        for conversation in conversations {
            if !any_archived(db, &conversation)? {
                visible.push(conversation);
            }
        }
        clear_conversations_and_emit(db, delivery.as_ref(), &visible)
    })
    .await?;
    Ok(json!({"deleted_thread_ids": deleted}))
}
