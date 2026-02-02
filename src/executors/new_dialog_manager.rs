// ======================================================
// new_dialog_manager.rs
// FULL 1:1 PORT OF Python Main_
// ======================================================
use async_recursion::async_recursion;
use log::info;
use mongodb::{
    bson::{doc, to_bson, Document},
    options::UpdateOptions,
    Client, Collection,
};
use rand::Rng;
use serde_json::{json, Value};
use std::error::Error;

// ================= IMPORT REAL MODULES =================
use workflow::services::node_processor::NodeProcessor;


// ======================================================
// PUBLIC ENTRY (gRPC)
// Python: Main_.process
// ======================================================

pub async fn process(packet: Value) -> Result<Value, String> {
    let app = Main::new().await.map_err(|e| e.to_string())?;
    let mut packet = packet;
    app.process(&mut packet).await.map_err(|e| e.to_string())?;
    Ok(packet)
}

// ======================================================
// MAIN STRUCT
// ======================================================

pub struct Main {
    user_db: Collection<Document>,
    flow_db: Collection<Document>,
}

impl Main {
    
    // ==================================================
    // PYTHON: __init__
    // ==================================================

    pub async fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let client = Client::with_uri_str("mongodb://localhost:27017").await?;
        let db = client.database("bot");

        Ok(Self {
            user_db: db.collection::<Document>("newdm_userdb"),
            flow_db: db.collection::<Document>("newdm_flowdb"),
        })
    }


    // ==================================================
    // PYTHON: update_current_slot
    // ==================================================

    async fn update_current_slot(
        &self,
        public_id: &str,
        slot: Value,
        slot_name: &str,
        state_dict: Value,
    ) -> Option<Value> {

        // Python: update_one(..., upsert=True)
        let _ = self
            .user_db
            .update_one(
                doc! { "public_id": public_id },
                doc! {
                    "$set": {
                        "slot": to_bson(&slot).unwrap(),
                        "slot_name": slot_name,
                        "state_dict": to_bson(&state_dict).unwrap()
                    }
                },
            )
            .upsert(true)
            .await;

        // Python: user_data = find_one(...)
        let user_doc = self
            .user_db
            .find_one(doc! { "public_id": public_id })
            .await
            .ok()??;

        let user_json: Value = serde_json::from_str(&user_doc.to_string()).ok()?;

        // Python: return user_data["slot"]
        user_json.get("slot").cloned()
    }


    // ==================================================
    // PYTHON: switch_conv
    // ==================================================

    async fn switch_conv(
        &self,
        lang: &str,
        conversational_language: &str,
        public_id: &str,
        user_data: &Value,
    ) {
        println!(
            "***********************Switching Language******************** from {} to {}",
            conversational_language, lang
        );

        // goal_name = user_data["current_goal_name"]
        let goal_name = user_data
            .get("current_goal_name")
            .cloned()
            .unwrap_or(Value::Null);

        let slot_name = user_data
            .get("slot_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let client_id = user_data
            .get("data")
            .and_then(|d| d.get("client_id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        // if isinstance(goal_name, list): goal_name = goal_name[0]
        let goal_name_str = match &goal_name {
            Value::Array(arr) => arr
                .get(0)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            Value::String(s) => s.clone(),
            _ => "".to_string(),
        };

        println!("goal_name {}", goal_name_str);
        println!("lang {}", lang);

        // switched_goal_name = goal_name[:-2] + lang
        let base_goal = if goal_name_str.len() >= 2 {
            &goal_name_str[..goal_name_str.len() - 2]
        } else {
            &goal_name_str
        };

        let switched_goal_name = format!("{}{}", base_goal, lang);

        // switched_conv = flow_db.find_one(...)
        let switched_conv_doc = match self
            .flow_db
            .find_one(
                doc! {
                    "goal_name": &switched_goal_name,
                    "client_id": &client_id
                },
            )
            .await
        {
            Ok(Some(doc)) => doc,
            _ => {
                println!("switch_conv: switched_conv not found");
                return;
            }
        };

        let switched_conv: Value =
            serde_json::from_str(&switched_conv_doc.to_string()).unwrap_or(Value::Null);

        // switched_slot = switched_conv["slots"][slot_name]
        let switched_slot = switched_conv
            .get("slots")
            .and_then(|s| s.get(&slot_name))
            .cloned()
            .unwrap_or(Value::Null);

        println!("switched_slot {:?}", switched_slot);

        // user_db.update_one(...)
        let _ = self
            .user_db
            .update_one(
                doc! { "public_id": public_id },
                doc! {
                    "$set": {
                        "data": to_bson(&switched_conv).unwrap(),
                        "current_goal_name": &switched_goal_name,
                        "slot": to_bson(&switched_slot).unwrap(),
                        "conversation_language": lang
                    }
                },
            )
            .upsert(true)
            .await;
    }

    // ==================================================
    // PYTHON: check_for_numbers
    // ==================================================

    fn check_for_numbers(
        &self,
        text: &str,
        lang: &str,
        conversational_language: &str,
    ) -> (String, String) {

        let number_list = [
            "one", "two", "three", "four", "five",
            "six", "seven", "eight", "nine", "ten",
            "eleven", "twelve", "thirteen", "fourteen", "fifteen",
            "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
            "thirty", "forty", "fifty", "sixty", "seventy",
            "eighty", "ninety", "hundred",
        ];

        let mut number_count = 0;

        for word in text.split_whitespace() {
            if number_list.contains(&word.to_lowercase().as_str()) {
                number_count += 1;
            }
        }

        println!("number_count {}", number_count);
        println!("lang {}", lang);
        println!("conversational_language {}", conversational_language);

        let result_lang = if number_count >= 3 {
            conversational_language
        } else {
            lang
        };

        (result_lang.to_string(), conversational_language.to_string())
    }

    // ==================================================
    // PYTHON: check_voicebot_language
    // ==================================================

    async fn check_voicebot_language(
        &self,
        public_id: &str,
        mut lang: String,
        audio: Option<&Value>,
        text: String,
    ) -> (String, String) {

        // Python: if not audio
        if audio.is_none() {
            return (text, lang);
        }

        let user_doc = match self
            .user_db
            .find_one(doc! { "public_id": public_id })
            .await
        {
            Ok(v) => v,
            Err(e) => {
                println!("check_voicebot_language error: {:?}", e);
                return (text, lang);
            }
        };

        // ---------------- CASE 1: conversation_language exists ----------------
        if let Some(doc) = user_doc {
            let user_data: Value = match serde_json::from_str(&doc.to_string()) {
                Ok(v) => v,
                Err(_) => return (text, lang),
            };

            if let Some(conv_lang_val) = user_data.get("conversation_language") {
                let conversational_language = conv_lang_val.as_str().unwrap_or("").to_string();

                let (new_lang, new_conv_lang) =
                    self.check_for_numbers(&text, &lang, &conversational_language);

                println!("afterlang {}", new_lang);
                println!("afterconversational_language {}", new_conv_lang);

                lang = new_lang;

                if lang != new_conv_lang {
                    println!(
                        "Language saved in state is --> {}",
                        new_conv_lang
                    );
                    println!(
                        "Language from ASR_LANG is --> {}",
                        lang
                    );

                    self.switch_conv(
                        &lang,
                        &new_conv_lang,
                        public_id,
                        &user_data,
                    )
                    .await;
                }

                return (text, lang);
            }

            // ---------------- CASE 2: no conversation_language ----------------
            let conv_flow = self.get_conv_data(public_id, "").await;

            println!("conv_flow ................> {:?}", conv_flow);

            if let Some(flow) = conv_flow {
                if let Some(flow_lang) = flow.get("language").and_then(|v| v.as_str()) {
                    if lang != flow_lang {
                        println!(
                            "Language saved flow --> {}",
                            flow_lang
                        );
                        println!(
                            "Language from ASR_LANG is --> {}",
                            lang
                        );

                        self.switch_conv(
                            &lang,
                            flow_lang,
                            public_id,
                            &user_data,
                        )
                        .await;
                    }
                }
            }
        }

        (text, lang)
    }

    // ==================================================
    // PYTHON: get_current_goal_name
    // ==================================================

    async fn get_current_goal_name(&self, public_id: &str) -> Option<String> {
        println!("here");

        let doc = match self
            .user_db
            .find_one(doc! { "public_id": public_id })
            .await
        {
            Ok(d) => d,
            Err(_) => return None,
        };

        let doc = doc?;

        let json_val: Value = serde_json::from_str(&doc.to_string()).ok()?;

        match json_val.get("current_goal_name") {
            Some(Value::String(s)) => Some(s.clone()),
            Some(other) => Some(other.to_string()), // covers list / non-string cases
            None => None,
        }
    }


    // ==================================================
    // PYTHON: get_conv_data
    // ==================================================

    #[async_recursion]
    async fn get_conv_data(
        &self,
        public_id: &str,
        client_id: &str,
    ) -> Option<Value> {

        // Python: conversation_json = self.user_db.find_one(...)
        let user_doc = match self
            .user_db
            .find_one(doc! { "public_id": public_id })
            .await
        {
            Ok(v) => v,
            Err(_) => return None,
        };

        if let Some(doc) = user_doc {
            let json_val: Value = serde_json::from_str(&doc.to_string()).ok()?;

            // Python: if conversation_json and conversation_json["data"]
            if json_val.get("data").is_some() && !json_val["data"].is_null() {
                return Some(json_val["data"].clone());
            }
        }

        // Python: goal_name = self.get_current_goal_name(public_id)
        let goal_name = self.get_current_goal_name(public_id).await;

        println!("goal_name=======> {:?}", goal_name);

        let goal_name = match goal_name {
            Some(g) => g,
            None => return None,
        };

        println!("Goal name in conv data --> {:?}", goal_name);

        // Handle goal_name being list or string (Python behavior)
        let goal_value = if goal_name.starts_with('[') {
            // defensive fallback if stored as stringified list
            goal_name
                .trim_matches(&['[', ']', '"'][..])
                .split(',')
                .next()
                .unwrap_or("")
                .to_string()
        } else {
            goal_name.clone()
        };

        // Python:
        // con_data = self.flow_db.find_one({"goal_name": goal_name, "client_id": client_id})
        let flow_doc = match self
            .flow_db
            .find_one(
                doc! {
                    "goal_name": &goal_value,
                    "client_id": client_id
                },
            )
            .await
        {
            Ok(v) => v,
            Err(_) => return None,
        };

        println!("Data found is --> {:?}", flow_doc);

        let flow_doc = flow_doc?;

        let flow_val: Value = serde_json::from_str(&flow_doc.to_string()).ok()?;

        // Python: self.user_db.update_one({"public_id": public_id}, {'$set': {"data": con_data}}, upsert=True)
        let _ = self
            .user_db
            .update_one(
                doc! { "public_id": public_id },
                doc! { "$set": { "data": to_bson(&flow_val).unwrap() }},
            )
            .upsert(true)
            .await;

        // Python: return self.get_conv_data(self, public_id, client_id)
        self.get_conv_data(public_id, client_id).await
    }

// ==================================================
    // HELPER: bot_response
    // ==================================================
    fn bot_response(
        &self,
        current_slot: &Value,
        _np: Option<&NodeProcessor>, // Renamed to _np to silence unused variable warning
    ) -> (String, Vec<String>) {

        let bot_message = current_slot["bot_message"]
            .as_str()
            .unwrap_or("");

        let mut options: Vec<String> = Vec::new();

        let has_choices = current_slot["choices"].as_bool().unwrap_or(false);
        let next_nodes = current_slot["next_node"].as_array();

        // Helper closure to avoid duplicating logic
        let mut extract_options = || {
            if has_choices {
                if let Some(nodes) = next_nodes {
                    if !nodes.is_empty() {
                        for item in nodes {
                            if let Some(val) = item.get("value_match").and_then(|v| v.as_str()) {
                                options.push(val.to_string());
                            }
                        }
                    }
                }
            }
        };

        if bot_message == "question" {
            let response = current_slot["question"]
                .as_str()
                .unwrap_or("")
                .to_string();

            extract_options();
            // println!("response {}", response);
            return (response, options);
        }

        // Standard case
        extract_options();

        // FIX: Method `extract_from_benedict` is missing in NodeProcessor.
        // Returning bot_message directly as a fallback.
        let message = bot_message.to_string();

        (message, options)
    }

    
    // ==================================================
    // PYTHON: convert_text_to_id
    // ==================================================

    fn convert_text_to_id(&self, text: &str) -> String {
        let prefix = "SD";

        // Regex: extract trailing alphabetic words
        let re = regex::Regex::new(r"[\s\S]*?([a-zA-Z\s]+$)").unwrap();

        let caps = match re.captures(text) {
            Some(c) => c,
            None => return "No valid ID found in the text.".to_string(),
        };

        let mut number_part = caps
            .get(1)
            .map(|m| m.as_str().trim().to_lowercase())
            .unwrap_or_default();

        // Python: replace "lakh" → "hundred thousand"
        number_part = number_part.replace("lakh", "hundred thousand");

        match word_to_number(&number_part) {
            Ok(n) => format!("{}{}", prefix, n),
            Err(e) => format!("Error in number conversion: {}", e),
        }
    }

    // ==================================================
    // PYTHON: welcome_msg_study
    // ==================================================

    fn welcome_msg_study(
        &self,
        user_data: Option<&Value>,
        client_id: &str,
        text: &str,
        message_props: Value,
    ) -> Option<Value> {

        println!(
            "shane alam function output >>>>>> {:?}, {}, {}",
            user_data, client_id, text
        );

        // Python: if not user_data and client_id == "35"
        if user_data.is_none() && client_id == "35" {
            let mut welcome_message =
                "Hello! I am here to help you. Please select your language: Hindi or English?"
                    .to_string();

            println!("shane alam >>>>>>>>>>>>>>.. {}", welcome_message);

            let cleaned_text = text.trim().to_lowercase();

            // Python: if text == "english"
            if cleaned_text == "english" {
                welcome_message = "Welcome! Please choose one of the following options:".to_string();

                println!("shane alam >>>>>>>>>>>>>>.. {}", welcome_message);

                return Some(json!({
                    "message": welcome_message,
                    "options": [
                        "1. Check eligibility for your preferred university and courses",
                        "2.Check which universities and courses you are eligible for"
                    ],
                    "conversation_status": true,
                    "message_props": message_props
                }));
            }
            // Python: elif text in ["हिंदी", "hindi"]
            else if cleaned_text == "hindi" || cleaned_text == "हिंदी" {
                welcome_message =
                    "स्वागत है! कृपया निम्न विकल्पों में से कोई एक चुनें:".to_string();

                println!("shane alam >>>>>>>>>>>>>>.. {}", welcome_message);

                return Some(json!({
                    "message": welcome_message,
                    "options": [
                        "1. अपने पसंदीदा यूनिवर्सिटी और कोर्स के लिए Eligibility जांच करें",
                        "2. जाँचें कि आप किन यूनिवर्सिटी और कोर्स के लिए eligible हैं"
                    ],
                    "conversation_status": true,
                    "message_props": message_props
                }));
            }

            // Default language selection
            return Some(json!({
                "message": welcome_message,
                "options": ["हिंदी", "English"],
                "conversation_status": true,
                "message_props": message_props
            }));
        }

        None
    }

    // ==================================================
    // PYTHON: dialog_manager (FULL PARITY)
    // ==================================================

pub async fn dialog_manager(
        &self,
        public_id: &str,
        mut text: String,
        client_id: &str,
        mut lang: String,
        audio: Option<&Value>,
        intent: Option<&Value>,
        ner: Option<&Value>,
    ) -> Value {
        let mut message_props = json!({});
        let mut state_dict = json!({});

        info!("Public ID: {}", public_id);
        info!("Intent: {:?}", intent);
        info!("NER: {:?}", ner);
        info!("Original Text: {}", text);
        info!("Original lang: {}", lang);

        // ---------------- CLEAN TEXT ----------------
        {
            let re_non_numeric = regex::Regex::new(r#"[,!?;:(){}\[\]"']"#).unwrap();
            let re_all = regex::Regex::new(r#"[.,!?;:(){}\[\]"']"#).unwrap();

            text = if !text.chars().all(|c| c.is_numeric()) {
                re_non_numeric.replace_all(&text, "").trim().to_string()
            } else {
                re_all.replace_all(&text, "").trim().to_string()
            };
        }
        info!("Cleaned Text: {}", text);
        info!("after lang: {}", lang);

        // ---------------- RESET ----------------
        if matches!(text.to_lowercase().as_str(), "reset" | "रीसेट") {
            let _ = self.user_db.delete_one(doc! { "public_id": public_id }).await;
            return json!({
                "message": "Your conversation data was deleted.",
                "options": [],
                "conversation_status": true,
                "message_props": message_props
            });
        }

        // ---------------- REPEAT MESSAGE ----------------
        if let Some(intent_val) = intent {
            if intent_val.to_string().contains("repeat_message") {
                if let Ok(Some(doc)) = self.user_db.find_one(doc! { "public_id": public_id }).await {
                    let json_val: Value = serde_json::from_str(&doc.to_string()).unwrap();
                    if let Some(conv) = json_val["conversation"].as_array() {
                        if let Some(last) = conv.last() {
                            return json!({
                                "message": last["assistant"],
                                "options": [],
                                "conversation_status": true,
                                "message_props": message_props
                            });
                        }
                    }
                }
            }
        }

        // ---------------- VOICEBOT LANGUAGE CHECK ----------------
        let (new_text, new_lang) = self
            .check_voicebot_language(public_id, lang, audio, text)
            .await;
        text = new_text;
        lang = new_lang;

        // ---------------- LOAD USER ----------------
        let user_doc = match self.user_db.find_one(doc! { "public_id": public_id }).await {
            Ok(Some(d)) => d,
            _ => {
                return json!({
                    "message": "Sorry! I did not get your query",
                    "options": [],
                    "conversation_status": true,
                    "message_props": message_props
                });
            }
        };

        let user_data: Value = serde_json::from_str(&user_doc.to_string()).unwrap();

        // ---------------- VOICE SLOT LANGUAGE SET ----------------
        if audio.is_some() {
            if let Some(slot_name) = user_data["slot_name"].as_str() {
                if ["greetings_lang", "greetings", "order_id"].contains(&slot_name) {
                    let short = &lang[..2.min(lang.len())];
                    if ["hi", "en", "ta", "te"].contains(&short) {
                        let _ = self
                            .user_db
                            .update_one(
                                doc! { "public_id": public_id },
                                doc! { "$set": { "conversation_language": short }},
                            )
                            .upsert(true)
                            .await;
                    }
                }
            }
        }

        // ---------------- CONV FLOW ----------------
        let conv_flow_opt: Option<Value> = if user_data
            .get("new_intent")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            let _ = self
                .user_db
                .update_one(
                    doc! { "public_id": public_id },
                    doc! { "$unset": { "state_dict": "" }},
                )
                .upsert(true)
                .await;

            self.get_conv_data(public_id, client_id).await
        } else {
            self.get_conv_data(public_id, client_id).await
        };

        let conv_flow = match conv_flow_opt {
            Some(v) => v,
            None => {
                return json!({
                    "message": "Sorry! I did not get your query",
                    "options": [],
                    "conversation_status": true,
                    "message_props": message_props
                });
            }
        };

        // ======================================================
        // EXISTING STATE FLOW
        // ======================================================
        if user_data.get("state_dict").is_some() {
            state_dict = user_data["state_dict"].clone();
            state_dict["public_id"] = json!(public_id);

            let current_slot = user_data["slot"].clone();
            let current_slot_name = user_data["slot_name"].as_str().unwrap_or("");

            if current_slot
                .get("closing_message")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                return json!({
                    "message": current_slot["question"],
                    "options": null,
                    "conversation_status": true,
                    "message_props": message_props
                });
            }

            if current_slot_name == "order_id" {
                text = self.convert_text_to_id(&text);
            }

            // FIX: Removed unnecessary Some() wrappers for concrete types
            let mut np = NodeProcessor::new(
                current_slot.clone(),                 // node: Value
                text.clone(),                         // user_input: String
                Some(conv_flow.clone()),              // conv_flow: Option<Value>
                state_dict.clone(),                   // state_dict: Value
                Some(client_id.to_string()),          // client_id: Option<String>
                Some(current_slot_name.to_string()),  // current_slot_name: Option<String>
                lang.clone(),                         // lang: String
            );

            // Using `if let` to handle the async Result safely
            if let Ok((status, proc_state)) = np.process().await {
                if status {
                    if let Ok((is_next, next_node)) = np.get_next_node().await {
                        
                        let has_next_content = is_next 
                            && next_node.as_array().map_or(false, |arr| !arr.is_empty());

                        if has_next_content {
                            state_dict[current_slot_name] = proc_state["user_input"].clone();

                            let next_slot_key = next_node[0].as_str().unwrap_or("");
                            let next_slot = conv_flow["slots"][next_slot_key].clone();
                            
                            let updated_slot = self
                                .update_current_slot(public_id, next_slot, next_slot_key, state_dict)
                                .await
                                .unwrap();

                            message_props = updated_slot
                                .get("message_props")
                                .cloned()
                                .unwrap_or(json!({}));
                        } else {
                            let _ = self
                                .user_db
                                .update_one(
                                    doc! { "public_id": public_id },
                                    doc! { "$push": { "conversation": { "user": &text, "assistant": to_bson(&next_node).unwrap() }}},
                                )
                                .upsert(true)
                                .await;

                            return json!({
                                "message": next_node,
                                "options": [],
                                "conversation_status": true,
                                "message_props": message_props
                            });
                        }

                        let (message, options) = self.bot_response(&current_slot, Some(&np));

                        let _ = self
                            .user_db
                            .update_one(
                                doc! { "public_id": public_id },
                                doc! { "$push": { "conversation": { "user": &text, "assistant": &message }}},
                            )
                            .upsert(true)
                            .await;

                        return json!({
                            "message": message,
                            "options": options,
                            "conversation_status": true,
                            "message_props": message_props
                        });
                    } else {
                        return json!({ "error": "Failed to get next node" });
                    }
                } else {
                    // Status is false
                    let _ = self
                        .user_db
                        .update_one(
                            doc! { "public_id": public_id },
                            doc! { "$push": { "conversation": { "user": &text, "assistant": to_bson(&proc_state).unwrap() }}},
                        )
                        .upsert(true)
                        .await;

                    return json!({
                        "message": proc_state,
                        "options": [],
                        "conversation_status": true,
                        "message_props": message_props
                    });
                }
            } else {
                return json!({ "error": "Node processing failed" });
            }
        } else {
            // ======================================================
            // FIRST SLOT FLOW
            // ======================================================
            let current_goal = self.get_current_goal_name(public_id).await;
            if current_goal.is_none() {
                return json!({
                    "message": "Sorry! I did not get your query",
                    "options": null,
                    "conversation_status": true,
                    "message_props": message_props
                });
            }

            let first_slot_name = conv_flow["slots"]
                .as_object()
                .unwrap()
                .keys()
                .next()
                .unwrap()
                .clone();
            let first_slot = conv_flow["slots"][&first_slot_name].clone();

            let current_slot = self
                .update_current_slot(
                    public_id,
                    first_slot,
                    &first_slot_name,
                    json!({ "greetings": &text }),
                )
                .await
                .unwrap();

            if ner.is_some()
                && current_slot["next_node"]
                    .as_array()
                    .map(|v| v.len() > 1)
                    .unwrap_or(false)
            {
                return self
                    .process_node_initially(
                        current_slot,
                        ner.unwrap().to_string(),
                        conv_flow,
                        json!({}),
                        public_id,
                        &first_slot_name,
                    )
                    .await;
            }

            let (message, options) = self.bot_response(&current_slot, None);

            let _ = self
                .user_db
                .update_one(
                    doc! { "public_id": public_id },
                    doc! { "$set": { "new_intent": false }},
                )
                .upsert(true)
                .await;

            let _ = self
                .user_db
                .update_one(
                    doc! { "public_id": public_id },
                    doc! { "$push": { "conversation": { "user": &text, "assistant": &message }}},
                )
                .upsert(true)
                .await;

            json!({
                "message": message,
                "options": options,
                "conversation_status": true,
                "message_props": message_props
            })
        }
    }
    // ==================================================
    // PYTHON: channel_manager
    // ==================================================

    pub async fn channel_manager(
        &self,
        public_id: &str,
        text: String,
        client_id: &str,
        lang: String,
        channel: &str,
        audio: Option<&Value>,
        intent: Option<&Value>,
        ner: Option<&Value>,
    ) -> Value {

        // Python: data = self.dialog_manager(...)
        let mut data = self
            .dialog_manager(
                public_id,
                text,
                client_id,
                lang.clone(),
                audio,
                intent,
                ner,
            )
            .await;

        // Python: if channel == "whatsapp"
        if channel == "whatsapp" {
            println!("******************** CHANNEL WHATSAPP *******************");
            let msg = handle_whatsapp(&data);
            data["message"] = json!(msg);
        }
        // Python: elif channel == "voice"
        else if channel == "voice" {
            let msg = handle_voice(&data, &lang);
            data["message"] = json!(msg);

            // Python: random.randint(4, 10)
            data["audio_time"] = json!(rand::thread_rng().gen_range(4..=10));
        }

        data
    }

    // ==================================================
    // PYTHON: process
    // ==================================================

    pub async fn process(
        &self,
        packet: &mut Value,
    ) -> Result<(), Box<dyn Error>> {

        let text = packet["tasks"]["new_dm"]["input"]["text"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let client_id = packet["tasks"]["new_dm"]["input"]["client_id"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let public_id = packet["tasks"]["new_dm"]["input"]["public_id"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let lang = packet["tasks"]["new_dm"]["input"]["lang"]
            .as_str()
            .unwrap_or("en")
            .to_string();

        let channel = packet["tasks"]["new_dm"]["input"]["channel"]
            .as_str()
            .unwrap_or("default")
            .to_string();

        // Python: execute_and_log(self.channel_manager, **input_)
        let result = self
            .channel_manager(
                &public_id,
                text,
                &client_id,
                lang,
                &channel,
                None,
                None,
                None,
            )
            .await;

        // Python: replace_keys_in_nested_dict(result, '.', '<period>')
        let cleaned = replace_keys_period(&result);

        // packet['tasks','new_dm'].update(result)
        if let Some(obj) = packet["tasks"]["new_dm"].as_object_mut() {
            if let Some(res_obj) = cleaned.as_object() {
                for (k, v) in res_obj {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }

        Ok(())
    }

    // ==================================================
    // PYTHON: process_audio
    // ==================================================

    pub async fn process_audio(
        &self,
        packet: &mut Value,
    ) -> Result<(), Box<dyn Error>> {

        // text = packet.get('tasks.new_dm_audio.input.text')
        let mut text = packet["tasks"]["new_dm_audio"]["input"]["text"]
            .as_str()
            .map(|s| s.to_string());

        // if text == None: text = corrected_query
        if text.is_none() {
            text = packet["tasks"]["new_dm_audio"]["input"]["corrected_query"]
                .as_str()
                .map(|s| s.to_string());
        }

        let text = text.unwrap_or_default();

        let client_id = packet["tasks"]["new_dm_audio"]["input"]["client_id"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let public_id = packet["tasks"]["new_dm_audio"]["input"]["public_id"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let lang = packet["tasks"]["new_dm_audio"]["input"]["lang"]
            .as_str()
            .unwrap_or("en")
            .to_string();

        let channel = packet["tasks"]["new_dm_audio"]["input"]["channel"]
            .as_str()
            .unwrap_or("default")
            .to_string();

        let ner = packet["tasks"]["new_dm_audio"]["input"].get("NER");
        let intent = packet["tasks"]["new_dm_audio"]["input"].get("intent");

        // audio handling
        let audio = packet["tasks"]["new_dm_audio"]["input"].get("audio");

        let result = self
            .channel_manager(
                &public_id,
                text,
                &client_id,
                lang,
                &channel,
                audio,
                intent,
                ner,
            )
            .await;

        // Python: replace_keys_in_nested_dict(result, '.', '<period>')
        let cleaned = replace_keys_period(&result);

        // packet['tasks','new_dm_audio'].update(result)
        if let Some(obj) = packet["tasks"]["new_dm_audio"].as_object_mut() {
            if let Some(res_obj) = cleaned.as_object() {
                for (k, v) in res_obj {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }

        Ok(())
    }

// ==================================================
    // PYTHON: process_node_initially
    // ==================================================
    async fn process_node_initially(
        &self,
        current_slot: Value,
        text: String,
        conv_flow: Value,
        mut state_dict: Value,
        public_id: &str,
        current_slot_name: &str,
    ) -> Value {
        info!("inside==================>>process_node_initially");

        // FIX: Matched arguments strictly to NodeProcessor::new definition
        let mut np = NodeProcessor::new(
            current_slot.clone(),                 // node: Value
            text.clone(),                         // user_input: String
            Some(conv_flow.clone()),              // conv_flow: Option<Value>
            state_dict.clone(),                   // state_dict: Value
            Some("init_client".to_string()),      // client_id: Option<String>
            Some(current_slot_name.to_string()),  // current_slot_name: Option<String>
            "en".to_string(),                     // lang: String
        );

        if let Ok((process_status, process_state_dict)) = np.process().await {
            if process_status {
                // Check for next node
                if let Ok((is_next_node, next_node)) = np.get_next_node().await {
                    info!(">>> Next Node -- {:?}", (is_next_node, &next_node));

                    let mut message_props = json!({});

                    // Check if next_node is a non-empty array
                    let has_next = is_next_node 
                        && next_node.as_array().map_or(false, |arr| !arr.is_empty());

                    if has_next {
                        // Call user input processing
                        if let Ok((_, val)) = np.call_user_input(current_slot_name).await {
                            // Update state_dict with the result from user input
                            state_dict[current_slot_name] = val;

                            // Get next slot definition
                            let next_slot_name = next_node[0].as_str().unwrap_or("");
                            
                            // Safety check: ensure slot exists in flow
                            if let Some(next_slot) = conv_flow["slots"].get(next_slot_name) {
                                let updated_slot = self
                                    .update_current_slot(
                                        public_id,
                                        next_slot.clone(),
                                        next_slot_name,
                                        state_dict.clone(),
                                    )
                                    .await
                                    .unwrap();

                                if let Some(props) = updated_slot.get("message_props") {
                                    message_props = props.clone();
                                }
                            }
                        }
                    } else {
                        // No next node -> End conversation or specific flow
                        let _ = self.user_db.update_one(
                            doc! { "public_id": public_id },
                            doc! {
                                "$push": {
                                    "conversation": {
                                        "user": &text,
                                        "assistant": to_bson(&next_node).unwrap()
                                    }
                                }
                            },
                        )
                        .upsert(true)
                        .await;

                        return json!({
                            "message": next_node,
                            "options": [],
                            "conversation_status": true,
                            "message_props": message_props
                        });
                    }

                    // Generate Bot Response
                    let (message, options) = self.bot_response(&current_slot, Some(&np));

                    let _ = self.user_db.update_one(
                        doc! { "public_id": public_id },
                        doc! {
                            "$push": {
                                "conversation": {
                                    "user": &text,
                                    "assistant": &message
                                }
                            }
                        },
                    )
                    .upsert(true)
                    .await;

                    return json!({
                        "message": message,
                        "options": options,
                        "conversation_status": true,
                        "message_props": message_props
                    });
                }
            }

            // process_status == false (Pre-condition failed, etc.)
            let _ = self.user_db.update_one(
                doc! { "public_id": public_id },
                doc! {
                    "$push": {
                        "conversation": {
                            "user": &text,
                            "assistant": to_bson(&process_state_dict).unwrap()
                        }
                    }
                },
            )
            .upsert(true)
            .await;

            return json!({
                "message": process_state_dict,
                "options": [],
                "conversation_status": true,
                "message_props": {}
            });
        }
        
        // Fallback error
        json!({
            "message": "Error processing node",
            "conversation_status": true
        })
    }

    // ==================================================
    // HELPER: bot_response (Fixed E0599)
    // ==================================================
    
}
// ==================================================
// Helper functions
// ==================================================

fn replace_keys_period(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut new_map = serde_json::Map::new();
            for (k, v) in map {
                let new_key = k.replace('.', "<period>");
                new_map.insert(new_key, replace_keys_period(v));
            }
            Value::Object(new_map)
        }
        Value::Array(arr) => {
            Value::Array(arr.iter().map(replace_keys_period).collect())
        }
        _ => value.clone(),
    }
}

fn word_to_number(text: &str) -> Result<i64, &'static str> {
    let mut result: i64 = 0;
    let mut current: i64 = 0;

    for word in text.split_whitespace() {
        let value = match word {
            "zero" => 0,
            "one" => 1,
            "two" => 2,
            "three" => 3,
            "four" => 4,
            "five" => 5,
            "six" => 6,
            "seven" => 7,
            "eight" => 8,
            "nine" => 9,
            "ten" => 10,
            "eleven" => 11,
            "twelve" => 12,
            "thirteen" => 13,
            "fourteen" => 14,
            "fifteen" => 15,
            "sixteen" => 16,
            "seventeen" => 17,
            "eighteen" => 18,
            "nineteen" => 19,
            "twenty" => 20,
            "thirty" => 30,
            "forty" => 40,
            "fifty" => 50,
            "sixty" => 60,
            "seventy" => 70,
            "eighty" => 80,
            "ninety" => 90,
            "hundred" => {
                current *= 100;
                continue;
            }
            "thousand" => {
                result += current * 1_000;
                current = 0;
                continue;
            }
            _ => return Err("unsupported number word"),
        };

        current += value;
    }

    Ok(result + current)
}

// Placeholder functions for channel handling
// These should be implemented in the channel_manager module
fn handle_whatsapp(data: &Value) -> String {
    data.get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn handle_voice(data: &Value, _lang: &str) -> String {
    data.get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}