use chrono::NaiveDateTime;
use diesel::prelude::*;
use uuid::Uuid;

use crate::schema::users;

pub const USER_ROLE: &str = "user";
pub const ADMIN_ROLE: &str = "admin";
pub const GOOGLE_PROVIDER: &str = "google";

pub fn is_valid_role(role: &str) -> bool {
    role == USER_ROLE || role == ADMIN_ROLE
}

pub fn normalize_phone(phone: Option<String>) -> Option<String> {
    phone
        .map(|phone| phone.trim().to_owned())
        .filter(|phone| !phone.is_empty())
}

#[derive(Clone, Debug, Queryable, Selectable, AsChangeset)]
#[diesel(table_name = users)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct User {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: Option<String>,
    pub password: String,
    pub role: String,
    pub auth_provider: Option<String>,
    pub created_date: NaiveDateTime,
    pub updated_date: NaiveDateTime,
    pub deleted_date: Option<NaiveDateTime>,
}

#[derive(Insertable)]
#[diesel(table_name = users)]
pub struct NewUser {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: Option<String>,
    pub password: String,
    pub role: String,
    pub auth_provider: Option<String>,
}
