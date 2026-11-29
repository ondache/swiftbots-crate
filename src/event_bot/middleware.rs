use crate::types::{BoxFuture, BoxResultFuture};
use std::task::{Context, Poll};
use std::sync::Arc;
use tower::{BoxError, Service};
use tracing::trace;
#[cfg(not(target_family = "wasm"))]
use tower::util::BoxCloneService;
use crate::event_bot::types::EventBot;
use crate::types::MaybeSendFuture;


pub struct BaseHandler <B>
where
    B: EventBot,
{
    pub bot: Arc<B>,
}

impl<B> Clone for BaseHandler<B>
where
    B: EventBot,
{
    fn clone(&self) -> Self {
        BaseHandler {
            bot: self.bot.clone(),
        }
    }
}

impl<B> Service<B::Message> for BaseHandler<B>
where
    B: EventBot,
{
    type Response = ();
    type Error = BoxError;
    type Future = BoxResultFuture<Self::Response, Self::Error>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: B::Message) -> Self::Future {
        trace!("BaseHandler::call");
        let replacement = self.bot.clone();
        let mut inner = std::mem::replace(
            &mut self.bot,
            replacement,
        );
        Box::pin(async move {
            inner.handle(req).await;
            trace!("BaseHandler::finish");
            Ok(())
        })
    }
}

#[derive(Clone)]
pub struct EntryService<S: Clone> {
    pub inner: S,
}

impl<S: Clone, TRequest> Service<TRequest> for EntryService<S>
where
    S: Service<TRequest> + Send,
    S::Error: Into<BoxError>,
    S::Future: MaybeSendFuture + 'static,
{
    type Response = S::Response;
    type Error = BoxError;
    type Future = BoxResultFuture<Self::Response, Self::Error>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx).map_err(Into::into)
    }

    fn call(&mut self, req: TRequest) -> Self::Future {
        trace!("EntryService::call");
        let fut = self.inner.call(req);
        Box::pin(async move {
            fut.await.map_err(Into::into)
        })
    }
}

#[cfg(not(target_family = "wasm"))]
pub type BotService<TRequest> = BoxCloneService<TRequest, (), BoxError>;

#[cfg(not(target_family = "wasm"))]
pub fn box_bot_service<TRequest, S>(service: S) -> BotService<TRequest>
where
    S: Service<TRequest, Response = (), Error = BoxError> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    BoxCloneService::new(service)
}

#[cfg(target_family = "wasm")]
trait CloneBotService<TRequest>: Service<TRequest> {
    fn clone_box(&self) -> Box<dyn CloneBotService<TRequest, Response = Self::Response, Error = Self::Error, Future = Self::Future>>;
}

#[cfg(target_family = "wasm")]
pub struct BotService<TRequest>(
    Box<dyn CloneBotService<TRequest, Response = (), Error = BoxError, Future = BoxResultFuture<(), BoxError>>>,
);

#[cfg(target_family = "wasm")]
impl<TRequest> BotService<TRequest> {
    pub fn new<S>(service: S) -> Self
    where
        S: Service<TRequest, Response = (), Error = BoxError> + Clone + 'static,
        S::Future: 'static,
    {
        BotService(Box::new(BotServiceBoxed { inner: service }))
    }
}

#[cfg(target_family = "wasm")]
impl<TRequest> Service<TRequest> for BotService<TRequest> {
    type Response = ();
    type Error = BoxError;
    type Future = BoxResultFuture<(), BoxError>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.0.poll_ready(cx)
    }

    fn call(&mut self, req: TRequest) -> Self::Future {
        self.0.call(req)
    }
}

#[cfg(target_family = "wasm")]
impl<TRequest> Clone for BotService<TRequest> {
    fn clone(&self) -> Self {
        BotService(self.0.clone_box())
    }
}

#[cfg(target_family = "wasm")]
#[derive(Clone)]
struct BotServiceBoxed<S> {
    inner: S,
}

#[cfg(target_family = "wasm")]
impl<TRequest, S> Service<TRequest> for BotServiceBoxed<S>
where
    S: Service<TRequest> + Clone + 'static,
    S::Future: 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = BoxResultFuture<Self::Response, Self::Error>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: TRequest) -> Self::Future {
        Box::pin(self.inner.call(req))
    }
}

#[cfg(target_family = "wasm")]
impl<TRequest, S> CloneBotService<TRequest> for BotServiceBoxed<S>
where
    S: Service<TRequest> + Clone + 'static,
    S::Future: 'static,
{
    fn clone_box(&self) -> Box<dyn CloneBotService<TRequest, Response = Self::Response, Error = Self::Error, Future = Self::Future>> {
        Box::new(self.clone())
    }
}

#[cfg(target_family = "wasm")]
pub fn box_bot_service<TRequest, S>(service: S) -> BotService<TRequest>
where
    S: Service<TRequest, Response = (), Error = BoxError> + Clone + 'static,
    S::Future: 'static,
{
    BotService::new(service)
}