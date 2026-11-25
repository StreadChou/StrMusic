use std::fmt;

#[derive(Debug)]
pub enum SearchError {
    InvalidQuery,
    InvalidResponse(String),
    Network(String),
}

impl fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidQuery => write!(formatter, "搜索关键词不能为空"),
            Self::InvalidResponse(message) => write!(formatter, "音乐平台返回数据异常: {message}"),
            Self::Network(message) => write!(formatter, "网络请求失败: {message}"),
        }
    }
}

impl std::error::Error for SearchError {}
