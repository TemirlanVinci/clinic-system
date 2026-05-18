use serde::{Deserialize, Serialize};
use sqlx::Type;

// 1. Наш Enum ролей.
// Макросы (derive) заставляют компилятор автоматически написать код для:
// - конвертации JSON в этот Enum (Deserialize)
// - конвертации Enum в JSON (Serialize)
// - маппинга этого Enum на тип 'user_role' в нашей базе PostgreSQL (Type)
#[derive(Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "user_role", rename_all = "lowercase")]
pub enum UserRole {
    Admin,
    Doctor,
    Patient,
}

// 2. Структура запроса на регистрацию
// Когда фронтенд шлет POST /register, Axum попытается собрать эту структуру из JSON.
#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub login: String,
    pub password: String,
    pub role: UserRole,
}

// 3. Структура запроса на вход
// При входе роль нам не нужна, мы достанем её из базы.
#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub login: String,
    pub password: String,
}

// 4. Ответ сервера
// Эту структуру мы будем отдавать фронтенду при успешном входе.
#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
}

// Структура данных внутри JWT токена
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,  // ID пользователя
    pub role: String, // Роль
    pub exp: usize,   // Время смерти токена
}
