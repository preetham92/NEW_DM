use serde_json::{json, Value};

/// Equivalent of handle_whatsapp(input_dict)
pub fn handle_whatsapp(input_dict: &Value) -> Value {
    let options = input_dict
        .get("options")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_else(Vec::new);

    let message = input_dict
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let message_props = input_dict.get("message_props");

    let mut data = json!({
        "messaging_product": "whatsapp"
    });

    let mut render_buttons = false;
    let mut render_list = false;
    let mut option_list = String::new();

    if !options.is_empty() {
        render_buttons = options.len() <= 3;
        render_list = options.len() <= 10;

        for (i, option) in options.iter().enumerate() {
            let opt = option.as_str().unwrap_or("");
            option_list.push_str(&format!("\n{}. {}", i + 1, opt));

            if opt.len() > 20 {
                render_buttons = false;
                render_list = false;
            }
        }
    }

    let mut interactive_data = json!({
        "body": {
            "text": message
        }
    });

    // Document message
    if let Some(props) = message_props {
        if props.get("message_type") == Some(&json!("document")) {
            data["type"] = json!("document");

            if let Some(path) = props.get("path") {
                data["document"] = json!({
                    "filename": path,
                    "caption": message
                });
            } else if let Some(url) = props.get("url") {
                data["document"] = json!({
                    "link": url,
                    "caption": message,
                    "filename": props.get("filename")
                });
            }
            return data;
        }
    }

    // Buttons
    if render_buttons {
        interactive_data["type"] = json!("button");
        interactive_data["action"] = json!({
            "buttons": options.iter().enumerate().map(|(i, opt)| {
                json!({
                    "type": "reply",
                    "reply": {
                        "id": format!("option_{}", i + 1),
                        "title": opt
                    }
                })
            }).collect::<Vec<_>>()
        });
    }
    // List
    else if render_list {
        interactive_data["type"] = json!("list");
        interactive_data["action"] = json!({
            "button": "Choose an option",
            "sections": [{
                "title": "Options",
                "rows": options.iter().enumerate().map(|(i, opt)| {
                    json!({
                        "id": format!("option_{}", i + 1),
                        "title": opt
                    })
                }).collect::<Vec<_>>()
            }]
        });
    }
    // Link
    else if let Some(props) = message_props {
        if props.get("message_type") == Some(&json!("link")) {
            interactive_data["type"] = json!("cta_url");
            interactive_data["action"] = json!({
                "name": "cta_url",
                "parameters": {
                    "display_text": "Link",
                    "url": props.get("url")
                }
            });
        } else {
            interactive_data = json!(false);
        }
    } else {
        interactive_data = json!(false);
    }

    if interactive_data != json!(false) {
        if let Some(props) = message_props {
            if props.get("message_type") == Some(&json!("image")) {
                interactive_data["header"] = json!({
                    "type": "image",
                    "image": {
                        "link": props.get("url")
                    }
                });
            }

            if let Some(footer) = props.get("footer") {
                interactive_data["footer"] = json!({ "text": footer });
            }
        }

        data["type"] = json!("interactive");
        data["interactive"] = interactive_data;
    } else {
        data["type"] = json!("text");
        data["text"] = json!({
            "body": format!("{}\n{}", message, option_list)
        });
    }

    // Explicit list override
    if let Some(props) = message_props {
        if props.get("message_type") == Some(&json!("list")) {
            let mut list_data = json!({
                "body": { "text": message },
                "type": "list",
                "action": props.get("action")
            });

            if let Some(footer) = props.get("footer") {
                list_data["footer"] = json!({ "text": footer });
            }

            data["type"] = json!("interactive");
            data["interactive"] = list_data;
        }
    }

    data
}

// ---------------- VOICE ----------------

pub const VOICEBOT_ERRORS: &[(&str, &str)] = &[
    ("en", "Sorry! I didn't understood what you said can u please repeat again .?"),
    ("hi", "क्षमा करें मुझे समझ नहीं आया कि आपने क्या कहा, आप क्या दोहरा सकते हैं?")
];

pub fn handle_voice(input_dict: &Value, lang: &str) -> String {
    let options = input_dict
        .get("options")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_else(Vec::new);

    let message = input_dict
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if message == "Sorry! I did not get your query" {
        return VOICEBOT_ERRORS
            .iter()
            .find(|(l, _)| *l == lang)
            .map(|(_, msg)| msg.to_string())
            .unwrap_or_else(|| message);
    }

    if options.len() > 1 {
        format!("{} ", message)
    } else {
        message
    }
}
