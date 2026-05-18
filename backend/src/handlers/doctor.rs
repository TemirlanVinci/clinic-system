use axum::{extract::State, http::StatusCode, response::IntoResponse, Extension, Json};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{
    doctor::{CreateDoctorRequest, DoctorResponse},
    user::Claims,
};

pub async fn create_doctor(
    State(pool): State<PgPool>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CreateDoctorRequest>,
) -> impl IntoResponse {
    // 1. КОНТРОЛЬ ДОСТУПА (RBAC)
    // Если роль не 'admin', сразу отбиваем запрос.
    if claims.role != "admin" {
        return (
            StatusCode::FORBIDDEN, // 403 Forbidden - "Я знаю кто ты, но тебе туда нельзя"
            Json(json!({"error": "Доступ запрещен. Только администратор может создавать врачей."})),
        )
            .into_response();
    }

    // 2. ЗАПИСЬ В БАЗУ ДАННЫХ
    // Используем query_as!, который сразу упакует ответ базы в нашу структуру DoctorResponse
    let record = match sqlx::query_as!(
        DoctorResponse,
        r#"
        INSERT INTO doctors (user_id, full_name, specialty)
        VALUES ($1, $2, $3)
        RETURNING id, user_id, full_name, specialty
        "#,
        payload.user_id,
        payload.full_name,
        payload.specialty
    )
    .fetch_one(&pool)
    .await
    {
        Ok(doctor) => doctor,
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
            // Сработает защита UNIQUE(user_id) - у одного аккаунта может быть только один профиль
            return (
                StatusCode::CONFLICT,
                Json(json!({"error": "Профиль врача для этого пользователя уже существует"})),
            )
                .into_response();
        }
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка при создании профиля"})),
            )
                .into_response();
        }
    };

    // 3. УСПЕШНЫЙ ОТВЕТ
    (StatusCode::CREATED, Json(record)).into_response()
}

// Этот маршрут будет публичным - любой пациент может посмотреть список врачей
pub async fn get_all_doctors(State(pool): State<PgPool>) -> impl IntoResponse {
    let doctors = match sqlx::query_as!(
        DoctorResponse,
        r#"
        SELECT id, user_id, full_name, specialty 
        FROM doctors
        "#
    )
    .fetch_all(&pool)
    .await
    {
        Ok(docs) => docs,
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка при получении списка врачей"})),
            )
                .into_response();
        }
    };

    (StatusCode::OK, Json(doctors)).into_response()
}

pub async fn get_my_doctor_profile(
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

    let doctor = match sqlx::query_as!(
        DoctorResponse,
        "SELECT id, user_id, full_name, specialty FROM doctors WHERE user_id = $1",
        user_id
    )
    .fetch_optional(&pool)
    .await
    {
        Ok(Some(d)) => d,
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

    (StatusCode::OK, Json(doctor)).into_response()
}
