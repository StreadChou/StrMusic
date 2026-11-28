use crate::storage::validate_remote_url;
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{
    Client, Method, Url,
    header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, str::FromStr, time::Duration};

const MAX_REQUEST_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_RESPONSE_BODY_BYTES: usize = 16 * 1024 * 1024;
const MAX_HEADERS: usize = 64;
const MAX_REDIRECTS: usize = 5;
const DEFAULT_TIMEOUT_MS: u64 = 15_000;
const MAX_TIMEOUT_MS: u64 = 20_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceHttpRequest {
    pub request_id: String,
    pub url: String,
    #[serde(default)]
    pub options: SourceHttpOptions,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SourceHttpOptions {
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
    #[serde(default)]
    pub body: Option<Value>,
    #[serde(default)]
    pub form: Option<Value>,
    #[serde(default)]
    pub form_data: Option<Value>,
    #[serde(default)]
    pub binary: bool,
    #[serde(default)]
    pub timeout: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceHttpResponse {
    pub status_code: u16,
    pub status_message: String,
    pub headers: HashMap<String, String>,
    pub bytes: usize,
    pub url: String,
    pub raw: String,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_base64: Option<String>,
}

pub async fn request(request: SourceHttpRequest) -> Result<SourceHttpResponse, String> {
    if request.request_id.is_empty() || request.request_id.len() > 80 {
        return Err("音乐源请求编号无效".to_owned());
    }
    if !request
        .request_id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err("音乐源请求编号格式无效".to_owned());
    }
    let url = validate_remote_url(&request.url).map_err(|error| error.to_string())?;
    let SourceHttpOptions {
        method,
        headers: request_headers,
        body,
        form,
        form_data,
        binary,
        timeout: request_timeout,
    } = request.options;
    let method = method
        .as_deref()
        .unwrap_or("GET")
        .trim()
        .to_ascii_uppercase();
    let method = Method::from_str(&method).map_err(|_| format!("音乐源请求方法无效：{method}"))?;
    if matches!(method, Method::CONNECT | Method::TRACE | Method::PATCH) {
        return Err(format!("音乐源不支持 {method} 请求"));
    }
    let mut headers = build_headers(request_headers)?;
    let timeout = Duration::from_millis(
        request_timeout
            .unwrap_or(DEFAULT_TIMEOUT_MS)
            .clamp(500, MAX_TIMEOUT_MS),
    );
    let client = Client::builder()
        .user_agent("StrMusic/0.1")
        .timeout(timeout)
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS
                || validate_remote_url(attempt.url().as_str()).is_err()
            {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|error| format!("无法创建音乐源请求：{}", error.without_url()))?;
    let mut body = body;
    if let Some(value) = body.as_ref()
        && !value.is_string()
        && !headers.contains_key(CONTENT_TYPE)
    {
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    }
    let mut builder = client.request(method, url).timeout(timeout);
    if form.is_some() && form_data.is_some() {
        return Err("音乐源请求不能同时设置 form 和 formData".to_owned());
    }
    if (form.is_some() || form_data.is_some()) && body.is_some() {
        return Err("音乐源请求不能同时设置 body 和表单".to_owned());
    }
    if let Some(form) = form {
        let fields = form_fields(form)?;
        builder = builder.headers(headers);
        builder = builder.form(&fields);
    } else if let Some(form_data) = form_data {
        let fields = form_fields(form_data)?;
        headers.remove(CONTENT_TYPE);
        let mut multipart = reqwest::multipart::Form::new();
        for (name, value) in fields {
            multipart = multipart.text(name, value);
        }
        builder = builder.headers(headers);
        builder = builder.multipart(multipart);
    } else if let Some(body) = body.take() {
        let body = body_bytes(body)?;
        builder = builder.headers(headers);
        builder = builder.body(body);
    } else {
        builder = builder.headers(headers);
    }
    let mut response = builder
        .send()
        .await
        .map_err(|error| format!("音乐源请求失败：{}", error.without_url()))?;
    let status = response.status();
    let final_url = response.url().clone();
    let response_headers = response_headers(response.headers());
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BODY_BYTES as u64)
    {
        return Err("音乐源响应超过大小限制".to_owned());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("音乐源响应中断：{}", error.without_url()))?
    {
        if chunk.len() > MAX_RESPONSE_BODY_BYTES.saturating_sub(bytes.len()) {
            return Err("音乐源响应超过大小限制".to_owned());
        }
        bytes.extend_from_slice(&chunk);
    }
    let raw = if binary {
        String::new()
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let data_base64 = binary.then(|| STANDARD.encode(&bytes));
    Ok(SourceHttpResponse {
        status_code: status.as_u16(),
        status_message: status.canonical_reason().unwrap_or_default().to_owned(),
        headers: response_headers,
        bytes: bytes.len(),
        url: sanitized_url(&final_url)?,
        raw: raw.clone(),
        body: raw,
        data_base64,
    })
}

fn build_headers(headers: Option<HashMap<String, String>>) -> Result<HeaderMap, String> {
    let mut result = HeaderMap::new();
    let Some(headers) = headers else {
        return Ok(result);
    };
    if headers.len() > MAX_HEADERS {
        return Err("音乐源请求头过多".to_owned());
    }
    for (name, value) in headers {
        if is_forbidden_header(&name) {
            return Err(format!("音乐源请求头不受支持：{name}"));
        }
        let name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| format!("音乐源请求头名称无效：{name}"))?;
        let value =
            HeaderValue::from_str(&value).map_err(|_| format!("音乐源请求头值无效：{name}"))?;
        result.insert(name, value);
    }
    Ok(result)
}

