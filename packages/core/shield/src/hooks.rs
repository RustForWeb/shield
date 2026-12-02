use std::{fmt::Debug, sync::Arc};

use async_trait::async_trait;

use crate::{
    error::{ShieldError, StorageError},
    request::Request,
    response::Response,
    user::{
        CreateEmailAddress, CreateEmailAddressWithoutUserId, CreateUser, UpdateEmailAddress,
        UpdateUser,
    },
};

#[async_trait]
pub trait Hooks: Send + Sync {
    async fn request(&self, action_id: &str, request: Request) -> Result<Request, ShieldError>;

    async fn response(&self, action_id: &str, response: Response) -> Result<Response, ShieldError>;

    async fn method_request(
        &self,
        action_id: &str,
        method_id: &str,
        provider_id: Option<&str>,
        request: Request,
    ) -> Result<Request, ShieldError>;

    async fn method_response(
        &self,
        action_id: &str,
        method_id: &str,
        provider_id: Option<&str>,
        response: Response,
    ) -> Result<Response, ShieldError>;
}

#[async_trait]
pub trait StorageHooks: Debug + Send + Sync {
    async fn create_user(
        &self,
        user: CreateUser,
        email_address: CreateEmailAddressWithoutUserId,
    ) -> Result<(CreateUser, CreateEmailAddressWithoutUserId), StorageError>;

    async fn update_user(&self, user: UpdateUser) -> Result<UpdateUser, StorageError>;

    async fn delete_user(&self, user_id: &str) -> Result<(), StorageError>;

    async fn create_email_address(
        &self,
        email_address: CreateEmailAddress,
    ) -> Result<CreateEmailAddress, StorageError>;

    async fn update_email_address(
        &self,
        email_address: UpdateEmailAddress,
    ) -> Result<UpdateEmailAddress, StorageError>;

    async fn delete_email_address(&self, email_address_id: &str) -> Result<(), StorageError>;
}

#[async_trait]
impl StorageHooks for Vec<Arc<dyn StorageHooks>> {
    async fn create_user(
        &self,
        user: CreateUser,
        email_address: CreateEmailAddressWithoutUserId,
    ) -> Result<(CreateUser, CreateEmailAddressWithoutUserId), StorageError> {
        let mut user = user;
        let mut email_address = email_address;

        for hook in self {
            (user, email_address) = hook.create_user(user, email_address).await?;
        }

        Ok((user, email_address))
    }

    async fn update_user(&self, user: UpdateUser) -> Result<UpdateUser, StorageError> {
        let mut user = user;

        for hook in self {
            user = hook.update_user(user).await?;
        }

        Ok(user)
    }

    async fn delete_user(&self, user_id: &str) -> Result<(), StorageError> {
        for hook in self {
            hook.delete_user(user_id).await?;
        }

        Ok(())
    }

    async fn create_email_address(
        &self,
        email_address: CreateEmailAddress,
    ) -> Result<CreateEmailAddress, StorageError> {
        let mut email_address = email_address;

        for hook in self {
            email_address = hook.create_email_address(email_address).await?;
        }

        Ok(email_address)
    }

    async fn update_email_address(
        &self,
        email_address: UpdateEmailAddress,
    ) -> Result<UpdateEmailAddress, StorageError> {
        let mut email_address = email_address;

        for hook in self {
            email_address = hook.update_email_address(email_address).await?;
        }

        Ok(email_address)
    }

    async fn delete_email_address(&self, email_address_id: &str) -> Result<(), StorageError> {
        for hook in self {
            hook.delete_email_address(email_address_id).await?;
        }

        Ok(())
    }
}
