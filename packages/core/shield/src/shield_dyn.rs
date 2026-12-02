use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    action::ActionForms, error::ShieldError, request::Request, response::ResponseType,
    session::Session, shield::Shield, user::User,
};

#[async_trait]
pub trait DynShield: Send + Sync {
    async fn action_forms(
        &self,
        action_id: &str,
        session: Session,
    ) -> Result<ActionForms, ShieldError>;

    async fn call(
        &self,
        action_id: &str,
        session: Session,
        request: Request,
    ) -> Result<ResponseType, ShieldError>;

    async fn call_method(
        &self,
        action_id: &str,
        method_id: &str,
        provider_id: Option<&str>,
        session: Session,
        request: Request,
    ) -> Result<ResponseType, ShieldError>;
}

#[async_trait]
impl<U: User + 'static> DynShield for Shield<U> {
    async fn action_forms(
        &self,
        action_id: &str,
        session: Session,
    ) -> Result<ActionForms, ShieldError> {
        self.action_forms(action_id, session).await
    }

    async fn call(
        &self,
        action_id: &str,
        session: Session,
        request: Request,
    ) -> Result<ResponseType, ShieldError> {
        self.call(action_id, session, request).await
    }

    async fn call_method(
        &self,
        action_id: &str,
        method_id: &str,
        provider_id: Option<&str>,
        session: Session,
        request: Request,
    ) -> Result<ResponseType, ShieldError> {
        self.call_method(action_id, method_id, provider_id, session, request)
            .await
    }
}

pub struct ShieldDyn(Arc<dyn DynShield>);

impl ShieldDyn {
    pub fn new(shield: Shield<impl User + 'static>) -> Self {
        Self(Arc::new(shield))
    }

    pub async fn action_forms(
        &self,
        action_id: &str,
        session: Session,
    ) -> Result<ActionForms, ShieldError> {
        self.0.action_forms(action_id, session).await
    }

    pub async fn call(
        &self,
        action_id: &str,
        session: Session,
        request: Request,
    ) -> Result<ResponseType, ShieldError> {
        self.0.call(action_id, session, request).await
    }

    pub async fn call_method(
        &self,
        action_id: &str,
        method_id: &str,
        provider_id: Option<&str>,
        session: Session,
        request: Request,
    ) -> Result<ResponseType, ShieldError> {
        self.0
            .call_method(action_id, method_id, provider_id, session, request)
            .await
    }
}
