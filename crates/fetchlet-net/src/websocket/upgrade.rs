use tokio::io::{AsyncRead, AsyncWrite};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::client::generate_key;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use url::Url;

use fetchlet::http::{HeaderMap, HeaderValue, StatusCode, header};
use fetchlet::{ChannelEnd, Error, Result, WebSocketAccept, WebSocketRequest};

use super::relay::relay;
use crate::network::runtime;

/// The opening handshake of a client WebSocket that the host's own HTTP
/// client performs, for connections that need that client's proxies,
/// certificates or timeouts.
///
/// Call it from a [`WebSocketTransport`](fetchlet::WebSocketTransport): send
/// a `GET` over HTTP/1.1 to [`url`](Self::url) with
/// [`headers`](Self::headers), then pass the answer and its upgraded stream
/// to [`accept`](Self::accept).
///
/// The HTTP client decides where the request goes. It has to leave
/// redirects alone, as the service's policy authorized only this URL, and
/// the address checks of [`WebSocketClient`](crate::WebSocketClient) do not
/// apply to it.
pub struct WebSocketUpgrade {
    url: Url,
    headers: HeaderMap,
    accept_key: String,
    protocols: Vec<String>,
    end: ChannelEnd,
}

impl WebSocketUpgrade {
    /// Prepare the handshake of `request` with a new key.
    pub fn new(request: WebSocketRequest) -> Result<Self> {
        let WebSocketRequest {
            mut url,
            protocols,
            mut headers,
            end,
            ..
        } = request;
        let scheme = match url.scheme() {
            "ws" => "http",
            "wss" => "https",
            _ => return Err(Error::InvalidRequest("invalid WebSocket URL".into())),
        };
        url.set_scheme(scheme)
            .map_err(|()| Error::InvalidRequest("invalid WebSocket URL".into()))?;

        let key = generate_key();
        let accept_key = derive_accept_key(key.as_bytes());
        let key = HeaderValue::from_str(&key)
            .map_err(|_| Error::InvalidRequest("invalid WebSocket key".into()))?;
        headers.insert(header::CONNECTION, HeaderValue::from_static("Upgrade"));
        headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
        headers.insert(
            header::SEC_WEBSOCKET_VERSION,
            HeaderValue::from_static("13"),
        );
        headers.insert(header::SEC_WEBSOCKET_KEY, key);
        if let Some(value) = requested(&protocols)? {
            headers.insert(header::SEC_WEBSOCKET_PROTOCOL, value);
        }
        Ok(Self {
            url,
            headers,
            accept_key,
            protocols,
            end,
        })
    }

    /// Where the request goes, as an `http:` or `https:` URL.
    pub fn url(&self) -> &Url {
        &self.url
    }

    /// The headers of the request, with the service's credential headers.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Verify the server's answer, then relay messages over `stream` on a
    /// task of the current Tokio runtime, as
    /// [`WebSocketClient`](crate::WebSocketClient) does.
    ///
    /// `stream` is the connection from the first byte after the answer. An
    /// answer that does not complete the handshake (RFC 6455 §4.1) fails
    /// with `Transport`.
    pub async fn accept<S>(
        self,
        status: StatusCode,
        headers: &HeaderMap,
        stream: S,
    ) -> Result<WebSocketAccept>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let runtime = runtime("WebSocketUpgrade")?;
        self.verify(status, headers)
            .map_err(|reason| Error::Transport(format!("WebSocket handshake failed: {reason}")))?;
        let config = config(&self.end);
        let socket = WebSocketStream::from_raw_socket(stream, Role::Client, Some(config)).await;
        runtime.spawn(relay(socket, self.end));
        Ok(accepted(headers))
    }

    fn verify(
        &self,
        status: StatusCode,
        headers: &HeaderMap,
    ) -> std::result::Result<(), &'static str> {
        if status != StatusCode::SWITCHING_PROTOCOLS {
            return Err("the server did not switch protocols");
        }
        if !has_token(headers, header::UPGRADE, "websocket")
            || !has_token(headers, header::CONNECTION, "upgrade")
        {
            return Err("the server did not upgrade to a WebSocket");
        }
        if headers
            .get(header::SEC_WEBSOCKET_ACCEPT)
            .is_none_or(|value| value.as_bytes() != self.accept_key.as_bytes())
        {
            return Err("the server's key does not match");
        }
        if headers.contains_key(header::SEC_WEBSOCKET_EXTENSIONS) {
            return Err("the server selected an extension nobody requested");
        }
        // As WebSocketClient, which also refuses a server that ignores the
        // requested subprotocols.
        let selected = headers.get(header::SEC_WEBSOCKET_PROTOCOL);
        let valid = match selected {
            Some(selected) => self
                .protocols
                .iter()
                .any(|protocol| protocol.as_bytes() == selected.as_bytes()),
            None => self.protocols.is_empty(),
        };
        if !valid {
            return Err("the server did not select a requested subprotocol");
        }
        Ok(())
    }
}

impl std::fmt::Debug for WebSocketUpgrade {
    /// Leaves out the URL and the headers, which may carry credentials.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WebSocketUpgrade")
            .field("protocols", &self.protocols)
            .finish_non_exhaustive()
    }
}

fn has_token(headers: &HeaderMap, name: header::HeaderName, token: &str) -> bool {
    headers
        .get_all(name)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|value| value.trim().eq_ignore_ascii_case(token))
}

/// The header that asks for `protocols`, if there are any.
pub(super) fn requested(protocols: &[String]) -> Result<Option<HeaderValue>> {
    if protocols.is_empty() {
        return Ok(None);
    }
    HeaderValue::from_str(&protocols.join(", "))
        .map(Some)
        .map_err(|_| Error::InvalidRequest("invalid WebSocket subprotocol".into()))
}

/// What the server selected.
pub(super) fn accepted(headers: &HeaderMap) -> WebSocketAccept {
    let header = |name| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    };
    WebSocketAccept {
        protocol: header(header::SEC_WEBSOCKET_PROTOCOL),
        extensions: header(header::SEC_WEBSOCKET_EXTENSIONS),
    }
}

/// Bounds the messages and frames from the server by the limit of `end`.
pub(super) fn config(end: &ChannelEnd) -> WebSocketConfig {
    let limit = end.max_message_bytes();
    WebSocketConfig::default()
        .max_message_size(limit)
        .max_frame_size(limit)
}
