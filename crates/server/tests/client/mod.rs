//! Asks the API as a client does.

use std::io::Cursor;

use arrow_array::RecordBatch;
use arrow_ipc::reader::StreamReader;
use axum::body::Body;
use axum::http::header::{HeaderName, CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use tower::ServiceExt;

/// What came back.
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    fn header(&self, name: HeaderName) -> &str {
        let value = self.headers.get(name);
        value.map_or("", |v| v.to_str().unwrap())
    }

    pub fn keep(&self) -> &str {
        self.header(CACHE_CONTROL)
    }

    pub fn kind(&self) -> &str {
        self.header(CONTENT_TYPE)
    }

    pub fn json(&self) -> serde_json::Value {
        assert_eq!(self.kind(), "application/json");
        serde_json::from_slice(&self.body).unwrap()
    }

    pub fn rows(&self) -> Vec<RecordBatch> {
        let start = String::from_utf8_lossy(&self.body);
        assert_eq!(self.status, StatusCode::OK, "{start}");
        assert_eq!(self.kind(), "application/vnd.apache.arrow.stream");
        let reader = StreamReader::try_new(Cursor::new(&self.body), None).unwrap();
        reader.map(Result::unwrap).collect()
    }

    pub fn code(&self) -> (u16, String) {
        let json = self.json();
        assert!(json["message"].is_string());
        (self.status.as_u16(), json["error"].as_str().unwrap().into())
    }
}

pub async fn send(api: &Router, method: Method, path: &str) -> Reply {
    let request = Request::builder().method(method).uri(path);
    let request = request.body(Body::empty()).unwrap();
    let (reply, body) = api.clone().oneshot(request).await.unwrap().into_parts();
    Reply {
        status: reply.status,
        headers: reply.headers,
        body: body.collect().await.unwrap().to_bytes().to_vec(),
    }
}

pub async fn get(api: &Router, path: &str) -> Reply {
    send(api, Method::GET, path).await
}
