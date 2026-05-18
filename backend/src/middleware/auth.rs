use axum::{
    extract::Request,
    http::{header, StatusCode},
    middleware::Next,
    response::IntoResponse,
    Json,
};
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde_json::json;
use std::env;

use crate::models::user::Claims;

pub async fn auth_middleware(
    mut req: Request,
    next: Next,
) -> Result<impl IntoResponse, StatusCode> {
    // 1. Ищем заголовок Authorization в запросе
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|header| header.to_str().ok());

    let auth_header = match auth_header {
        Some(header) => header,
        None => return Err(StatusCode::UNAUTHORIZED),
    };

    // 2. Проверяем правильный ли формат (должно быть "Bearer <token>")
    if !auth_header.starts_with("Bearer ") {
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Отрезаем слово "Bearer " и берем сам токен
    let token = &auth_header[7..];
    let secret = env::var("JWT_SECRET").expect("JWT_SECRET must be set");

    // 3. Расшифровываем токен и проверяем криптографическую подпись
    let token_data = match decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_ref()),
        &Validation::default(),
    ) {
        Ok(data) => data,
        Err(_) => return Err(StatusCode::UNAUTHORIZED), // Подпись неверная или токен просрочен
    };

    // 4. ГЕНИАЛЬНАЯ ФИШКА AXUM: Extensions (Расширения)
    // Мы кладем расшифрованные данные пользователя в "карман" запроса.
    // Теперь любая функция, к которой пойдет этот запрос дальше, сможет
    // достать оттуда ID пользователя, не обращаясь к базе данных!
    req.extensions_mut().insert(token_data.claims);

    // 5. Пропускаем запрос дальше к бизнес-логике
    Ok(next.run(req).await)
}
