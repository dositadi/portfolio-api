use axum::{
    routing::{MethodRouter, get},
};
use crate::{routes::health::healthz, state::AppState};

#[derive(Debug, Clone)]
pub struct Route {
    pub path: &'static str,
    pub method: MethodRouter<AppState>,
    pub name: &'static str,
}

pub fn routes() -> Vec<Route> {
    let routes = &[Route {
        method: get(healthz),
        name: "Health",
        path: "/healthz",
    }];

    routes.into()
}
