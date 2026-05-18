use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    Extension, // Обязательно для функции me
    Json,
};
use serde_json::json;
use sqlx::PgPool;
use std::env;

// Импорты Argon2
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
    Argon2, PasswordHash, PasswordVerifier,
};

// Импорты для JWT и времени
use chrono::{Duration, Utc};
use jsonwebtoken::{encode, EncodingKey, Header};

// Подключаем наши структуры из моделей, ВКЛЮЧАЯ Claims
use crate::models::user::{AuthResponse, Claims, LoginRequest, RegisterRequest, UserRole};

// Функция-хэндлер для регистрации.
pub async fn register(
    State(pool): State<PgPool>,
    Json(payload): Json<RegisterRequest>,
) -> impl IntoResponse {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();

    let password_hash = match argon2.hash_password(payload.password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка при хешировании пароля"})),
            )
                .into_response();
        }
    };

    let query_result = sqlx::query!(
        r#"
        INSERT INTO users (login, password_hash, role)
        VALUES ($1, $2, $3)
        RETURNING id
        "#,
        payload.login,
        password_hash,
        payload.role as _
    )
    .fetch_one(&pool)
    .await;

    match query_result {
        Ok(record) => {
            let response = json!({
                "message": "Пользователь успешно зарегистрирован",
                "user_id": record.id
            });
            (StatusCode::CREATED, Json(response)).into_response()
        }
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
            let response = json!({"error": "Пользователь с таким логином уже существует"});
            (StatusCode::CONFLICT, Json(response)).into_response()
        }
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            let response = json!({"error": "Внутренняя ошибка сервера"});
            (StatusCode::INTERNAL_SERVER_ERROR, Json(response)).into_response()
        }
    }
}

// Функция-хэндлер для входа
pub async fn login(
    State(pool): State<PgPool>,
    Json(payload): Json<LoginRequest>,
) -> impl IntoResponse {
    let record = match sqlx::query!(
        r#"
        SELECT id, password_hash, role AS "role: UserRole" 
        FROM users 
        WHERE login = $1
        "#,
        payload.login
    )
    .fetch_optional(&pool)
    .await
    {
        Ok(Some(row)) => row,
        Ok(None) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": "Неверный логин или пароль"})),
            )
                .into_response();
        }
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка сервера"})),
            )
                .into_response();
        }
    };

    let parsed_hash = PasswordHash::new(&record.password_hash).unwrap();

    if Argon2::default()
        .verify_password(payload.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "Неверный логин или пароль"})),
        )
            .into_response();
    }

    let expiration = Utc::now()
        .checked_add_signed(Duration::hours(24))
        .expect("valid timestamp")
        .timestamp() as usize;

    // ИСПОЛЬЗУЕМ СТРУКТУРУ CLAIMS, А НЕ JSON!
    let claims = Claims {
        sub: record.id.to_string(),
        role: serde_json::to_string(&record.role)
            .unwrap()
            .replace("\"", ""),
        exp: expiration,
    };

    let secret = env::var("JWT_SECRET").expect("JWT_SECRET must be set in .env");

    let token = match encode(
        &Header::default(),
        &claims, // Передаем структуру
        &EncodingKey::from_secret(secret.as_ref()),
    ) {
        Ok(t) => t,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка генерации токена"})),
            )
                .into_response()
        }
    };

    (StatusCode::OK, Json(AuthResponse { token })).into_response()
}

// Защищенный маршрут
pub async fn me(Extension(claims): Extension<Claims>) -> impl IntoResponse {
    Json(json!({
        "status": "success",
        "user_id": claims.sub,
        "role": claims.role
    }))
}
