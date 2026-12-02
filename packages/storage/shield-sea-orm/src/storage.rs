use std::sync::Arc;

use async_trait::async_trait;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
    TransactionError, TransactionTrait, prelude::Uuid,
};
use shield::{
    CreateEmailAddress, CreateEmailAddressWithoutUserId, CreateUser, EmailAddress, Storage,
    StorageError, StorageHooks, UpdateEmailAddress, UpdateUser,
};

#[cfg(feature = "entity")]
use crate::{
    entities::{EmailAddressToUser, entity},
    user::EmailAddressWithUserId,
};
use crate::{
    entities::{email_address, user},
    user::User,
};

pub const SEA_ORM_STORAGE_ID: &str = "sea-orm";

#[derive(Clone, Debug)]
pub struct SeaOrmStorage {
    hooks: Vec<Arc<dyn StorageHooks>>,

    pub(crate) database: DatabaseConnection,
}

impl SeaOrmStorage {
    pub fn new(database: DatabaseConnection) -> Self {
        Self::new_with_hooks(database, vec![])
    }

    pub fn new_with_hooks(database: DatabaseConnection, hooks: Vec<Arc<dyn StorageHooks>>) -> Self {
        Self { hooks, database }
    }

    pub(crate) fn parse_uuid(uuid: &str) -> Result<Uuid, StorageError> {
        Uuid::parse_str(uuid).map_err(|err| StorageError::Validation(err.to_string()))
    }
}

#[async_trait]
impl Storage<User> for SeaOrmStorage {
    fn id(&self) -> String {
        SEA_ORM_STORAGE_ID.to_owned()
    }

    async fn user_by_id(&self, user_id: &str) -> Result<Option<User>, StorageError> {
        #[cfg(feature = "entity")]
        {
            let user_and_entity = user::Entity::find_by_id(Self::parse_uuid(user_id)?)
                .find_also_related(entity::Entity)
                .one(&self.database)
                .await
                .map_err(|err| StorageError::Engine(err.to_string()))?;

            match user_and_entity {
                Some((user, Some(entity))) => {
                    Ok(Some(User::new(self.database.clone(), user, entity)))
                }
                Some((user, None)) => Err(StorageError::NotFound(
                    "Entity".to_owned(),
                    user.entity_id.to_string(),
                )),
                None => Ok(None),
            }
        }

        #[cfg(not(feature = "entity"))]
        {
            user::Entity::find_by_id(Self::parse_uuid(user_id)?)
                .one(&self.database)
                .await
                .map_err(|err| StorageError::Engine(err.to_string()))
                .map(|user| user.map(|user| User::new(self.database.clone(), user)))
        }
    }

    async fn user_by_email(&self, email: &str) -> Result<Option<User>, StorageError> {
        #[cfg(feature = "entity")]
        {
            use sea_orm::{JoinType, QuerySelect, RelationTrait};

            let user_and_entity = user::Entity::find()
                .find_also_related(entity::Entity)
                .join(JoinType::LeftJoin, entity::Relation::EmailAddress.def())
                .filter(email_address::Column::Email.eq(email))
                .one(&self.database)
                .await
                .map_err(|err| StorageError::Engine(err.to_string()))?;

            match user_and_entity {
                Some((user, Some(entity))) => {
                    Ok(Some(User::new(self.database.clone(), user, entity)))
                }
                Some((user, None)) => Err(StorageError::NotFound(
                    "Entity".to_owned(),
                    user.entity_id.to_string(),
                )),
                None => Ok(None),
            }
        }

        #[cfg(not(feature = "entity"))]
        {
            user::Entity::find()
                .left_join(email_address::Entity)
                .filter(email_address::Column::Email.eq(email))
                .one(&self.database)
                .await
                .map_err(|err| StorageError::Engine(err.to_string()))
                .map(|user| user.map(|user| User::new(self.database.clone(), user)))
        }
    }

