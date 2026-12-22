//! Arrange the Mail window: the order of the sidebar's sections, the search field above or below the message list, how the list is grouped, the details on each row and their order, the row menu's entries and one-line rows. Choose search, unread and reading shortcuts, and add direct access to mail folders and the message list.
//! This guest only receives its preferences. Tenko draws every mailbox, conversation and tag from its own records and keeps accounts, sign-in, compose, send, read state and tags. Every shortcut and menu entry needs an explicit click, and changing the layout never loads, sends, marks or deletes mail.
//! See reading.rs for the conversation tab. Both surfaces use this same widget.
mod reading;
use serde_json::{json, Value};
use tenko_layout_sdk::bindings;

fn tools(layout: &str) -> &'static [&'static str] {
    match layout {
        "reading" => &["top", "page-up", "page-down", "bottom"],
        "triage" => &["unread", "find", "bottom", "top"],
        _ => &["find", "unread", "top"],
    }
}

// The Mail window. Tenko fills every list from its own mailboxes, conversations and tags and runs every action.
struct View {
    // The sidebar's sections, top to bottom: "views" (saved views), "favorites" (All Inboxes, shown with two or more
    // accounts), "accounts" (one block per account) and "tags" (email tags). All four, each once. A section shows only
    // where Tenko has it: a company inbox has no views.
    sidebar: &'static [&'static str],
    // The search field and Save as View: true above the message list, false below it.
    search_first: bool,
    // How the message list is grouped: "day" (date headings, as Tenko does), "sender", "account", or "" for one
    // list, newest first. A saved view that groups its own way keeps its grouping.
    group: &'static str,
    // Each row's details, in order: field and caption. Fields: "sender" (who the row names: the sender, or the
    // recipients in Sent and Drafts; always kept), "count" (messages in the conversation), "attachment", "flag",
    // "date", "subject", "snippet" (the start of the newest message) and "tags" (the colour and description of the
    // row's dot and, in the Summaries style, the tag names). "subject" and "snippet" take their own lines, in this
    // order, and the rest share the first line. In the Summaries style the summary leads and the rest share the line
    // under it. In the Stacked layout the date keeps its place before the sender, the first of "subject" and
    // "snippet" follows the sender, and the count, attachment and flag come after it in this order. A detail left
    // out is not drawn. Each at most once. Captions: up to 36 characters, starting with a letter or digit. A mail
    // row has no header row, so they do not show.
    columns: &'static [(&'static str, &'static str)],
    // The row menu's entries, in order: tool, caption and public icon. Tools: "read" (Mark as Read or Unread; always
    // kept), "task" (Create Task…, or View in Schedule), "schedule" (Add to Schedule, or Add Subtask) and "external"
    // (Open in Gmail, set apart by dividers). An entry left out is not offered. An empty caption keeps Tenko's words.
    // A caption follows them, and an icon needs a caption and shows before the entry: "check-circle" or "eye" for
    // read, "plus" for task, "calendar" or "clock" for schedule, "external-link" for external.
    tools: &'static [(&'static str, &'static str, &'static str)],
    // One-line rows. Stacked headers keep to one line too.
    compact: bool,
}

// Tenko's own window: Views, Favorites, the accounts and Tags in the sidebar, the search field above the list, date
// headings, each row with its tag colour, the sender, count, attachment, flag and date, then the subject and the
// start of the newest message, and the whole row menu.
const INBOX: View = View {
    sidebar: &["views", "favorites", "accounts", "tags"],
    search_first: true,
    group: "day",
    columns: &[("tags", "Tags"), ("sender", "From"), ("count", "Messages"), ("attachment", "Attachments"),
        ("flag", "Flag"), ("date", "Date"), ("subject", "Subject"), ("snippet", "Preview")],
    tools: &[("read", "", ""), ("task", "", ""), ("schedule", "", ""), ("external", "", "")],
    compact: false,
};

