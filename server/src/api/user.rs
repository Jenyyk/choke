use crate::database::userbase;
use actix_web::{HttpResponse, Responder, web};
use uuid::Uuid;

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/user")
            .service(web::resource("/login").route(web::post().to(login)))
            .service(web::resource("/register").route(web::post().to(register))),
    );
}

async fn register(data: web::Json<userbase::User>) -> impl Responder {
    let name = data.name.clone();
    let password = data.password.clone();

    match userbase::get_user_by_username(&name) {
        Ok(Some(_)) => HttpResponse::Conflict().body("Username already exists"),
        Err(e) => HttpResponse::InternalServerError().body(format!("Database query error: {e:?}")),
        Ok(None) => match userbase::add_user(name, password) {
            Ok(_) => HttpResponse::Created().body("User created"),
            Err(e) => {
                HttpResponse::InternalServerError().body(format!("Database write error: {e:?}"))
            }
        },
    }
}

async fn login(
    data: web::Json<userbase::User>,
    state: web::Data<crate::LoggedInState>,
) -> impl Responder {
    let user = userbase::get_user_by_username(data.name.clone()).unwrap();
    if user.is_none() {
        return HttpResponse::Unauthorized().body("");
    }
    // safe unwrap here
    let some_user = user.unwrap();
    if some_user.password != data.password {
        return HttpResponse::Unauthorized().body("");
    }
    let uuid = Uuid::new_v4().to_string();
    let mut token_map = state.token_map.lock().unwrap();
    token_map.insert(uuid.clone(), some_user);
    HttpResponse::Ok().body(uuid)
}
