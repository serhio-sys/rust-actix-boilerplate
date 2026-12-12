use std::sync::Arc;

use bcrypt::{hash, DEFAULT_COST};
use chrono::Utc;
use diesel::result::Error as DieselError;
use models::{
    requests::{AdminUserCreateRequest, AdminUserUpdateRequest, UserUpdateRequest},
    user::{is_valid_role, normalize_phone, NewUser, User},
};
use repositories::{
    session_repository::SessionRepository, user_repository::UserRepository, RepositoryError,
};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum UserServiceError {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    Bcrypt(#[from] bcrypt::BcryptError),
    #[error("user already exists with provided email or phone")]
    UserAlreadyExists,
    #[error("invalid role")]
    InvalidRole,
}

impl UserServiceError {
    pub fn is_not_found(&self) -> bool {
        matches!(self, UserServiceError::Repository(error) if error.is_not_found())
    }
}

#[derive(Clone)]
pub struct UserService {
    user_repository: Arc<UserRepository>,
    session_repository: Arc<SessionRepository>,
}

impl UserService {
    pub fn new(
        user_repository: Arc<UserRepository>,
        session_repository: Arc<SessionRepository>,
    ) -> Self {
        UserService {
            user_repository,
            session_repository,
        }
    }

    pub fn find_all(&self) -> Result<Vec<User>, RepositoryError> {
        self.user_repository.find_all()
    }

    pub fn find_by_id(&self, user_id: Uuid) -> Result<User, UserServiceError> {
        Ok(self.user_repository.find_by_id(user_id)?)
    }

    pub fn update(
        &self,
        current_user: &mut User,
        update_data: UserUpdateRequest,
    ) -> Result<User, UserServiceError> {
        if let Some(first_name) = update_data.first_name {
            current_user.first_name = first_name;
        }
        if let Some(last_name) = update_data.last_name {
            current_user.last_name = last_name;
        }

        if let Some(email) = update_data.email {
            let email = email.trim().to_lowercase();
            self.ensure_email_available(&email, Some(current_user.id))?;
            current_user.email = email;
        }

        if let Some(phone) = update_data.phone {
            let phone = normalize_phone(Some(phone));
            if let Some(phone) = &phone {
                self.ensure_phone_available(phone, Some(current_user.id))?;
            }
            current_user.phone = phone;
        }

        current_user.updated_date = Utc::now().naive_utc();
        Ok(self.user_repository.update(current_user)?)
    }

    pub fn create_admin(&self, request: AdminUserCreateRequest) -> Result<User, UserServiceError> {
        let role = request.role.trim().to_lowercase();
        if !is_valid_role(&role) {
            return Err(UserServiceError::InvalidRole);
        }

        let email = request.email.trim().to_lowercase();
        self.ensure_email_available(&email, None)?;

        let phone = normalize_phone(request.phone);
        if let Some(phone) = &phone {
            self.ensure_phone_available(phone, None)?;
        }

        let password = hash(&request.password, DEFAULT_COST)?;

        Ok(self.user_repository.create(NewUser {
            id: Uuid::now_v7(),
            first_name: request.first_name,
            last_name: request.last_name,
            email,
            phone,
            password,
            role,
            auth_provider: None,
        })?)
    }

    pub fn admin_update(
        &self,
        current_user: &mut User,
        update_data: AdminUserUpdateRequest,
    ) -> Result<User, UserServiceError> {
        if let Some(first_name) = update_data.first_name {
            current_user.first_name = first_name;
        }
        if let Some(last_name) = update_data.last_name {
            current_user.last_name = last_name;
        }

        if let Some(email) = update_data.email {
            let email = email.trim().to_lowercase();
            self.ensure_email_available(&email, Some(current_user.id))?;
            current_user.email = email;
        }

        if let Some(phone) = update_data.phone {
            let phone = normalize_phone(Some(phone));
            if let Some(phone) = &phone {
                self.ensure_phone_available(phone, Some(current_user.id))?;
            }
            current_user.phone = phone;
        }

        if let Some(role) = update_data.role {
            let role = role.trim().to_lowercase();
            if !is_valid_role(&role) {
                return Err(UserServiceError::InvalidRole);
            }
            current_user.role = role;
        }

        current_user.updated_date = Utc::now().naive_utc();
        Ok(self.user_repository.update(current_user)?)
    }

    pub fn delete_by_id(&self, user_id: Uuid) -> Result<(), UserServiceError> {
        let user = self.find_by_id(user_id)?;
        self.delete(&user)
    }

    pub fn delete(&self, user: &User) -> Result<(), UserServiceError> {
        self.user_repository.delete(user.id)?;
        self.session_repository.delete_by_user_id(user.id)?;
        Ok(())
    }

    fn ensure_phone_available(
        &self,
        phone: &str,
        current_user_id: Option<Uuid>,
    ) -> Result<(), UserServiceError> {
        match self.user_repository.find_by_phone(phone) {
            Ok(existing) if Some(existing.id) != current_user_id => {
                Err(UserServiceError::UserAlreadyExists)
            }
            Ok(_) => Ok(()),
            Err(RepositoryError::Diesel(DieselError::NotFound)) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    fn ensure_email_available(
        &self,
        email: &str,
        current_user_id: Option<Uuid>,
    ) -> Result<(), UserServiceError> {
        match self.user_repository.find_by_email(email) {
            Ok(existing) if Some(existing.id) != current_user_id => {
                Err(UserServiceError::UserAlreadyExists)
            }
            Ok(_) => Ok(()),
            Err(RepositoryError::Diesel(DieselError::NotFound)) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}
