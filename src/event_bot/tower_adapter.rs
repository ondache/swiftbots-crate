use tower::{Service, ServiceBuilder, ServiceExt};
use tower::util::{BoxCloneSyncService};
use tracing::{debug};
use std::marker::PhantomData;
use std::sync::Arc;
use crate::types::{BotMetadata, SwiftBotsError};
use crate::event_bot::middleware::{BaseHandler, EntryService};
use crate::event_bot::types::{EventBot, EventHandler, EventListener};

pub struct MiddlewareBotWrapper<B>
where
    B: EventBot,
{
    pub inner: Arc<B>,
    pub service: BoxCloneSyncService<B::Message, <BaseHandler<B> as Service<B::Message>>::Response, <BaseHandler<B> as Service<B::Message>>::Error>,
}

impl<B: EventBot> BotMetadata for MiddlewareBotWrapper<B> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn enabled(&self) -> bool {
        self.inner.enabled()
    }
}

#[async_trait::async_trait]
impl<B: EventBot> EventHandler<B::Message> for MiddlewareBotWrapper<B> {
    async fn handle(&self, message: B::Message) {
        self.service.clone().oneshot(message).await.unwrap();
    }
}

#[async_trait::async_trait]
impl<B: EventBot> EventListener<B::Message> for MiddlewareBotWrapper<B> {
    async fn listen(&self) -> B::Message {
        self.inner.listen().await
    }
}

impl <B: EventBot> EventBot for MiddlewareBotWrapper<B>
{
    type Message = B::Message;
}

pub struct EventBotMiddlewaresBuilder<B> {
    _marker: PhantomData<B>,
}

impl<B: EventBot> EventBotMiddlewaresBuilder<B> {
    pub fn new(bot: B) -> Result<MiddlewareBotWrapper<B>, SwiftBotsError> {
        debug!("Building bot: '{}'", bot.name());
        let bot = Arc::new(bot);
        let base_handler = BaseHandler { bot: bot.clone() };
        let service = ServiceBuilder::new()
            .service(EntryService { inner: base_handler });
        let boxed = BoxCloneSyncService::new(service);
        let wrapped_bot = MiddlewareBotWrapper{
            inner: bot,
            service: boxed
        };
        Ok(wrapped_bot)
    }
}