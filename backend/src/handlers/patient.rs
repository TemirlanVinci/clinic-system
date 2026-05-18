use axum::{extract::State, http::StatusCode, response::IntoResponse, Extension, Json};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{
    patient::{CreatePatientRequest, PatientResponse},
    user::Claims,
};

pub async fn create_patient(
    State(pool): State<PgPool>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CreatePatientRequest>,
) -> impl IntoResponse {
    // 1. БЕЗОПАСНОСТЬ: Достаем user_id прямо из токена.
    // Пациент не может подделать этот ID, потому что токен подписан криптографически.
    let user_id = match Uuid::parse_str(&claims.sub) {
        Ok(id) => id,
        Err(_) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": "Недействительный токен пользователя"})),
            )
                .into_response();
        }
    };

    // 2. ЗАПИСЬ В БАЗУ ДАННЫХ
    let record = match sqlx::query_as!(
        PatientResponse,
        r#"
        INSERT INTO patients (user_id, full_name, phone)
        VALUES ($1, $2, $3)
        RETURNING id, user_id, full_name, phone
        "#,
        user_id, // Берем из токена, а не из payload!
        payload.full_name,
        payload.phone
    )
    .fetch_one(&pool)
    .await
    {
        Ok(patient) => patient,
        Err(sqlx::Error::Database(db_err)) => {
            // Проверяем две возможные ошибки уникальности
            if db_err.is_unique_violation() {
                let error_msg = if db_err.message().contains("patients_phone_key") {
                    "Этот номер телефона уже используется"
                } else {
                    "Профиль пациента для этого аккаунта уже существует"
                };

                return (StatusCode::CONFLICT, Json(json!({"error": error_msg}))).into_response();
            }
            eprintln!("Database error: {:?}", db_err);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка при создании профиля"})),
            )
                .into_response();
        }
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Внутренняя ошибка сервера"})),
            )
                .into_response();
        }
    };

    // 3. УСПЕШНЫЙ ОТВЕТ
    (StatusCode::CREATED, Json(record)).into_response()
}

pub async fn get_my_patient_profile(
    State(pool): State<PgPool>,
    Extension(claims): Extension<Claims>,
) -> impl IntoResponse {
    let user_id = match Uuid::parse_str(&claims.sub) {
        Ok(id) => id,
        Err(_) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": "Неверный токен"})),
            )
                .into_response()
        }
    };

    let patient = match sqlx::query_as!(
        PatientResponse,
        "SELECT id, user_id, full_name, phone FROM patients WHERE user_id = $1",
        user_id
    )
    .fetch_optional(&pool)
    .await
    {
        Ok(Some(p)) => p,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({"error": "Профиль не найден"})),
            )
                .into_response()
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка БД"})),
            )
                .into_response()
        }
    };

    (StatusCode::OK, Json(patient)).into_response()
}
