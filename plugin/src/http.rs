//! The one transport the features use: https only, no cookies, no redirects
//! (the visitor token goes only to the origin it was asked for), 8 s timeout.

use std::time::Duration;

use crate::features::{BoxFuture, Transport};
use crate::unread::{HttpRequest, HttpResponse};

pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .https_only(true)
            .build()
            .expect("a plain https client builds");
        Self { client }
    }
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for ReqwestTransport {
    fn send(&self, request: HttpRequest) -> BoxFuture<Option<HttpResponse>> {
        let client = self.client.clone();
        Box::pin(async move {
            let method = if request.method == "POST" { reqwest::Method::POST } else { reqwest::Method::GET };
            let mut builder = client.request(method, &request.url);
            for (name, value) in &request.headers {
                builder = builder.header(name, value);
            }
            if let Some(body) = request.body {
                builder = builder.body(body);
            }
            let response = builder.send().await.ok()?;
            let status = response.status().as_u16();
            let headers = response
                .headers()
                .iter()
                .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
                .collect();
            // 16 KB is the most any answer may be; read no more than that.
            let bytes = response.bytes().await.ok()?;
            if bytes.len() > 16 * 1024 {
                return None;
            }
            Some(HttpResponse { status, body: String::from_utf8_lossy(&bytes).into_owned(), headers })
        })
    }
}
