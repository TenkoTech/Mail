//! Read-only companion controls for a native document. The guest receives
//! only its preferences. The reader labels and performs each command locally.
use serde_json::{json, Value};

#[doc(hidden)]
pub mod bindings {
    wit_bindgen::generate!({
        path: ["../wit/public-services-v1.wit", "../wit/public-widget-v1.wit"],
        world: "nucleus:public-widget/public-widget-world@1.0.0",
        generate_all,
        pub_export_macro: true,
    });
}

#[macro_export]
macro_rules! export_layout {
    ($tools:path) => {
        $crate::export_layout!($tools, $crate::no_parameter);
    };
    ($tools:path, $parameter:path) => {
        use $crate::bindings as layout_bindings;
        struct Reader;
        impl layout_bindings::exports::nucleus::public_widget::widget::Guest for Reader {
            fn init(version: String) -> Result<(), String> {
                if version == "1.0.0" { Ok(()) } else { Err("Unsupported widget interface".into()) }
            }
            fn render(_id: String, props: String) -> Result<String, String> {
                $crate::render_with(&props, $tools, $parameter)
            }
            fn on_event(_id: String, _event: String) -> Result<Option<String>, String> {
                Ok(None)
            }
        }
        layout_bindings::export!(Reader with_types_in layout_bindings);
    };
}

/// User preferences from this reader's own manifest.
pub struct Settings<'a>(&'a Value);

impl Settings<'_> {
    pub fn number(&self, key: &str, fallback: u32) -> u32 {
        self.0[key].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(fallback)
    }
}

#[doc(hidden)]
pub fn no_parameter(_: &str, _: &Settings<'_>) -> Option<u32> {
    None
}

pub fn render(props: &str, tools: fn(&str) -> &'static [&'static str]) -> Result<String, String> {
    render_with(props, tools, no_parameter)
}

pub fn render_with(
    props: &str,
    tools: fn(&str) -> &'static [&'static str],
    parameter: fn(&str, &Settings<'_>) -> Option<u32>,
) -> Result<String, String> {
    let input: Value = serde_json::from_str(props).map_err(|_| "Invalid settings".to_string())?;
    let layout = input["settings"]["layout"].as_str().unwrap_or_default();
    let settings = Settings(&input["settings"]);
    let supports_parameters = input["readerVersion"].as_u64() == Some(1);
    let mut nodes = vec![json!({"id":"tools","parent":null,"kind":"row","props":{"wrap":true}})];
    for &id in tools(layout) {
        // Older desktops accept only an exact action ID.
        let action = if supports_parameters {
            parameter(id, &settings).map(|n| format!("{id}-{n}"))
        } else {
            None
        };
        nodes.push(json!({"id":id,"parent":"tools","kind":"button",
            "props":{"action":action.as_deref().unwrap_or(id),"label":id,"size":"compact"}}));
    }
    Ok(json!({"version":4,"nodes":nodes}).to_string())
}
