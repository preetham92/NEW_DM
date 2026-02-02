use tonic::Request;

pub mod executor {
    tonic::include_proto!("executor");
}

use executor::executor_service_client::ExecutorServiceClient;
use executor::ExecutorRequest;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {

    let mut client =
        ExecutorServiceClient::connect("http://127.0.0.1:11002").await?;

    let payload = r#"{
        "tasks": {
            "new_dm": {
                "input": {
                    "text": "hi",
                    "public_id": "test",
                    "client_id": "1",
                    "lang": "en",
                    "channel": "default"
                }
            }
        }
    }"#;

    let request = Request::new(ExecutorRequest {
        service_name: "NEW_DM".to_string(),
        payload_json: payload.to_string(),
    });

    let response = client.execute(request).await?;

    println!("RESPONSE = {:?}", response.into_inner());

    Ok(())
}
