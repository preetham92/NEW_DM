fn main() {
    println!("cargo::rerun-if-changed=proto/executor.proto");
    
    tonic_build::configure()
        .build_server(true)
        .build_client(true)
        .compile(
            &["proto/executor.proto"],
            &["proto"],
        )
        .expect("Failed to compile proto files");
}
