use std::fmt;

/// The bound that [`Error::LimitExceeded`](crate::Error::LimitExceeded)
/// reports.
///
/// A caller budget has the name of its field in [`Limits`](crate::Limits);
/// `header_bytes` has a kind for requests and one for responses.
/// `Display` describes the bound for diagnostics; match the variants instead
/// of its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LimitKind {
    /// `Limits::busy_timeout`.
    BusyTimeout,
    /// `Limits::heap_bytes`, or a backend's own heap limit.
    HeapBytes,
    /// `Limits::request_body_bytes`.
    RequestBodyBytes,
    /// `Limits::request_body_chunks`.
    RequestBodyChunks,
    /// `Limits::response_body_bytes`.
    ResponseBodyBytes,
    /// `Limits::header_bytes`, for the headers of a request.
    RequestHeaderBytes,
    /// `Limits::header_bytes`, for the headers of a response.
    ResponseHeaderBytes,
    /// `Limits::url_bytes`.
    UrlBytes,
    /// `Limits::bridge_message_bytes`.
    BridgeMessageBytes,
    /// `Limits::digest_bytes`.
    DigestBytes,
    /// `Limits::rsa_modulus_bits`.
    RsaModulusBits,
    /// `Limits::pbkdf2_iterations`.
    Pbkdf2Iterations,
    /// `Limits::scrypt_memory_bytes`.
    ScryptMemoryBytes,
    /// `Limits::compression_streams`.
    CompressionStreams,
    /// `Limits::decompressed_bytes`.
    DecompressedBytes,
    /// `Limits::subrequests`.
    Subrequests,
    /// `Limits::function_calls`.
    FunctionCalls,
    /// `Limits::redirects`, or the Fetch specification's limit of 20.
    Redirects,
    /// `Limits::background_tasks`.
    BackgroundTasks,
    /// `Limits::channel_message_bytes`.
    ChannelMessageBytes,
    /// `Limits::channel_buffer_bytes`.
    ChannelBufferBytes,
    /// `Limits::channel_opens`.
    ChannelOpens,
    /// The memory budget of an isolated instance's process.
    ProcessMemory,
    /// The limit passed to [`Body::collect`](crate::Body::collect).
    BodyBytes,
    /// Entries one `http::HeaderMap` can hold.
    HeaderCount,
    /// Bytes of one `crypto.getRandomValues` call, 65,536 by the Web
    /// Cryptography specification.
    RandomBytes,
    /// Handles and identifiers the host can give to one instance.
    HostHandles,
    /// A bound that a host service of the application sets, such as a
    /// channel service or a transport, with the application's name for it.
    Service(&'static str),
}

impl fmt::Display for LimitKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::BusyTimeout => "engine busy time",
            Self::HeapBytes => "engine heap",
            Self::RequestBodyBytes => "request body bytes",
            Self::RequestBodyChunks => "request body chunks",
            Self::ResponseBodyBytes => "response body bytes",
            Self::RequestHeaderBytes => "request header bytes",
            Self::ResponseHeaderBytes => "response header bytes",
            Self::UrlBytes => "URL bytes",
            Self::BridgeMessageBytes => "bridge message bytes",
            Self::DigestBytes => "digest bytes",
            Self::RsaModulusBits => "RSA modulus bits",
            Self::Pbkdf2Iterations => "PBKDF2 iterations",
            Self::ScryptMemoryBytes => "scrypt memory bytes",
            Self::CompressionStreams => "compression streams",
            Self::DecompressedBytes => "decompressed bytes",
            Self::Subrequests => "subrequests",
            Self::FunctionCalls => "function calls",
            Self::Redirects => "redirect hops",
            Self::BackgroundTasks => "background tasks",
            Self::ChannelMessageBytes => "channel message bytes",
            Self::ChannelBufferBytes => "channel buffer bytes",
            Self::ChannelOpens => "channel opens",
            Self::ProcessMemory => "process memory",
            Self::BodyBytes => "body bytes",
            Self::HeaderCount => "header count",
            Self::RandomBytes => "random bytes",
            Self::HostHandles => "host handles",
            Self::Service(name) => name,
        })
    }
}

#[cfg(fetchlet_web)]
impl From<fetchlet_web::LimitKind> for LimitKind {
    fn from(kind: fetchlet_web::LimitKind) -> Self {
        use fetchlet_web::LimitKind as Web;
        match kind {
            Web::DigestBytes => Self::DigestBytes,
            Web::RandomBytes => Self::RandomBytes,
            Web::RsaModulusBits => Self::RsaModulusBits,
            Web::Pbkdf2Iterations => Self::Pbkdf2Iterations,
            Web::ScryptMemoryBytes => Self::ScryptMemoryBytes,
            Web::CompressionStreams => Self::CompressionStreams,
            Web::DecompressedBytes => Self::DecompressedBytes,
        }
    }
}
