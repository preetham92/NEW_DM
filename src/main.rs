use tonic::{transport::Server, Request, Response, Status};
use serde_json::Value;
use tracing::info;

pub mod executor {
    tonic::include_proto!("executor");
}


mod channel_manager;
mod logger;
mod executors;
mod services;

use executor::{
    executor_service_server::{ExecutorService, ExecutorServiceServer},
    ExecutorRequest,
    ExecutorResponse,
};

#[derive(Default)]
struct ExecutorGrpcServer;

#[tonic::async_trait]
impl ExecutorService for ExecutorGrpcServer {
    async fn execute(
        &self,
        request: Request<ExecutorRequest>,
    ) -> Result<Response<ExecutorResponse>, Status> {
        let req = request.into_inner();

        let payload: Value = serde_json::from_str(&req.payload_json)
            .map_err(|e| Status::invalid_argument(e.to_string()))?;

        let result = match req.service_name.as_str() {
            "NEW_DM" | "new_dm" | "new_dialog_manager" => {
                executors::new_dialog_manager::process(payload).await
            }
            _ => Err(format!("Unknown service: {}", req.service_name)),
        };

        match result {
            Ok(res) => Ok(Response::new(ExecutorResponse {
                result_json: res.to_string(),
                success: true,
                error: "".to_string(),
            })),
            Err(err) => Ok(Response::new(ExecutorResponse {
                result_json: "".to_string(),
                success: false,
                error: err,
            })),
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let addr = "0.0.0.0:11002".parse()?;
    let server = ExecutorGrpcServer::default();

    info!("Executor gRPC Server running on {}", addr);

    Server::builder()
        .add_service(ExecutorServiceServer::new(server))
        .serve(addr)
        .await?;

    Ok(())
}
