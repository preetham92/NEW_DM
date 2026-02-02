use serde_json::{json, Value};
use std::panic;

/// Equivalent of execute_and_log(func, *args)
pub fn execute_and_log<F>(func: F) -> Value
where
    F: FnOnce() -> Value + panic::UnwindSafe,
{
    let result = panic::catch_unwind(func);

    match result {
        Ok(output) => {
            let res = json!({
                "success": true,
                "result": output,
                "output": output
            });
            println!("here is resultr------------->> {}", res);
            res
        }
        Err(err) => {
            let error_msg = if let Some(s) = err.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = err.downcast_ref::<String>() {
                s.clone()
            } else {
                "Unknown panic".to_string()
            };

            let res = json!({
                "success": false,
                "result": {
                    "exception_type": "panic",
                    "exception_value": error_msg,
                    "traceback": []
                }
            });
            println!("here is resultr------------->> {}", res);
            res
        }
    }
}

/// Equivalent of replace_keys_in_nested_dict
pub fn replace_keys_in_nested_dict(
    dict_: &serde_json::Map<String, Value>,
    old_char: &str,
    new_char: &str,
) -> serde_json::Map<String, Value> {
    let mut new_dict = serde_json::Map::new();

    for (key, value) in dict_ {
        let new_key = key.replace(old_char, new_char);
        let new_value = match value {
            Value::Object(map) => {
                Value::Object(replace_keys_in_nested_dict(map, old_char, new_char))
            }
            _ => value.clone(),
        };
        new_dict.insert(new_key, new_value);
    }

    new_dict
}
