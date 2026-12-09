//! Limits every request goes through: rate limit, body size, timeout.
//! Each one answers with the shared JSON error body, like the handlers do.

use axum::routing::Route;

/// Wrap `router` in the request limits. In Axum the layer added last runs first,
/// so a request meets them in this order: rate limit → body limit → timeout → handler.
pub fn apply<S>(router: Route<S>, settings: &HttpS)