    async fn create_user(
        &self,
        user: CreateUser,
        email_address: CreateEmailAddressWithoutUserId,
    ) -> Result<User, StorageError> {
        let (user, email_address) = self.hooks.create_user(user, email_address).await?;

        #[cfg(feature = "entity")]
        type UserAndEntity = (user::Model, entity::Model);

        #[cfg(not(feature = "entity"))]
        type UserAndEntity = user::Model;

        let user_and_entity = self
            .database
            .transaction::<_, UserAndEntity, StorageError>(|database_transaction| {
                Box::pin(async move {
                    #[cfg(feature = "entity")]
                    {
                        let active_model = entity::ActiveModel {
                            name: ActiveValue::Set(user.name.unwrap_or_default()),
                            ..Default::default()
                        };

                        let entity = active_model
                            .insert(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        let active_model = user::ActiveModel {
                            entity_id: ActiveValue::Set(entity.id),
                            ..Default::default()
                        };

                        let user = active_model
                            .insert(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        let active_model = email_address::ActiveModel {
                            email: ActiveValue::Set(email_address.email),
                            is_primary: ActiveValue::Set(email_address.is_primary),
                            is_verified: ActiveValue::Set(email_address.is_verified),
                            verification_token: ActiveValue::Set(email_address.verification_token),
                            verification_token_expired_at: ActiveValue::Set(
                                email_address.verification_token_expired_at,
                            ),
                            verified_at: ActiveValue::Set(email_address.verified_at),
                            entity_id: ActiveValue::Set(entity.id),
                            ..Default::default()
                        };

                        active_model
                            .insert(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        Ok((user, entity))
                    }

                    #[cfg(not(feature = "entity"))]
                    {
                        let active_model = user::ActiveModel {
                            name: ActiveValue::Set(user.name.unwrap_or_default()),
                            ..Default::default()
                        };

                        let user = active_model
                            .insert(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        let active_model = email_address::ActiveModel {
                            email: ActiveValue::Set(email_address.email),
                            is_primary: ActiveValue::Set(email_address.is_primary),
                            is_verified: ActiveValue::Set(email_address.is_verified),
                            verification_token: ActiveValue::Set(email_address.verification_token),
                            verification_token_expired_at: ActiveValue::Set(
                                email_address.verification_token_expired_at,
                            ),
                            verified_at: ActiveValue::Set(email_address.verified_at),
                            user_id: ActiveValue::Set(user.id),
                            ..Default::default()
                        };

                        active_model
                            .insert(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        Ok(user)
                    }
                })
            })
            .await
            .map_err(|err| match err {
                TransactionError::Connection(err) => StorageError::Engine(err.to_string()),
                TransactionError::Transaction(err) => err,
            })?;

        #[cfg(feature = "entity")]
        {
            let (user, entity) = user_and_entity;
            Ok(User::new(self.database.clone(), user, entity))
        }

        #[cfg(not(feature = "entity"))]
        {
            let user = user_and_entity;
            Ok(User::new(self.database.clone(), user))
        }
    }

    async fn update_user(&self, user: UpdateUser) -> Result<User, StorageError> {
        let user = self.hooks.update_user(user).await?;

        #[cfg(feature = "entity")]
        type UserAndEntity = (user::Model, entity::Model);

        #[cfg(not(feature = "entity"))]
        type UserAndEntity = user::Model;

        let user_and_entity = self
            .database
            .transaction::<_, UserAndEntity, StorageError>(|database_transaction| {
                Box::pin(async move {
                    #[cfg(feature = "entity")]
                    {
                        use sea_orm::ModelTrait;

                        let user_entity = user::Entity::find()
                            .filter(user::Column::Id.eq(Self::parse_uuid(&user.id)?))
                            .one(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?
                            .ok_or_else(|| {
                                StorageError::NotFound("User".to_owned(), user.id.clone())
                            })?;

                        let mut entity_active_model: entity::ActiveModel = user_entity
                            .find_related(entity::Entity)
                            .one(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?
                            .ok_or_else(|| {
                                StorageError::NotFound(
                                    "Entity".to_owned(),
                                    user_entity.entity_id.to_string(),
                                )
                            })?
                            .into();

                        if let Some(Some(name)) = user.name {
                            entity_active_model.name = ActiveValue::Set(name);
                        }

                        let entity = entity_active_model
                            .update(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        Ok((user_entity, entity))
                    }

                    #[cfg(not(feature = "entity"))]
                    {
                        let user_entity = user::Entity::find()
                            .filter(user::Column::Id.eq(Self::parse_uuid(&user.id)?))
                            .one(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?
                            .ok_or_else(|| {
                                StorageError::NotFound("User".to_owned(), user.id.clone())
                            })?;

                        let mut user_active_model: user::ActiveModel = user_entity.into();

                        #[cfg(not(feature = "entity"))]
                        if let Some(Some(name)) = user.name {
                            user_active_model.name = ActiveValue::Set(name);
                        }

                        let user = user_active_model
                            .update(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        Ok(user)
                    }
                })
            })
            .await
            .map_err(|err| match err {
                TransactionError::Connection(err) => StorageError::Engine(err.to_string()),
                TransactionError::Transaction(err) => err,
            })?;

        #[cfg(feature = "entity")]
        {
            let (user, entity) = user_and_entity;
            Ok(User::new(self.database.clone(), user, entity))
        }

        #[cfg(not(feature = "entity"))]
        {
            let user = user_and_entity;
            Ok(User::new(self.database.clone(), user))
        }
    }

    async fn delete_user(&self, user_id: &str) -> Result<(), StorageError> {
        self.hooks.delete_user(user_id).await?;

        user::Entity::delete_by_id(Self::parse_uuid(user_id)?)
            .exec(&self.database)
            .await
            .map_err(|err| StorageError::Engine(err.to_string()))
            .map(|_| ())
    }

    async fn email_address_by_id(
        &self,
        email_address_id: &str,
    ) -> Result<Option<EmailAddress>, StorageError> {
        #[cfg(feature = "entity")]
        {
            email_address::Entity::find_by_id(Self::parse_uuid(email_address_id)?)
                .find_also_linked(EmailAddressToUser)
                .one(&self.database)
                .await
                .map_err(|err| StorageError::Engine(err.to_string()))
                .and_then(|email_address_and_user| {
                    email_address_and_user
                        .map(|(email_address, user)| {
                            let user = user.ok_or_else(|| {
                                StorageError::NotFound(
                                    "Entity".to_owned(),
                                    email_address.entity_id.to_string(),
                                )
                            })?;

                            Ok(EmailAddressWithUserId(email_address, user.id).into())
                        })
                        .transpose()
                })
        }

        #[cfg(not(feature = "entity"))]
        {
            email_address::Entity::find_by_id(Self::parse_uuid(email_address_id)?)
                .one(&self.database)
                .await
                .map_err(|err| StorageError::Engine(err.to_string()))
                .map(|email_address| email_address.map(Into::into))
        }
    }

    async fn create_email_address(
        &self,
        email_address: CreateEmailAddress,
    ) -> Result<EmailAddress, StorageError> {
        let email_address = self
            .database
            .transaction::<_, EmailAddress, StorageError>(|database_transaction| {
                Box::pin(async move {
                    #[cfg(feature = "entity")]
                    {
                        let user =
                            user::Entity::find_by_id(Self::parse_uuid(&email_address.user_id)?)
                                .one(database_transaction)
                                .await
                                .map_err(|err| StorageError::Engine(err.to_string()))?
                                .ok_or_else(|| {
                                    StorageError::NotFound("User".to_owned(), email_address.user_id)
                                })?;

                        let active_model = email_address::ActiveModel {
                            email: ActiveValue::Set(email_address.email),
                            is_primary: ActiveValue::Set(email_address.is_primary),
                            is_verified: ActiveValue::Set(email_address.is_verified),
                            verification_token: ActiveValue::Set(email_address.verification_token),
                            verification_token_expired_at: ActiveValue::Set(
                                email_address.verification_token_expired_at,
                            ),
                            verified_at: ActiveValue::Set(email_address.verified_at),
                            entity_id: ActiveValue::Set(user.entity_id),
                            ..Default::default()
                        };

                        let email_address = active_model
                            .insert(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        Ok(EmailAddressWithUserId(email_address, user.id).into())
                    }

                    #[cfg(not(feature = "entity"))]
                    {
                        let active_model = email_address::ActiveModel {
                            email: ActiveValue::Set(email_address.email),
                            is_primary: ActiveValue::Set(email_address.is_primary),
                            is_verified: ActiveValue::Set(email_address.is_verified),
                            verification_token: ActiveValue::Set(email_address.verification_token),
                            verification_token_expired_at: ActiveValue::Set(
                                email_address.verification_token_expired_at,
                            ),
                            verified_at: ActiveValue::Set(email_address.verified_at),
                            user_id: ActiveValue::Set(Self::parse_uuid(&email_address.user_id)?),
                            ..Default::default()
                        };

                        let email_address = active_model
                            .insert(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        Ok(email_address.into())
                    }
                })
            })
            .await
            .map_err(|err| match err {
                TransactionError::Connection(err) => StorageError::Engine(err.to_string()),
                TransactionError::Transaction(err) => err,
            })?;

        Ok(email_address)
    }

    async fn update_email_address(
        &self,
        email_address: UpdateEmailAddress,
    ) -> Result<EmailAddress, StorageError> {
        let email_address = self
            .database
            .transaction::<_, EmailAddress, StorageError>(|database_transaction| {
                Box::pin(async move {
                    #[cfg(feature = "entity")]
                    {
                        let (model, user) = email_address::Entity::find()
                            .find_also_linked(EmailAddressToUser)
                            .filter(
                                email_address::Column::Id.eq(Self::parse_uuid(&email_address.id)?),
                            )
                            .one(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?
                            .ok_or_else(|| {
                                StorageError::NotFound(
                                    "EmailAddress".to_owned(),
                                    email_address.id.clone(),
                                )
                            })?;

                        let user = user.ok_or_else(|| {
                            StorageError::NotFound("Entity".to_owned(), model.entity_id.to_string())
                        })?;

                        let mut active_model: email_address::ActiveModel = model.into();

                        if let Some(is_primary) = email_address.is_primary {
                            active_model.is_primary = ActiveValue::Set(is_primary);
                        }
                        if let Some(is_verified) = email_address.is_verified {
                            active_model.is_verified = ActiveValue::Set(is_verified);
                        }
                        if let Some(verification_token) = email_address.verification_token {
                            active_model.verification_token = ActiveValue::Set(verification_token);
                        }
                        if let Some(verification_token_expired_at) =
                            email_address.verification_token_expired_at
                        {
                            active_model.verification_token_expired_at =
                                ActiveValue::Set(verification_token_expired_at);
                        }
                        if let Some(verified_at) = email_address.verified_at {
                            active_model.verified_at = ActiveValue::Set(verified_at);
                        }

                        let email_address = active_model
                            .update(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        Ok(EmailAddressWithUserId(email_address, user.id).into())
                    }

                    #[cfg(not(feature = "entity"))]
                    {
                        let model = email_address::Entity::find()
                            .filter(
                                email_address::Column::Id.eq(Self::parse_uuid(&email_address.id)?),
                            )
                            .one(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?
                            .ok_or_else(|| {
                                StorageError::NotFound(
                                    "EmailAddress".to_owned(),
                                    email_address.id.clone(),
                                )
                            })?;

                        let mut active_model: email_address::ActiveModel = model.into();

                        if let Some(is_primary) = email_address.is_primary {
                            active_model.is_primary = ActiveValue::Set(is_primary);
                        }
                        if let Some(is_verified) = email_address.is_verified {
                            active_model.is_verified = ActiveValue::Set(is_verified);
                        }
                        if let Some(verification_token) = email_address.verification_token {
                            active_model.verification_token = ActiveValue::Set(verification_token);
                        }
                        if let Some(verification_token_expired_at) =
                            email_address.verification_token_expired_at
                        {
                            active_model.verification_token_expired_at =
                                ActiveValue::Set(verification_token_expired_at);
                        }
                        if let Some(verified_at) = email_address.verified_at {
                            active_model.verified_at = ActiveValue::Set(verified_at);
                        }

                        let email_address = active_model
                            .update(database_transaction)
                            .await
                            .map_err(|err| StorageError::Engine(err.to_string()))?;

                        Ok(email_address.into())
                    }
                })
            })
            .await
            .map_err(|err| match err {
                TransactionError::Connection(err) => StorageError::Engine(err.to_string()),
                TransactionError::Transaction(err) => err,
            })?;

        Ok(email_address)
    }

    async fn delete_email_address(&self, email_address_id: &str) -> Result<(), StorageError> {
        self.hooks.delete_email_address(email_address_id).await?;

        email_address::Entity::delete_by_id(Self::parse_uuid(email_address_id)?)
            .exec(&self.database)
            .await
            .map_err(|err| StorageError::Engine(err.to_string()))
            .map(|_| ())
    }
}
