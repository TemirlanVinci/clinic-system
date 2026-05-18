use axum::http::Method;
use axum::{
    middleware::from_fn, // Инструмент для подключения Middleware
    routing::{get, patch, post},
    Router,
};
use dotenvy::dotenv;
use sqlx::postgres::PgPoolOptions;
use std::env;
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};

mod handlers;
mod middleware;
mod models;

#[tokio::main]
async fn main() {
    // 1. Загружаем переменные из .env файла
    dotenv().ok();

    let database_url = env::var("DATABASE_URL").expect("Переменная DATABASE_URL не найдена в .env");

    // 2. Инициализируем пул соединений с PostgreSQL.
    // Это критично для High-load: мы не открываем новое подключение на каждый запрос,
    // а держим в памяти пул готовых соединений (здесь максимум 5).
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Не удалось подключиться к базе данных");

    println!("✅ Успешное подключение к PostgreSQL!");

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::OPTIONS]) // <- Добавили Method::PATCH
        .allow_headers(Any);

    // 1. ЗАЩИЩЕННАЯ ЗОНА (Здесь работает охранник)
    // Все маршруты ДО .route_layer проходят проверку токена
    let protected_routes = Router::new()
        .route("/api/me", get(handlers::auth::me))
        .route("/api/doctors", post(handlers::doctor::create_doctor))
        .route("/api/patients", post(handlers::patient::create_patient))
        .route("/api/schedules", post(handlers::schedule::create_schedule))
        // --- Маршруты записей ---
        .route(
            "/api/appointments",
            post(handlers::appointment::create_appointment),
        ) // Пациент создает
        .route(
            "/api/appointments",
            get(handlers::appointment::get_my_appointments),
        ) // Пациент смотрит свои
        // --- НОВЫЕ МАРШРУТЫ, КОТОРЫЕ МЫ ТОЛЬКО ЧТО ДОБАВИЛИ ---
        .route(
            "/api/patients/me",
            get(handlers::patient::get_my_patient_profile),
        )
        .route(
            "/api/doctors/me",
            get(handlers::doctor::get_my_doctor_profile),
        )
        .route(
            "/api/appointments/doctor",
            get(handlers::appointment::get_doctor_appointments),
        )
        // Маршрут для изменения статуса записи
        .route(
            "/api/appointments/:id/status",
            patch(handlers::appointment::update_appointment_status),
        )
        .route(
            "/api/appointments/all",
            get(handlers::appointment::get_all_appointments),
        )
        .route_layer(from_fn(middleware::auth::auth_middleware));

    // 2. ОТКРЫТАЯ ЗОНА (Для всех)
    let app = Router::new()
        .route("/api/health", get(health_check))
        .route("/api/auth/register", post(handlers::auth::register))
        .route("/api/auth/login", post(handlers::auth::login))
        .route("/api/doctors", get(handlers::doctor::get_all_doctors))
        .route(
            "/api/schedules/:doctor_id",
            get(handlers::schedule::get_doctor_schedules),
        ) // <-- А публичный просмотр здесь!
        .merge(protected_routes) // Вливаем защищенные роуты
        .layer(cors)
        .with_state(pool);

    // 4. Запускаем сервер на порту 8080
    let listener = TcpListener::bind("0.0.0.0:8080").await.unwrap();
    println!("🚀 Сервер запущен на http://0.0.0.0:8080");

    axum::serve(listener, app).await.unwrap();
}

// Простой хэндлер для проверки, что сервер жив
async fn health_check() -> &'static str {
    "System is operational"
}