// Reading thread by thread: one list, newest first, with the search field below it. Each row leads with its date,
// then the sender, the subject and the start of the newest message, and the row menu keeps Mark as Read and
// Open in Gmail.
const READING: View = View {
    sidebar: &["views", "favorites", "accounts", "tags"],
    search_first: false,
    group: "",
    columns: &[("date", "Date"), ("sender", "From"), ("tags", "Tags"), ("subject", "Subject"), ("snippet", "Preview")],
    tools: &[("read", "", ""), ("external", "", "")],
    compact: false,
};

// Reviewing unread mail: All Inboxes and the accounts lead the sidebar, conversations are grouped by account in
// one-line rows with the sender, message count, flag, date and subject, and the row menu leads with Create Task and
// Add to Schedule, each with its icon.
const TRIAGE: View = View {
    sidebar: &["favorites", "accounts", "views", "tags"],
    search_first: true,
    group: "account",
    columns: &[("tags", "Tags"), ("sender", "From"), ("count", "Messages"), ("flag", "Flag"), ("date", "Date"),
        ("subject", "Subject")],
    tools: &[("task", "Follow up", "plus"), ("schedule", "Plan a time", "calendar"), ("read", "", ""), ("external", "", "")],
    compact: true,
};

fn view(layout: &str) -> &'static View {
    match layout {
        "reading" => &READING,
        "triage" => &TRIAGE,
        _ => &INBOX,
    }
}

const SIDEBAR: &[&str] = &["views", "favorites", "accounts", "tags"];
const FIELDS: &[&str] = &["sender", "count", "attachment", "flag", "date", "subject", "snippet", "tags"];
// Each row menu entry and the public icons that can stand for it.
const TOOLS: &[(&str, &[&str])] = &[("read", &["check-circle", "eye"]), ("task", &["plus"]),
    ("schedule", &["calendar", "clock"]), ("external", &["external-link"])];

// True when a name appears twice.
fn repeated(names: &[&str]) -> bool {
    names.iter().enumerate().any(|(at, name)| names[..at].contains(name))
}

// A caption: up to 36 characters, starting with a letter or digit, then letters, digits, spaces and .,'’()&+/-
// only, without a space at the end.
fn caption(text: &str) -> bool {
    text.chars().count() <= 36
        && text.chars().next().is_some_and(char::is_alphanumeric)
        && !text.ends_with(' ')
        && text.chars().all(|ch| ch.is_alphanumeric() || " .,'’()&+/-".contains(ch))
}

// A misspelt, repeated or missing name fails the render, so the window never changes without notice.
fn check(view: &View) -> Result<(), String> {
    let fields: Vec<&str> = view.columns.iter().map(|column| column.0).collect();
    let tools: Vec<&str> = view.tools.iter().map(|tool| tool.0).collect();
    let fits = view.sidebar.iter().all(|id| SIDEBAR.contains(id))
        && !repeated(view.sidebar)
        && view.sidebar.len() == SIDEBAR.len()
        && ["", "day", "sender", "account"].contains(&view.group)
        && fields.iter().all(|field| FIELDS.contains(field))
        && !repeated(&fields)
        && fields.contains(&"sender")
        && view.columns.iter().all(|column| caption(column.1))
        && !repeated(&tools)
        && tools.contains(&"read")
        && view.tools.iter().all(|&(tool, text, icon)| {
            TOOLS.iter().find(|known| known.0 == tool).is_some_and(|known| {
                (text.is_empty() || caption(text)) && (icon.is_empty() || (!text.is_empty() && known.1.contains(&icon)))
            })
        });
    if fits { Ok(()) } else { Err("Unknown, repeated or missing Mail layout name, or a caption or icon that does not fit".into()) }
}

