use chrono::Utc;
use diesel::prelude::*;
use models::{
    schema::users,
    user::{NewUser, User},
};
use uuid::Uuid;

use crate::{DbPool, RepositoryError};

#[derive(Clone)]
pub struct UserRepository {
    pool: DbPool,
}

impl UserRepository {
    pub fn new(pool: DbPool) -> Self {
        UserRepository { pool }
    }

    fn connection(&self) -> Result<crate::DbConnection, RepositoryError> {
        Ok(self.pool.get()?)
    }

    pub fn create(&self, new_user: NewUser) -> Result<User, RepositoryError> {
        Ok(diesel::insert_into(users::table)
            .values(new_user)
            .returning(User::as_returning())
            .get_result(&mut self.connection()?)?)
    }

    pub fn find_all(&self) -> Result<Vec<User>, RepositoryError> {
        Ok(users::table
            .filter(users::deleted_date.is_null())
            .load::<User>(&mut self.connection()?)?)
    }

    pub fn count_admins(&self) -> Result<i64, RepositoryError> {
        Ok(users::table
            .filter(users::deleted_date.is_null())
            .filter(users::role.eq(models::user::ADMIN_ROLE))
            .count()
            .get_result(&mut self.connection()?)?)
    }

    pub fn find_by_id(&self, user_id: Uuid) -> Result<User, RepositoryError> {
        Ok(users::table
            .filter(users::id.eq(user_id))
            .filter(users::deleted_date.is_null())
            .first::<User>(&mut self.connection()?)?)
    }

    pub fn find_by_email(&self, user_email: &str) -> Result<User, RepositoryError> {
        Ok(users::table
            .filter(users::email.eq(user_email))
            .filter(users::deleted_date.is_null())
            .first::<User>(&mut self.connection()?)?)
    }

    pub fn find_by_identity(&self, identity: &str, email: &str) -> Result<User, RepositoryError> {
        Ok(users::table
            .filter(users::email.eq(email).or(users::phone.eq(identity)))
            .filter(users::auth_provider.is_null())
            .filter(users::deleted_date.is_null())
            .first::<User>(&mut self.connection()?)?)
    }

    pub fn find_by_phone(&self, user_phone: &str) -> Result<User, RepositoryError> {
        Ok(users::table
            .filter(users::phone.eq(user_phone))
            .filter(users::deleted_date.is_null())
            .first::<User>(&mut self.connection()?)?)
    }

    pub fn find_by_email_and_provider(
        &self,
        user_email: &str,
        provider: &str,
    ) -> Result<User, RepositoryError> {
        Ok(users::table
            .filter(users::email.eq(user_email))
            .filter(users::auth_provider.eq(provider))
            .filter(users::deleted_date.is_null())
            .first::<User>(&mut self.connection()?)?)
    }

    pub fn update(&self, user: &User) -> Result<User, RepositoryError> {
        Ok(diesel::update(users::table.filter(users::id.eq(user.id)))
            .set(user)
            .returning(User::as_returning())
            .get_result(&mut self.connection()?)?)
    }

    pub fn delete(&self, user_id: Uuid) -> Result<usize, RepositoryError> {
        Ok(diesel::update(users::table.filter(users::id.eq(user_id)))
            .set(users::deleted_date.eq(Utc::now().naive_utc()))
            .execute(&mut self.connection()?)?)
    }
}
