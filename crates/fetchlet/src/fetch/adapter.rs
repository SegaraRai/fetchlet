use crate::wire::{InlineBytes, WireRequest, WireResponse};
use crate::{Error, Instance, JsError, Limits, Request, Response, Result};

/// Low-level Fetch adapter; prefer App for managed deadlines and host services.
pub struct FetchApp<I> {
    pub instance: I,
    pub export: String,
}
impl<I: Instance> FetchApp<I> {
    pub async fn handle(&mut self, request: Request) -> Result<Response> {
        let limits = Limits::default();
        let wire = WireRequest::from_http(request, &limits, &mut InlineBytes).await?;
        let input =
            serde_json::to_value(wire).map_err(|error| Error::InvalidRequest(error.to_string()))?;
        let value = self
            .instance
            .call_json(&self.export, &[input])
            .await
            .map_err(|error| {
                error
                    .downcast::<Error>()
                    .unwrap_or_else(|error| Error::from(JsError::new(error.to_string())))
            })?;
        let response: WireResponse = serde_json::from_value(value)
            .map_err(|error| Error::InvalidResult(format!("not a Fetch response: {error}")))?;
        response.into_http(&limits, &mut InlineBytes)
    }
}