fn is_forbidden_header(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "host" | "content-length" | "connection" | "transfer-encoding" | "upgrade"
    )
}

fn form_fields(value: Value) -> Result<Vec<(String, String)>, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "音乐源表单必须是对象".to_owned())?;
    if object.len() > 512 {
        return Err("音乐源表单字段过多".to_owned());
    }
    object
        .iter()
        .map(|(key, value)| {
            let value = match value {
                Value::String(value) => value.clone(),
                Value::Null => String::new(),
                Value::Bool(value) => value.to_string(),
                Value::Number(value) => value.to_string(),
                _ => return Err(format!("音乐源表单字段 {key} 必须是简单值")),
            };
            Ok((key.clone(), value))
        })
        .collect()
}

fn body_bytes(value: Value) -> Result<Vec<u8>, String> {
    let bytes = match value {
        Value::String(value) => value.into_bytes(),
        value => serde_json::to_vec(&value).map_err(|_| "无法序列化音乐源请求体".to_owned())?,
    };
    if bytes.len() > MAX_REQUEST_BODY_BYTES {
        return Err("音乐源请求体超过大小限制".to_owned());
    }
    Ok(bytes)
}

fn response_headers(headers: &HeaderMap) -> HashMap<String, String> {
    headers
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.to_string(), value.to_owned()))
        })
        .collect()
}

fn sanitized_url(url: &Url) -> Result<String, String> {
    validate_remote_url(url.as_str())
        .map(|url| url.to_string())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_private_urls_and_unsafe_methods() {
        let base = SourceHttpRequest {
            request_id: "request-1".to_owned(),
            url: "http://127.0.0.1/private".to_owned(),
            options: SourceHttpOptions::default(),
        };
        assert!(tauri::async_runtime::block_on(request(base)).is_err());
        let base = SourceHttpRequest {
            request_id: "request-2".to_owned(),
            url: "https://example.com/music".to_owned(),
            options: SourceHttpOptions {
                method: Some("TRACE".to_owned()),
                ..SourceHttpOptions::default()
            },
        };
        assert!(tauri::async_runtime::block_on(request(base)).is_err());
    }

    #[test]
    fn validates_form_and_body_shapes() {
        assert!(form_fields(serde_json::json!({"id": 1, "name": "test"})).is_ok());
        assert!(form_fields(serde_json::json!(["not", "an", "object"])).is_err());
        assert!(body_bytes(serde_json::json!({"id": 1})).is_ok());
    }
}
