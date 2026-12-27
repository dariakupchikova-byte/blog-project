use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};

use crate::{
    data::user_repository::PostgresUserRepository,
    domain::{
        error::DomainError,
        user::{LoginUserRequest, RegisterUserRequest, User},
    },
    infrastructure::jwt::JwtService,
};

pub struct AuthService {
    user_repo: PostgresUserRepository,
    jwt_service: JwtService,
}

impl AuthService {
    pub fn new(user_repo: PostgresUserRepository, jwt_service: JwtService) -> Self {
        Self { user_repo, jwt_service }
    }

    pub async fn register(&self, req: RegisterUserRequest) -> Result<(String, User), DomainError> {
        let username = req.username.trim();
        let email = req.email.trim().to_lowercase();

        if username.is_empty() || !email.contains('@') || req.password.len() < 6 {
            return Err(DomainError::Validation(
                "username, valid email and password (min 6 chars) are required".into(),
            ));
        }

        let salt = SaltString::generate(&mut OsRng);
        let password_hash = Argon2::default()
            .hash_password(req.password.as_bytes(), &salt)
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .to_string();

        let user = self.user_repo.create(username, &email, &password_hash).await?;
        let token = self
            .jwt_service
            .generate_token(user.id, &user.username)
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok((token, user))
    }

    pub async fn login(&self, req: LoginUserRequest) -> Result<(String, User), DomainError> {
        let user = self
            .user_repo
            .find_by_username(req.username.trim())
            .await?
            .ok_or(DomainError::InvalidCredentials)?;

        let parsed_hash = PasswordHash::new(&user.password_hash)
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let valid = Argon2::default()
            .verify_password(req.password.as_bytes(), &parsed_hash)
            .is_ok();

        if !valid {
            return Err(DomainError::InvalidCredentials);
        }

        let token = self
            .jwt_service
            .generate_token(user.id, &user.username)
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok((token, user))
    }
}
