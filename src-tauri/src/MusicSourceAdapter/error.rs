use std::fmt;

#[derive(Debug)]
pub enum SearchError {
    InvalidQuery,
    InvalidSearchType,
    UnsupportedSource(String),
    InvalidResponse(String),
    Network(String),
}

impl fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidQuery => write!(formatter, "搜索关键词不能为空"),
            Self::InvalidSearchType => write!(formatter, "搜索类型不受支持"),
            Self::UnsupportedSource(source) => write!(formatter, "音乐来源不受支持: {source}"),
            Self::InvalidResponse(message) => write!(formatter, "音乐平台返回数据异常: {message}"),
            Self::Network(message) => write!(formatter, "网络请求失败: {message}"),
        }
    }
}

impl From<String> for SearchError {
    fn from(message: String) -> Self {
        Self::InvalidResponse(message)
    }
}

impl std::error::Error for SearchError {}
