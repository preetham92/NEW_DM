use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub type FunctionHandler = fn(&Value) -> Pin<Box<dyn Future<Output = Value> + Send + 'static>>;

// Placeholder implementation
pub async fn handle_function(_input: &Value) -> Value {
    Value::Null
}

