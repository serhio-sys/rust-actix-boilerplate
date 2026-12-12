use diesel::prelude::*;
use uuid::Uuid;

use crate::schema::sessions;

// shortcut: rows are removed on logout only; add expires_at + a cleanup job
// if stale session rows must be bounded.
#[derive(Clone, Debug, Insertable, Queryable, Selectable)]
#[diesel(table_name = sessions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Session {
    pub user_id: Uuid,
    pub uuid: Uuid,
}
