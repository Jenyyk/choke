mod api;
mod database;

use actix_web::{App, HttpResponse, HttpServer, Responder, get, web};
use database::userbase;
use std::collections::HashMap;
use std::sync::Mutex;

struct LoggedInState {
    token_map: Mutex<HashMap<String, userbase::User>>,
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let logged_in_state = web::Data::new(LoggedInState {
        token_map: Mutex::new(HashMap::new()),
    });

    HttpServer::new(move || {
        App::new()
            .app_data(logged_in_state.clone())
            .service(online_check)
            .configure(api::user::config)
            .configure(api::message::config)
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await
}

#[get("/online")]
async fn online_check() -> impl Responder {
    HttpResponse::Ok().body("Online!")
}
