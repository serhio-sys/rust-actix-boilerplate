use diesel::prelude::*;
use models::{schema::sessions, session::Session};
use uuid::Uuid;

use crate::{DbPool, RepositoryError};

#[derive(Clone)]
pub struct SessionRepository {
    pool: DbPool,
}

impl SessionRepository {
    pub fn new(pool: DbPool) -> Self {
        SessionRepository { pool }
    }

    fn connection(&self) -> Result<crate::DbConnection, RepositoryError> {
        Ok(self.pool.get()?)
    }

    pub fn save(&self, session: &Session) -> Result<Session, RepositoryError> {
        Ok(diesel::insert_into(sessions::table)
            .values(session)
            .returning(Session::as_returning())
            .get_result(&mut self.connection()?)?)
    }

    pub fn exists(&self, user_id: Uuid, session_uuid: Uuid) -> Result<bool, RepositoryError> {
        Ok(diesel::select(diesel::dsl::exists(
            sessions::table
                .filter(sessions::user_id.eq(user_id))
                .filter(sessions::uuid.eq(session_uuid)),
        ))
        .get_result(&mut self.connection()?)?)
    }

    pub fn delete(&self, user_id: Uuid, session_uuid: Uuid) -> Result<usize, RepositoryError> {
        Ok(diesel::delete(
            sessions::table
                .filter(sessions::user_id.eq(user_id))
                .filter(sessions::uuid.eq(session_uuid)),
        )
        .execute(&mut self.connection()?)?)
    }

    pub fn delete_by_user_id(&self, user_id: Uuid) -> Result<usize, RepositoryError> {
        Ok(
            diesel::delete(sessions::table.filter(sessions::user_id.eq(user_id)))
                .execute(&mut self.connection()?)?,
        )
    }
}
