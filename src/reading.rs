//! Mail conversation layouts. Only preferences enter this module. Tenko supplies
//! the actual subject, tags and messages and opens drafts after an explicit click.
use serde_json::{json, Value};
use tenko_layout_sdk::render_with;

/// A visual preference only. The reader keeps all document data local.
fn presentation(settings: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "dock": if settings["bar-position"] == "bottom" { "bottom" } else { "top" },
        "width": if settings["initial-width"] == "reading" {
            settings["reading-width"].as_u64().unwrap_or(760).clamp(320, 1600)
        } else { 0 },
        "scale": settings["initial-zoom"].as_u64().unwrap_or(100).clamp(70, 160),
    })
}

/// Run only on a click. Use two or three display steps, or &[] for no combined view.
fn view(layout: &str) -> &'static [&'static str] {
    if layout == "narrow" { &["reset", "phone"] }
    else { &["reset", "reader", "zoom-in"] }
}

fn tools(layout: &str) -> &'static [&'static str] {
    match layout {
        "narrow" => &["phone", "tablet", "full", "reset"],
        _ => &["reader", "full", "zoom-out", "zoom-in", "reset"],
    }
}

fn parameter(tool: &str, settings: &tenko_layout_sdk::Settings<'_>) -> Option<u32> {
    match tool {
        "reader" => Some(settings.number("reading-width", 760)),
        "zoom-in" | "zoom-out" => Some(settings.number("zoom-step", 10)),
        "tablet" => Some(settings.number("tablet-width", 820)),
        "phone" => Some(settings.number("phone-width", 390)),
        _ => None,
    }
}

// Place up to four bands around the conversation. Title and tags are parts filled
// by Tenko. Reply, Reply All and Forward are draft commands. Each tool reuses the
// bar's parameter, including in a combined view. Tenko validates the whole screen.
struct Screen {
    above: &'static [&'static [&'static str]],
    below: &'static [&'static [&'static str]],
    captions: &'static [(&'static str, &'static str)],
    document: &'static [&'static str],
    compact: bool,
}

/// Tenko's own arrangement: the reading bar over the conversation, which leads with its subject and its tags.
const READ: Screen = Screen {
    above: &[&["reader", "full", "zoom-out", "zoom-in", "reset", "view-1"]],
    below: &[],
    captions: &[],
    document: &["heading", "tag-bar"],
    compact: false,
};

/// A narrow window: the subject stays in view over the reading tools, Reply, Reply All, Forward and the tags sit
/// under the conversation, and the tab is denser.
const NARROW: Screen = Screen {
    above: &[&["title"], &["phone", "tablet", "full", "reset", "view-1"]],
    below: &[&["reply", "reply-all", "forward", "tags"]],
    captions: &[],
    document: &[],
    compact: true,
};

pub(super) fn render(mut input: Value) -> Result<String, String> {
    // The layout SDK reads "layout". Keep the inbox key untouched in storage.
    let settings = input["settings"].as_object_mut().ok_or("Missing Mail preferences")?;
    let layout = settings.remove("reading-layout").unwrap_or(json!("read"));
    settings.insert("layout".into(), layout);
    let props = input.to_string();
    let bar = render_with(&props, tools, parameter)?;
    if input["viewVersion"] != 1 { return Ok(bar); }

    let mut tree: Value = serde_json::from_str(&bar).map_err(|_| "Invalid reading controls")?;
    let nodes = tree["nodes"].as_array_mut().ok_or("Missing reading controls")?;
    if input["presentationVersion"] == 1 {
        nodes.push(json!({"id":"presentation", "parent":"tools", "kind":"text",
            "props":{"text":presentation(&input["settings"]).to_string()}}));
    }
    let layout = input["settings"]["layout"].as_str().unwrap_or_default();
    let all_tools = |_: &str| -> &'static [&'static str] {
        &["reader", "full", "zoom-out", "zoom-in", "reset", "phone", "tablet"]
    };
    let all: Value = serde_json::from_str(&render_with(&props, all_tools, parameter)?)
        .map_err(|_| "Invalid reading tools")?;
    let commands = all["nodes"].as_array().ok_or("Missing tools")?;
    let action = |id: &str| commands.iter().find(|node| node["id"] == id)
        .and_then(|node| node["props"]["action"].as_str()).ok_or("Unknown reading tool");
    let steps = view(layout).iter().map(|id| action(id)).collect::<Result<Vec<_>, _>>()?;
    let combined = format!("view-1.{}", steps.join("."));
    let button = |id: &str, action: &str| json!({"action":action, "label":id, "size":"compact"});
    if !steps.is_empty() {
        nodes.push(json!({"id":"view-1", "parent":"tools", "kind":"button", "props":button("view-1", &combined)}));
    }
    if input["screenVersion"].as_u64().unwrap_or(0) < 1 { return Ok(tree.to_string()); }

    let screen = if layout == "narrow" { &NARROW } else { &READ };
    nodes.push(json!({"id":"screen", "parent":null, "kind":"column",
        "props":if screen.compact { json!({"token":"compact"}) } else { json!({}) }}));
    let mut number = 0;
    for (below, bands) in [(false, screen.above), (true, screen.below)] {
        if below {
            nodes.push(json!({"id":"document", "parent":"screen", "kind":"column", "props":{}}));
            for option in screen.document {
                nodes.push(json!({"id":format!("document.{option}"), "parent":"document",
                    "kind":"text", "props":{"text":""}}));
            }
        }
        for band in bands {
            if steps.is_empty() && *band == ["view-1"] { continue; }
            number += 1;
            let parent = format!("band-{number}");
            nodes.push(json!({"id":parent, "parent":"screen", "kind":"row", "props":{}}));
            for &id in *band {
                let (kind, props) = match id {
                    "title" | "tags" => {
                        let caption = screen.captions.iter().find(|(part, _)| *part == id).map_or("", |(_, text)| *text);
                        ("text", json!({"text":caption}))
                    }
                    "reply" | "reply-all" | "forward" => ("button", button(id, id)),
                    "view-1" if steps.is_empty() => continue,
                    "view-1" => ("button", button(id, &combined)),
                    _ => ("button", button(id, action(id)?)),
                };
                nodes.push(json!({"id":format!("{parent}.{id}"), "parent":parent, "kind":kind, "props":props}));
            }
        }
    }
    Ok(tree.to_string())
}
