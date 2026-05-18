use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// То, что админ отправляет для создания графика
#[derive(Debug, Deserialize)]
pub struct CreateScheduleRequest {
    pub doctor_id: Uuid,
    pub work_date: NaiveDate,  // Формат: "2026-05-20"
    pub start_time: NaiveTime, // Формат: "09:00:00"
    pub end_time: NaiveTime,   // Формат: "17:00:00"
}

// То, что мы возвращаем из базы
#[derive(Debug, Serialize)]
pub struct ScheduleResponse {
    pub id: Uuid,
    pub doctor_id: Uuid,
    pub work_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
}
