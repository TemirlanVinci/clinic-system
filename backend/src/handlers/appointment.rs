use axum::{extract::State, http::StatusCode, response::IntoResponse, Extension, Json};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{
    appointment::{AppointmentResponse, CreateAppointmentRequest},
    user::Claims,
};

pub async fn create_appointment(
    State(pool): State<PgPool>,
    Extension(claims): Extension<Claims>,
    Json(payload): Json<CreateAppointmentRequest>,
) -> impl IntoResponse {
    // 1. Проверяем токен и достаем user_id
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

    // 2. Ищем профиль пациента по его user_id
    let patient_record = match sqlx::query!("SELECT id FROM patients WHERE user_id = $1", user_id)
        .fetch_optional(&pool)
        .await
    {
        Ok(Some(record)) => record,
        Ok(None) => {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({"error": "Сначала создайте профиль пациента"})),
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

    // 3. Пытаемся забронировать слот!
    let appointment = match sqlx::query_as!(
        AppointmentResponse,
        r#"
        INSERT INTO appointments (patient_id, doctor_id, appointment_date, start_time, end_time)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, patient_id, doctor_id, appointment_date, start_time, end_time, 
                  status AS "status!: _",
                  NULL::text AS "patient_name?",
                  NULL::text AS "patient_phone?",
                  NULL::text AS "doctor_name?"
        "#,
        patient_record.id,
        payload.doctor_id,
        payload.appointment_date,
        payload.start_time,
        payload.end_time
    )
    .fetch_one(&pool)
    .await
    {
        Ok(record) => record,
        // ЛОВУШКА ДЛЯ КОНКУРЕНТНОСТИ: Если слот уже занят, сработает ограничение UNIQUE
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
            return (
                StatusCode::CONFLICT, 
                Json(json!({"error": "Это время уже занято другим пациентом. Выберите другое время."})),
            ).into_response();
        }
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка при создании записи"})),
            )
                .into_response();
        }
    };

    (StatusCode::CREATED, Json(appointment)).into_response()
}

// ПОЛУЧЕНИЕ СВОИХ ЗАПИСЕЙ (Для пациента)
pub async fn get_my_appointments(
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

    // Находим профиль пациента
    let patient_record = match sqlx::query!("SELECT id FROM patients WHERE user_id = $1", user_id)
        .fetch_optional(&pool)
        .await
    {
        Ok(Some(record)) => record,
        Ok(None) => {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({"error": "Профиль пациента не найден"})),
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

    // Достаем все его записи + имена через JOIN
    let appointments = match sqlx::query_as!(
        AppointmentResponse,
        r#"
        SELECT 
            a.id, a.patient_id, a.doctor_id, a.appointment_date, a.start_time, a.end_time, 
            a.status AS "status!: _",
            p.full_name AS "patient_name?",
            p.phone AS "patient_phone?",
            d.full_name AS "doctor_name?"
        FROM appointments a
        JOIN patients p ON a.patient_id = p.id
        JOIN doctors d ON a.doctor_id = d.id
        WHERE a.patient_id = $1
        ORDER BY a.appointment_date ASC, a.start_time ASC
        "#,
        patient_record.id
    )
    .fetch_all(&pool)
    .await
    {
        Ok(appts) => appts,
        Err(e) => {
            eprintln!("Database error: {:?}", e);
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": "Ошибка получения записей"}))).into_response();
        }
    };

    (StatusCode::OK, Json(appointments)).into_response()
}

// Записи конкретного врача (смотрит сам врач)
pub async fn get_doctor_appointments(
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

    let doc_record = match sqlx::query!("SELECT id FROM doctors WHERE user_id = $1", user_id)
        .fetch_optional(&pool)
        .await
    {
        Ok(Some(r)) => r,
        Ok(None) => {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({"error": "Профиль врача не найден"})),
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

    let appointments = match sqlx::query_as!(
        AppointmentResponse,
        r#"
        SELECT 
            a.id, a.patient_id, a.doctor_id, a.appointment_date, a.start_time, a.end_time, 
            a.status AS "status!: _",
            p.full_name AS "patient_name?",
            p.phone AS "patient_phone?",
            d.full_name AS "doctor_name?"
        FROM appointments a
        JOIN patients p ON a.patient_id = p.id
        JOIN doctors d ON a.doctor_id = d.id
        WHERE a.doctor_id = $1
        ORDER BY a.appointment_date ASC, a.start_time ASC
        "#,
        doc_record.id
    )
    .fetch_all(&pool)
    .await
    {
        Ok(a) => a,
        Err(e) => {
            eprintln!("DB Error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка БД"})),
            )
                .into_response();
        }
    };
    (StatusCode::OK, Json(appointments)).into_response()
}

// Все записи клиники (смотрит только админ)
pub async fn get_all_appointments(
    State(pool): State<PgPool>,
    Extension(claims): Extension<Claims>,
) -> impl IntoResponse {
    if claims.role != "admin" {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"error": "Доступ только для администратора"})),
        )
            .into_response();
    }

    let appointments = match sqlx::query_as!(
        AppointmentResponse,
        r#"
        SELECT 
            a.id, a.patient_id, a.doctor_id, a.appointment_date, a.start_time, a.end_time, 
            a.status AS "status!: _",
            p.full_name AS "patient_name?",
            p.phone AS "patient_phone?",
            d.full_name AS "doctor_name?"
        FROM appointments a
        JOIN patients p ON a.patient_id = p.id
        JOIN doctors d ON a.doctor_id = d.id
        ORDER BY a.appointment_date DESC, a.start_time DESC
        "#
    )
    .fetch_all(&pool)
    .await
    {
        Ok(a) => a,
        Err(e) => {
            eprintln!("DB Error: {:?}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "Ошибка БД"})),
            )
                .into_response();
        }
    };
    (StatusCode::OK, Json(appointments)).into_response()
}

#[derive(serde::Deserialize)]
pub struct UpdateStatusPayload {
    pub status: String,
}

pub async fn update_appointment_status(
    State(pool): State<PgPool>,
    Extension(claims): Extension<Claims>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    Json(payload): Json<UpdateStatusPayload>,
) -> impl IntoResponse {
    if claims.role != "admin" && claims.role != "doctor" {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"error": "Доступ запрещен"})),
        )
            .into_response();
    }

    match sqlx::query!(
        "UPDATE appointments SET status = $1::text::appointment_status WHERE id = $2",
        payload.status,
        id
    )
    .execute(&pool)
    .await
    {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({"message": "Статус успешно обновлен"})),
        )
            .into_response(),
        Err(e) => {
            eprintln!("Update status error: {:?}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                // Возвращаем точный текст ошибки Postgres (например, покажет валидные варианты ENUM)
                Json(json!({"error": format!("Ошибка БД: {}", e)})),
            )
                .into_response()
        }
    }
}