// Declare the window after the shortcuts: the sidebar's sections in order, then the search field and the message
// list in their order, with the list's details, grouping and row menu. No mailbox, sender, subject, tag or count is
// sent.
fn declare(nodes: &mut Vec<Value>, view: &View) -> Result<(), String> {
    check(view)?;
    let density = if view.compact { json!({"token":"compact"}) } else { json!({}) };
    nodes.push(json!({"id":"view", "kind":"column", "parent":null, "props":density}));
    for &section in view.sidebar {
        // A block Tenko draws in the sidebar.
        nodes.push(json!({"id":section, "kind":"row", "parent":"view", "props":{}}));
    }
    let list: [&str; 2] = if view.search_first { ["search", "threads"] } else { ["threads", "search"] };
    for section in list {
        if section == "search" {
            nodes.push(json!({"id":"search", "kind":"row", "parent":"view", "props":{}}));
            continue;
        }
        nodes.push(json!({"id":"threads", "kind":"column", "parent":"view", "props":{}}));
        // The list's own details lead it: one caption per detail, in order.
        nodes.push(json!({"id":"threads.columns", "kind":"row", "parent":"threads", "props":{}}));
        for &(field, header) in view.columns {
            nodes.push(json!({"id":format!("threads.columns.{field}"), "kind":"text", "parent":"threads.columns", "props":{"text":header}}));
        }
        if !view.group.is_empty() {
            nodes.push(json!({"id":format!("threads.by-{}", view.group), "kind":"row", "parent":"threads", "props":{}}));
        }
        // The conversation row stays the list's last child, then its menu entries in order.
        nodes.push(json!({"id":"threads.row", "kind":"row", "parent":"threads", "props":{}}));
        nodes.push(json!({"id":"threads.row.tools", "kind":"row", "parent":"threads.row", "props":{}}));
        for &(tool, text, icon) in view.tools {
            let mut button = json!({"action":tool, "label":tool});
            if !text.is_empty() {
                button["iconOnly"] = json!(true);
                button["label"] = json!(text);
                if !icon.is_empty() { button["icon"] = json!(icon); }
            }
            nodes.push(json!({"id":format!("threads.row.{tool}"), "kind":"button", "parent":"threads.row.tools", "props":button}));
        }
    }
    Ok(())
}

struct Mailbox;
impl bindings::exports::nucleus::public_widget::widget::Guest for Mailbox {
    fn init(version: String) -> Result<(), String> {
        if version == "1.0.0" { Ok(()) } else { Err("Unsupported widget interface".into()) }
    }

    fn render(_id: String, props: String) -> Result<String, String> {
        let input: Value = serde_json::from_str(&props).map_err(|_| "Invalid settings")?;
        match input["surface"].as_str() {
            Some("mail") => return reading::render(input),
            Some("mailbox") => {}
            _ => return Err("Unknown Mail surface".into()),
        }
        let row = tenko_layout_sdk::render(&props, tools)?;
        let shortcuts: &[&str] = if input["panelNavigationVersion"].as_u64() != Some(1) { &[] } else {
            match input["settings"]["navigation"].as_str().unwrap_or_default() {
                "folders" => &["sidebar"],
                "messages" => &["focus-list"],
                "all" => &["sidebar", "focus-list"],
                _ => &[],
            }
        };
        // A desktop that draws the Mail window from a layout also receives the arrangement after the shortcuts.
        let declared = input["panelViewVersion"].as_u64().is_some_and(|version| version >= 1);
        if shortcuts.is_empty() && !declared { return Ok(row); }
        let mut tree: Value = serde_json::from_str(&row).map_err(|_| "Invalid controls")?;
        let nodes = tree["nodes"].as_array_mut().ok_or("Missing controls")?;
        for &id in shortcuts.iter().rev() {
            if nodes.iter().any(|node| node["id"] == id) { continue; }
            nodes.insert(1, json!({"id":id, "kind":"button", "parent":"tools",
                "props":{"action":id, "label":id, "size":"compact"}}));
        }
        if declared {
            declare(nodes, view(input["settings"]["layout"].as_str().unwrap_or_default()))?;
        }
        Ok(tree.to_string())
    }

    fn on_event(_id: String, _event: String) -> Result<Option<String>, String> { Ok(None) }
}

bindings::export!(Mailbox with_types_in bindings);
