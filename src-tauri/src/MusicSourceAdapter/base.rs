use crate::MusicSourceAdapter::error::SearchError;
use reqwest::{Client, RequestBuilder, Response};
use serde_json::Value;

pub struct SourceAdapterBase {
    client: Client,
}
impl SourceAdapterBase {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
    pub async fn get_json(&self, url: &str) -> Result<Value, SearchError> {
        Self::read_json(self.client.get(url)).await
    }

    pub async fn get_json_with_query(
        &self,
        url: &str,
        params: &[(&str, &str)],
    ) -> Result<Value, SearchError> {
        Self::read_json(self.client.get(url).query(params)).await
    }

    pub async fn get_json_with_referer(
        &self,
        url: &str,
        params: &[(&str, &str)],
        referer: &str,
    ) -> Result<Value, SearchError> {
        let response = Self::send(
            self.client
                .get(url)
                .query(params)
                .header(reqwest::header::REFERER, referer),
        )
        .await?;
        let body = response
            .text()
            .await
            .map_err(|error| SearchError::Network(error.without_url().to_string()))?;
        serde_json::from_str(&body).map_err(|error| SearchError::InvalidResponse(error.to_string()))
    }

    pub async fn get_json5(&self, url: &str) -> Result<Value, SearchError> {
        let body = Self::send(self.client.get(url))
            .await?
            .text()
            .await
            .map_err(|error| SearchError::Network(error.without_url().to_string()))?;
        serde_json::from_str(&body)
            .or_else(|_| json5::from_str(&body))
            .map_err(|_| SearchError::InvalidResponse("酷我歌单数据无法解析".to_owned()))
    }

    async fn read_json(request: RequestBuilder) -> Result<Value, SearchError> {
        Self::send(request)
            .await?
            .json::<Value>()
            .await
            .map_err(|error| SearchError::InvalidResponse(error.without_url().to_string()))
    }

    async fn send(request: RequestBuilder) -> Result<Response, SearchError> {
        let response = request
            .send()
            .await
            .map_err(|error| SearchError::Network(error.without_url().to_string()))?;
        let status = response.status();
        if !status.is_success() {
            return Err(SearchError::Network(format!("HTTP {status}")));
        }
        Ok(response)
    }
}

pub fn artist_names(value: &Value) -> String {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|artist| value_string(artist, &["name"]))
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join("、")
}

pub fn value_string(value: &Value, keys: &[&str]) -> String {
    keys.iter()
        .filter_map(|key| value.get(*key).and_then(value_to_string))
        .map(|value| value.trim().to_owned())
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}
pub fn value_to_string(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(ToString::to_string)
        .or_else(|| value.as_i64().map(|number| number.to_string()))
}
pub fn value_u32(value: &Value) -> u32 {
    parse_u32(value).unwrap_or_default()
}

pub fn parse_u32(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .and_then(|number| u32::try_from(number).ok())
        .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
}

pub fn search_rows<'a>(
    data: &'a Value,
    total_key: &str,
    list_key: &str,
) -> Result<(u32, &'a [Value]), SearchError> {
    let total = parse_u32(&data[total_key])
        .ok_or_else(|| SearchError::InvalidResponse("缺少有效的搜索结果总数".to_owned()))?;
    let list = &data[list_key];
    if total == 0 || list.is_null() {
        return Ok((total, &[]));
    }
    let rows = list
        .as_array()
        .ok_or_else(|| SearchError::InvalidResponse("搜索结果列表格式不正确".to_owned()))?;
    Ok((total, rows))
}
