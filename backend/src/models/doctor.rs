use serde::{Deserialize, Serialize};
use uuid::Uuid;

// То, что фронтенд пришлет при создании профиля
#[derive(Debug, Deserialize)]
pub struct CreateDoctorRequest {
    pub user_id: Uuid, // ID аккаунта из таблицы users
    pub full_name: String,
    pub specialty: String,
}

// То, что мы вернем из базы данных
#[derive(Debug, Serialize)]
pub struct DoctorResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub full_name: String,
    pub specialty: String,
}
