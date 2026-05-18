use serde::{Deserialize, Serialize};
use uuid::Uuid;

// То, что пациент заполняет в формочке
#[derive(Debug, Deserialize)]
pub struct CreatePatientRequest {
    pub full_name: String,
    pub phone: String,
}

// То, что база вернет после создания
#[derive(Debug, Serialize)]
pub struct PatientResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub full_name: String,
    pub phone: String,
}
