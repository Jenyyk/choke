use crate::database::messagebase;
use actix_web::{HttpResponse, Responder, web};
use serde::Deserialize;
use std::collections::HashMap;

type LogState = web::Data<crate::LoggedInState>;

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::resource("/channel")
            .route(web::post().to(create_channel))
            .route(web::get().to(get_channels)),
    );
    cfg.service(
        web::resource("/channel/{channel_name}")
            .route(web::get().to(get_messages))
            .route(web::post().to(post_message)),
    );
}

#[derive(Deserialize)]
struct CreateChannelRequest {
    channel_name: String,
    username: String,
    refresh_token: String,
}
async fn create_channel(data: web::Json<CreateChannelRequest>, state: LogState) -> impl Responder {
    if !state_auth(&state, data.username.clone(), data.refresh_token.clone()) {
        return HttpResponse::Unauthorized().finish();
    }

    if let Err(e) = messagebase::create_channel(&data.channel_name) {
        return HttpResponse::InternalServerError().body(e.to_string());
    };

    HttpResponse::Created().finish()
}

async fn get_channels() -> impl Responder {
    match messagebase::get_channels() {
        Ok(channels) => HttpResponse::Ok().json(channels),
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}

#[derive(Deserialize)]
struct GetMessagesRequest {
    offset: u32,
}
async fn get_messages(
    data: web::Json<GetMessagesRequest>,
    path: web::Path<String>,
) -> impl Responder {
    match messagebase::read_10_messages(path.into_inner(), data.offset) {
        Ok(messages) => HttpResponse::Ok().json(messages),
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}

#[derive(Deserialize)]
struct PostMessageRequest {
    author_name: String,
    text: String,
    refresh_token: String,
}
async fn post_message(
    data: web::Json<PostMessageRequest>,
    path: web::Path<String>,
    state: LogState,
) -> impl Responder {
    if !state_auth(&state, data.author_name.clone(), data.refresh_token.clone()) {
        return HttpResponse::Unauthorized().finish();
    }
    match messagebase::post_message(
        path.into_inner(),
        data.text.clone(),
        data.author_name.clone(),
    ) {
        Ok(_) => HttpResponse::Created().finish(),
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}

fn state_auth<T>(state: &LogState, username: T, token: T) -> bool
where
    T: Into<String>,
{
    match &state.token_map.lock() {
        Ok(map) => {
            if !auth_user(map, username, token) {
                return false;
            }
        }
        _ => return false,
    };
    true
}

fn auth_user<T>(
    map: &HashMap<String, crate::database::userbase::User>,
    username: T,
    token: T,
) -> bool
where
    T: Into<String>,
{
    let username: String = username.into();
    let token: String = token.into();
    map.get(&token)
        .map(|user| user.name == username)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_works() {
        let user = crate::database::userbase::User {
            name: "John Doe".into(),
            password: "1234".into(),
        };

        let mut map: HashMap<String, crate::database::userbase::User> = HashMap::new();
        map.insert("test_token".into(), user);

        // valid auth
        assert!(auth_user(&map, "John Doe", "test_token"));
        // invalid token
        assert!(!auth_user(&map, "John Doe", "invalid_token"));
        // invalid username correct token
        assert!(!auth_user(&map, "Janet Dooee", "test_token"));
    }
}
