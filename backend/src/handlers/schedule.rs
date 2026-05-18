use axum::{
    extract::{Path, State}, // Path нужен для вытаскивания ID из URL
    http::StatusCode,
    response::IntoResponse,
    Extension,
    Json,
};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{
    schedule::{CreateScheduleRequest, ScheduleResponse},
    user::Claims,
};

// 1. СОЗДАНИЕ ГРАФИКА (Только для Админа)
pub async fn create_schedule(
    State(pool): State<PgPool>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CreateScheduleRequest>,
) -> impl IntoResponse {
    // RBAC: Проверяем права
    if claims.role != "admin" {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"error": "Только администратор может управлять расписанием"})),
        )
            .into_response();
    }

    let record = match sqlx::query_as!(
        ScheduleResponse,
        r#"
        INSERT INTO schedules (doctor_id, work_date, start_time, end_time)
        VALUES ($1, $2, $3, $4)
        RETURNING id, doctor_id, work_date, start_time, end_time
        "#,
        payload.doctor_id,
        payload.work_date,
        payload.start_time,
        payload.end_time
    )
    .fetch_one(&pool)
    .await
    {
        Ok(schedule) => schedule,
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
            // Сработает защита UNIQUE(doctor_id, work_date)
            return (
                StatusCode::CONFLICT,
                Json(json!({"error": "Расписание для этого врача на эту дату уже существует"})),
            )
                .into_response();
        }
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка при создании расписания"})),
            )
                .into_response();
        }
    };

    (StatusCode::CREATED, Json(record)).into_response()
}

// 2. ПОЛУЧЕНИЕ ГРАФИКА (Для пациентов)
// Path(doctor_id) заставляет Axum автоматически вытащить UUID из URL адреса
pub async fn get_doctor_schedules(
    State(pool): State<PgPool>,
    Path(doctor_id): Path<Uuid>,
) -> impl IntoResponse {
    let schedules = match sqlx::query_as!(
        ScheduleResponse,
        r#"
        SELECT id, doctor_id, work_date, start_time, end_time 
        FROM schedules 
        WHERE doctor_id = $1
        ORDER BY work_date ASC
        "#,
        doctor_id
    )
    .fetch_all(&pool)
    .await
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка получения расписания"})),
            )
                .into_response();
        }
    };

    (StatusCode::OK, Json(schedules)).into_response()
}
