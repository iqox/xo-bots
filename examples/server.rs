use std::process::ExitCode;

use xo_bots::Bots;
use xo_server::api::Modules;

#[tokio::main]
async fn main() -> ExitCode {
    xo_server::run(Modules::default().with(Bots::default)).await
}
