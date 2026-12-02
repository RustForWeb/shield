use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use shield::{
    CreateEmailAddress, CreateEmailAddressWithoutUserId, CreateUser, EmailAddress, Storage,
    StorageError, StorageHooks, UpdateEmailAddress, UpdateUser, User as _,
};
use uuid::Uuid;

use crate::user::User;

pub const MEMORY_STORAGE_ID: &str = "memory";

#[derive(Clone, Debug, Default)]
pub struct MemoryStorage {
    hooks: Vec<Arc<dyn StorageHooks>>,

    pub(crate) users: Arc<Mutex<Vec<User>>>,
    #[cfg(feature = "method-email")]
    pub(crate) email: crate::methods::email::EmailMemoryStorage,
    #[cfg(feature = "method-oauth")]
    pub(crate) oauth: crate::methods::oauth::OauthMemoryStorage,
    #[cfg(feature = "method-oidc")]
    pub(crate) oidc: crate::methods::oidc::OidcMemoryStorage,
}

impl MemoryStorage {
    pub fn new() -> Self {
        Self::new_with_hooks(vec![])
    }

    pub fn new_with_hooks(hooks: Vec<Arc<dyn StorageHooks>>) -> Self {
        Self {
            hooks,
            ..Self::default()
        }
    }
}

#[async_trait]
impl Storage<User> for MemoryStorage {
    fn id(&self) -> String {
        MEMORY_STORAGE_ID.to_owned()
    }

    async fn user_by_id(&self, user_id: &str) -> Result<Option<User>, StorageError> {
        Ok(self
            .users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?
            .iter()
            .find(|user| user.id() == user_id)
            .cloned())
    }

    async fn user_by_email(&self, email: &str) -> Result<Option<User>, StorageError> {
        Ok(self
            .users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?
            .iter()
            .find(|user| {
                user.email_addresses
                    .iter()
                    .any(|email_address| email_address.email == email)
            })
            .cloned())
    }

    async fn create_user(
        &self,
        user: CreateUser,
        email_address: CreateEmailAddressWithoutUserId,
    ) -> Result<User, StorageError> {
        let (user, email_address) = self.hooks.create_user(user, email_address).await?;

        let user_id = Uuid::new_v4().to_string();

        let user = User {
            id: user_id.clone(),
            name: user.name,
            email_addresses: vec![EmailAddress {
                id: Uuid::new_v4().to_string(),
                email: email_address.email,
                is_primary: email_address.is_primary,
                is_verified: email_address.is_verified,
                verification_token: email_address.verification_token,
                verification_token_expired_at: email_address.verification_token_expired_at,
                verified_at: email_address.verified_at,
                user_id,
            }],
        };

        self.users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?
            .push(user.clone());

        Ok(user)
    }

    async fn update_user(&self, user: UpdateUser) -> Result<User, StorageError> {
        let user = self.hooks.update_user(user).await?;

        let mut users = self
            .users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?;

        let user_mut = users
            .iter_mut()
            .find(|u| u.id() == user.id)
            .ok_or_else(|| StorageError::NotFound("User".to_owned(), user.id.clone()))?;

        if let Some(name) = user.name {
            user_mut.name = name;
        }

        Ok(user_mut.clone())
    }

    async fn delete_user(&self, user_id: &str) -> Result<(), StorageError> {
        self.hooks.delete_user(user_id).await?;

        self.users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?
            .retain(|user| user.id != user_id);

        Ok(())
    }

    async fn email_address_by_id(
        &self,
        email_address_id: &str,
    ) -> Result<Option<EmailAddress>, StorageError> {
        Ok(self
            .users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?
            .iter()
            .find_map(|user| {
                user.email_addresses
                    .iter()
                    .find(|email_address| email_address.id == email_address_id)
            })
            .cloned())
    }

    async fn create_email_address(
        &self,
        email_address: CreateEmailAddress,
    ) -> Result<EmailAddress, StorageError> {
        let email_address = self.hooks.create_email_address(email_address).await?;

        let mut users = self
            .users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?;

        let user_mut = users
            .iter_mut()
            .find(|user| user.id() == email_address.user_id)
            .ok_or_else(|| {
                StorageError::NotFound("User".to_owned(), email_address.user_id.clone())
            })?;

        let email = email_address.email.trim().to_lowercase();

        let email_address = EmailAddress {
            id: Uuid::new_v4().to_string(),
            email,
            is_primary: email_address.is_primary,
            is_verified: email_address.is_verified,
            verification_token: email_address.verification_token,
            verification_token_expired_at: email_address.verification_token_expired_at,
            verified_at: email_address.verified_at,
            user_id: email_address.user_id,
        };

        if user_mut
            .email_addresses
            .iter()
            .any(|e| e.email == email_address.email)
        {
            return Err(StorageError::Validation(format!(
                "Email address `{}` already exists.",
                email_address.email
            )));
        }

        user_mut.email_addresses.push(email_address.clone());

        Ok(email_address)
    }

    async fn update_email_address(
        &self,
        email_address: UpdateEmailAddress,
    ) -> Result<EmailAddress, StorageError> {
        let email_address = self.hooks.update_email_address(email_address).await?;

        let mut users = self
            .users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?;

        let email_address_mut = users
            .iter_mut()
            .find_map(|user| {
                user.email_addresses
                    .iter_mut()
                    .find(|e| e.id == email_address.id)
            })
            .ok_or_else(|| {
                StorageError::NotFound("EmailAddress".to_owned(), email_address.id.clone())
            })?;

        if let Some(is_primary) = email_address.is_primary {
            email_address_mut.is_primary = is_primary;
        }
        if let Some(is_verified) = email_address.is_verified {
            email_address_mut.is_verified = is_verified;
        }
        if let Some(verification_token) = email_address.verification_token {
            email_address_mut.verification_token = verification_token;
        }
        if let Some(verification_token_expired_at) = email_address.verification_token_expired_at {
            email_address_mut.verification_token_expired_at = verification_token_expired_at;
        }
        if let Some(verified_at) = email_address.verified_at {
            email_address_mut.verified_at = verified_at;
        }

        Ok(email_address_mut.clone())
    }

    async fn delete_email_address(&self, email_address_id: &str) -> Result<(), StorageError> {
        self.hooks.delete_email_address(email_address_id).await?;

        let mut users = self
            .users
            .lock()
            .map_err(|err| StorageError::Engine(err.to_string()))?;

        let user_mut = users
            .iter_mut()
            .find(|user| {
                user.email_addresses
                    .iter()
                    .any(|email_address| email_address.id == email_address_id)
            })
            .ok_or_else(|| {
                StorageError::NotFound("EmailAddress".to_owned(), email_address_id.to_owned())
            })?;

        user_mut
            .email_addresses
            .retain(|email_address| email_address.id != email_address_id);

        Ok(())
    }
}
