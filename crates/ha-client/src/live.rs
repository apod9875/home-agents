//! Live events for apps.

use std::time::Duration;

use futures_util::StreamExt;
use ha_protocol::Event;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{self, Message as Frame, client::IntoClientRequest, http::HeaderValue},
};

use crate::{Client, Error, Result};

/// The server pings every 30 seconds, so a longer silence means the connection is gone.
const SILENCE_MAX: Duration = Duration::from_secs(75);
const CONNECT_MAX: Duration = Duration::from_secs(15);

pub struct Live(WebSocketStream<MaybeTlsStream<TcpStream>>);

impl Client {
    pub async fn live(&self) -> Result<Live> {
        let mut url = self.request(crate::Method::GET, &["ws"])?.build()?.url().clone();
        let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
        url.set_scheme(scheme).map_err(|()| Error::Address("it can't be used for live events".into()))?;
        let mut request = url.as_str().into_client_request().map_err(Box::new)?;
        if let Some(token) = &self.token {
            let header = HeaderValue::from_str(&format!("Bearer {token}"))
                .map_err(|_| Error::Address("the saved credential isn't valid".into()))?;
            request.headers_mut().insert("authorization", header);
        }
        let timed_out = || Box::new(tungstenite::Error::Io(std::io::ErrorKind::TimedOut.into()));
        let (socket, _) =
            timeout(CONNECT_MAX, connect_async(request)).await.map_err(|_| timed_out())?.map_err(Box::new)?;
        Ok(Live(socket))
    }
}

impl Live {
    /// The next event, or `None` once the connection is gone.
    pub async fn next(&mut self) -> Option<Event> {
        loop {
            match timeout(SILENCE_MAX, self.0.next()).await {
                Ok(Some(Ok(Frame::Text(text)))) => {
                    // A newer server may send kinds this version doesn't know.
                    if let Ok(event) = serde_json::from_str(&text) {
                        return Some(event);
                    }
                }
                Ok(Some(Ok(Frame::Close(_)) | Err(_)) | None) | Err(_) => return None,
                Ok(Some(Ok(_))) => {}
            }
        }
    }
}
