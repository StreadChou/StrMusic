use super::base::{value_string, value_u32};
use crate::MusicSourceAdapter::models::{
    CoverRef, PlaylistCatalog, PlaylistItem, PlaylistSort, PlaylistTag, PlaylistTagGroup, SourceId,
};
use reqwest::{Client, RequestBuilder};
use serde_json::Value;

pub async fn load(
    client: &Client,
    source: SourceId,
    sort: Option<&str>,
    tag: Option<&str>,
    page: u32,
    page_size: u32,
) -> Result<PlaylistCatalog, String> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 48);
    match source {
        SourceId::Kuwo => {
            kuwo(
                client,
                sort.filter(|value| !value.is_empty()).unwrap_or("hot"),
                tag,
                page,
                page_size,
            )
            .await
        }
        SourceId::Kugou => {
            kugou(
                client,
                sort.filter(|value| !value.is_empty()).unwrap_or("5"),
                tag,
                page,
                page_size,
            )
            .await
        }
        SourceId::Netease => {
            netease(
                client,
                sort.filter(|value| !value.is_empty()).unwrap_or("hot"),
                tag,
                page,
                page_size,
            )
            .await
        }
        SourceId::Qq => {
            qq(
                client,
                sort.filter(|value| !value.is_empty()).unwrap_or("-1"),
                tag,
                page,
                page_size,
            )
            .await
        }
        SourceId::Migu => migu(client, tag, page, page_size).await,
    }
}

async fn json(request: RequestBuilder) -> Result<Value, String> {
    let response = request
        .send()
        .await
        .map_err(|error| format!("歌单请求失败：{}", error.without_url()))?
        .error_for_status()
        .map_err(|error| format!("歌单请求失败：{}", error.without_url()))?;
    response
        .json()
        .await
        .map_err(|error| format!("歌单数据无法解析：{}", error.without_url()))
}

fn text(value: &Value, keys: &[&str]) -> Option<String> {
    let value = value_string(value, keys);
    (!value.is_empty()).then_some(value)
}

fn image(value: &Value, keys: &[&str]) -> Option<CoverRef> {
    text(value, keys).and_then(CoverRef::image)
}

#[allow(clippy::too_many_arguments)]
fn item(
    source: &str,
    source_name: &str,
    value: &Value,
    id_keys: &[&str],
    title_keys: &[&str],
    author_keys: &[&str],
    count_keys: &[&str],
    cover_keys: &[&str],
    play_keys: &[&str],
) -> Option<PlaylistItem> {
    let id = text(value, id_keys)?;
    let title = text(value, title_keys)?;
    Some(PlaylistItem {
        id,
        title,
        author: text(value, author_keys).unwrap_or_default(),
        description: text(value, &["desc", "intro", "description"]).unwrap_or_default(),
        song_count: value_u32(&value[count_keys.first().copied().unwrap_or("")]),
        source: source.to_owned(),
        source_name: source_name.to_owned(),
        cover: image(value, cover_keys),
        play_count: text(value, play_keys),
    })
}

#[allow(clippy::too_many_arguments)]
fn catalog(
    source: &str,
    source_name: &str,
    sorts: Vec<PlaylistSort>,
    tag_groups: Vec<PlaylistTagGroup>,
    hot_tags: Vec<PlaylistTag>,
    items: Vec<PlaylistItem>,
    page: u32,
    page_size: u32,
    total: u32,
) -> PlaylistCatalog {
    PlaylistCatalog {
        source: source.to_owned(),
        source_name: source_name.to_owned(),
        sorts,
        tag_groups,
        hot_tags,
        items,
        page,
        page_size,
        total,
        total_pages: total.div_ceil(page_size).max(1),
    }
}

fn tag_group(name: String, values: impl IntoIterator<Item = (String, String)>) -> PlaylistTagGroup {
    PlaylistTagGroup {
        name,
        tags: values
            .into_iter()
            .map(|(id, name)| PlaylistTag { id, name })
            .collect(),
    }
}

async fn kuwo(
    client: &Client,
    sort: &str,
    tag: Option<&str>,
    page: u32,
    size: u32,
) -> Result<PlaylistCatalog, String> {
    let tag_body = json(client.get("https://wapi.kuwo.cn/api/pc/classify/playlist/getTagList?cmd=rcm_keyword_playlist&user=0&prod=kwplayer_pc_9.0.5.0&vipver=9.0.5.0&source=kwplayer_pc_9.0.5.0&loginUid=0&loginSid=0&appUid=76039576")).await?;
    let hot_body = json(client.get(
        "https://wapi.kuwo.cn/api/pc/classify/playlist/getRcmTagList?loginUid=0&appUid=76039576",
    ))
    .await?;
    let groups = tag_body["data"].as_array().map_or_else(Vec::new, |groups| {
        groups
            .iter()
            .map(|group| {
                tag_group(
                    value_string(group, &["name"]),
                    group["data"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|tag| {
                            let id = value_string(tag, &["id"]);
                            let digest = value_string(tag, &["digest"]);
                            (!id.is_empty() && !digest.is_empty())
                                .then(|| (format!("{id}-{digest}"), value_string(tag, &["name"])))
                        }),
                )
            })
            .collect()
    });
    let hot_tags = hot_body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| group["data"].as_array().into_iter().flatten())
        .filter_map(|tag| {
            let id = value_string(tag, &["id"]);
            let digest = value_string(tag, &["digest"]);
            (!id.is_empty() && !digest.is_empty()).then(|| PlaylistTag {
                id: format!("{id}-{digest}"),
                name: value_string(tag, &["name"]),
            })
        })
        .collect::<Vec<_>>();
    let body = if let Some(tag) = tag {
        let (id, digest) = tag.split_once('-').unwrap_or((tag, "10000"));
        if digest == "43" {
            let url = format!(
                "https://mobileinterfaces.kuwo.cn/er.s?type=get_pc_qz_data&f=web&id={id}&prod=pc"
            );
            json(client.get(url)).await?
        } else {
            let url = format!(
                "https://wapi.kuwo.cn/api/pc/classify/playlist/getTagPlayList?loginUid=0&appUid=76039576&pn={page}&id={id}&rn={size}"
            )
            .replace("&rn=", &format!("&digest={digest}&rn="));
            json(client.get(url)).await?
        }
    } else {
        let url = format!(
            "https://wapi.kuwo.cn/api/pc/classify/playlist/getRcmPlayList?loginUid=0&appUid=76039576&pn={page}&rn={size}&order={sort}"
        );
        json(client.get(url)).await?
    };
    let data = &body["data"];
    let total = if tag.is_some_and(|value| value.ends_with("-43")) {
        body.as_array()
            .into_iter()
            .flatten()
            .map(|group| group["list"].as_array().map_or(0, Vec::len) as u32)
            .sum()
    } else {
        value_u32(&data["total"])
    };
    let items = if tag.is_some_and(|value| value.ends_with("-43")) {
        body.as_array()
            .into_iter()
            .flatten()
            .flat_map(|group| group["list"].as_array().into_iter().flatten())
            .filter_map(|row| {
                let id = text(row, &["id"])?;
                let title = text(row, &["name"])?;
                Some(PlaylistItem {
                    id,
                    title,
                    author: String::new(),
                    description: text(row, &["desc"]).unwrap_or_default(),
                    song_count: 0,
                    source: "kw".to_owned(),
                    source_name: "酷我音乐".to_owned(),
                    cover: image(row, &["img", "pc_new_focus"]),
                    play_count: None,
                })
            })
            .collect()
    } else {
        data["data"].as_array().map_or_else(Vec::new, |rows| {
            rows.iter()
                .filter_map(|row| {
                    item(
                        "kw",
                        "酷我音乐",
                        row,
                        &["id"],
                        &["name"],
                        &["uname"],
                        &["total"],
                        &["img"],
                        &["listencnt"],
                    )
                })
                .collect()
        })
    };
    Ok(catalog(
        "kw",
        "酷我音乐",
        vec![sort_item("hot", "最热"), sort_item("new", "最新")],
        groups,
        hot_tags,
        items,
        page,
        size,
        total,
    ))
}

async fn kugou(
    client: &Client,
    sort: &str,
    tag: Option<&str>,
    page: u32,
    size: u32,
) -> Result<PlaylistCatalog, String> {
    let info =
        json(client.get(
            "http://www2.kugou.kugou.com/yueku/v9/special/getSpecial?is_smarty=1&cdn=cdn&t=5&c=",
        ))
        .await?;
    let groups = info["data"]["tagids"]
        .as_object()
        .map_or_else(Vec::new, |groups| {
            groups
                .iter()
                .map(|(name, group)| {
                    tag_group(
                        name.clone(),
                        group["data"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|tag| {
                                let id = value_string(tag, &["id"]);
                                (!id.is_empty()).then(|| (id, value_string(tag, &["name"])))
                            }),
                    )
                })
                .collect()
        });
    let hot_tags = info["data"]["hotTag"]["data"]
        .as_object()
        .into_iter()
        .flat_map(|map| map.values())
        .map(|tag| PlaylistTag {
            id: value_string(tag, &["special_id"]),
            name: value_string(tag, &["special_name"]),
        })
        .filter(|tag| !tag.id.is_empty() && !tag.name.is_empty())
        .collect();
    let tag_id = tag.unwrap_or("");
    let url = format!(
        "http://www2.kugou.kugou.com/yueku/v9/special/getSpecial?is_ajax=1&cdn=cdn&t={sort}&c={tag_id}&p={page}"
    );
    let body = json(client.get(url)).await?;
    let rows = body["special_db"].as_array().cloned().unwrap_or_default();
    let items = rows
        .iter()
        .filter_map(|row| {
            item(
                "kg",
                "酷狗音乐",
                row,
                &["specialid"],
                &["specialname"],
                &["nickname", "author"],
                &["songcount"],
                &["img", "imgurl"],
                &["total_play_count", "play_count"],
            )
        })
        .collect::<Vec<_>>();
    let total = value_u32(&info["data"]["params"]["total"]).max(items.len() as u32);
    Ok(catalog(
        "kg",
        "酷狗音乐",
        vec![
            sort_item("5", "推荐"),
            sort_item("6", "最热"),
            sort_item("7", "最新"),
            sort_item("3", "热藏"),
            sort_item("8", "飙升"),
        ],
        groups,
        hot_tags,
        items,
        page,
        size,
        total,
    ))
}

async fn netease(
    client: &Client,
    sort: &str,
    tag: Option<&str>,
    page: u32,
    size: u32,
) -> Result<PlaylistCatalog, String> {
    let categories = [
        (
            "语种",
            &["华语", "欧美", "日语", "韩语", "粤语", "小语种"][..],
        ),
        (
            "风格",
            &["流行", "古典", "摇滚", "民谣", "电子", "轻音乐"][..],
        ),
        (
            "场景",
            &["学习", "工作", "运动", "旅行", "夜晚", "清晨"][..],
        ),
        ("年代", &["70后", "80后", "90后", "00后"][..]),
    ];
    let groups = categories
        .iter()
        .map(|(name, tags)| {
            tag_group(
                (*name).to_owned(),
                tags.iter()
                    .map(|tag| ((*tag).to_owned(), (*tag).to_owned())),
            )
        })
        .collect::<Vec<_>>();
    let hot_tags = ["流行", "经典", "伤感", "治愈", "网络歌曲", "ACG"]
        .into_iter()
        .map(|name| PlaylistTag {
            id: name.to_owned(),
            name: name.to_owned(),
        })
        .collect();
    let offset = (page - 1) * size;
    let url = format!(
        "https://music.163.com/api/playlist/list?cat={}&order={sort}&limit={size}&offset={offset}",
        urlencoding::encode(tag.unwrap_or("全部"))
    );
    let body = json(client.get(url)).await?;
    let total = value_u32(&body["total"]);
    let items = body["playlists"].as_array().map_or_else(Vec::new, |rows| {
        rows.iter()
            .filter_map(|row| {
                let id = text(row, &["id"])?;
                let title = text(row, &["name"])?;
                Some(PlaylistItem {
                    id,
                    title,
                    author: text(&row["creator"], &["nickname"]).unwrap_or_default(),
                    description: text(row, &["description"]).unwrap_or_default(),
                    song_count: value_u32(&row["trackCount"]),
                    source: "wy".to_owned(),
                    source_name: "网易云音乐".to_owned(),
                    cover: image(row, &["coverImgUrl"]),
                    play_count: text(row, &["playCount"]),
                })
            })
            .collect()
    });
    Ok(catalog(
        "wy",
        "网易云音乐",
        vec![sort_item("hot", "最热")],
        groups,
        hot_tags,
        items,
        page,
        size,
        total,
    ))
}

async fn qq(
    client: &Client,
    sort: &str,
    tag: Option<&str>,
    page: u32,
    size: u32,
) -> Result<PlaylistCatalog, String> {
    let tag_url = "https://u.y.qq.com/cgi-bin/musicu.fcg?loginUin=0&hostUin=0&format=json&inCharset=utf-8&outCharset=utf-8&notice=0&platform=wk_v15.json&needNewCode=0&data=%7B%22tags%22%3A%7B%22method%22%3A%22get_all_categories%22%2C%22param%22%3A%7B%22qq%22%3A%22%22%7D%2C%22module%22%3A%22playlist.PlaylistAllCategoriesServer%22%7D%7D";
    let tag_body = json(client.get(tag_url)).await?;
    let groups = tag_body["tags"]["data"]["v_group"]
        .as_array()
        .map_or_else(Vec::new, |rows| {
            rows.iter()
                .map(|group| {
                    tag_group(
                        value_string(group, &["group_name"]),
                        group["v_item"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|tag| {
                                let id = value_string(tag, &["id"]);
                                (!id.is_empty()).then(|| (id, value_string(tag, &["name"])))
                            }),
                    )
                })
                .collect()
        });
    let hot_tags = groups
        .first()
        .map(|group| group.tags.clone())
        .unwrap_or_default();
    let category_id = tag
        .or_else(|| (sort != "-1").then_some(sort))
        .unwrap_or("3317");
    let payload = serde_json::json!({"comm":{"cv":1602,"ct":20},"playlist":{"method":"get_category_content","param":{"titleid":category_id.parse::<u32>().unwrap_or(3317),"caller":"0","category_id":category_id.parse::<u32>().unwrap_or(3317),"size":size,"page":page-1,"use_page":1},"module":"playlist.PlayListCategoryServer"}});
    let url = format!(
        "https://u.y.qq.com/cgi-bin/musicu.fcg?loginUin=0&hostUin=0&format=json&inCharset=utf-8&outCharset=utf-8&notice=0&platform=wk_v15.json&needNewCode=0&data={}",
        urlencoding::encode(&payload.to_string())
    );
    let body = json(client.get(url)).await?;
    let data = &body["playlist"]["data"]["content"];
    let total = value_u32(&data["total_cnt"]);
    let items = data["v_item"].as_array().map_or_else(Vec::new, |rows| {
        rows.iter()
            .filter_map(|row| {
                let basic = &row["basic"];
                let id = text(basic, &["tid"])?;
                let title = text(basic, &["title"])?;
                Some(PlaylistItem {
                    id,
                    title,
                    author: text(&basic["creator"], &["nick"]).unwrap_or_default(),
                    description: text(basic, &["desc"]).unwrap_or_default(),
                    song_count: value_u32(&basic["song_cnt"]),
                    source: "tx".to_owned(),
                    source_name: "QQ 音乐".to_owned(),
                    cover: image(&basic["cover"], &["medium_url", "default_url"]),
                    play_count: text(basic, &["play_cnt"]),
                })
            })
            .collect()
    });
    Ok(catalog(
        "tx",
        "QQ 音乐",
        vec![
            sort_item("-1", "推荐"),
            sort_item("3", "最热"),
            sort_item("2", "最新"),
        ],
        groups,
        hot_tags,
        items,
        page,
        size,
        total,
    ))
}

async fn migu(
    client: &Client,
    tag: Option<&str>,
    page: u32,
    size: u32,
) -> Result<PlaylistCatalog, String> {
    let tag_body = json(
        client.get("https://app.c.nf.migu.cn/pc/v1.0/template/musiclistplaza-taglist/release"),
    )
    .await?;
    let groups = tag_body["data"].as_array().map_or_else(Vec::new, |rows| {
        rows.iter()
            .enumerate()
            .map(|(index, group)| {
                tag_group(
                    value_string(&group["header"], &["title"]).if_empty(|| {
                        if index == 0 {
                            "热门".to_owned()
                        } else {
                            format!("分类 {}", index)
                        }
                    }),
                    group["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|tag| {
                            let texts = tag["texts"].as_array()?;
                            Some((
                                texts.get(1)?.as_str()?.to_owned(),
                                texts.first()?.as_str()?.to_owned(),
                            ))
                        }),
                )
            })
            .collect()
    });
    let hot_tags = groups
        .first()
        .map(|group| group.tags.clone())
        .unwrap_or_default();
    let url = if let Some(tag) = tag {
        format!(
            "https://app.c.nf.migu.cn/pc/v1.0/template/musiclistplaza-listbytag/release?pageNumber={page}&templateVersion=2&tagId={tag}"
        )
    } else {
        format!(
            "https://app.c.nf.migu.cn/pc/bmw/page-data/playlist-square-recommend/v1.0?templateVersion=2&pageNo={page}"
        )
    };
    let body = json(client.get(url)).await?;
    let mut rows = Vec::new();
    if tag.is_some() {
        collect_migu_rows(&body["data"]["contentItemList"], &mut rows);
    } else {
        collect_migu_rows(&body["data"]["contents"], &mut rows);
    }
    let items = rows
        .iter()
        .filter_map(|row| {
            let id = value_string(row, &["resId", "contentId"]);
            let title = value_string(row, &["title", "contentName", "txt"]);
            (!id.is_empty() && !title.is_empty()).then(|| PlaylistItem {
                id,
                title,
                author: String::new(),
                description: String::new(),
                song_count: 0,
                source: "mg".to_owned(),
                source_name: "咪咕音乐".to_owned(),
                cover: image(row, &["imageUrl", "img"]),
                play_count: row["barList"]
                    .as_array()
                    .and_then(|values| values.first())
                    .and_then(|value| text(value, &["title"])),
            })
        })
        .collect::<Vec<_>>();
    let total = items.len() as u32;
    Ok(catalog(
        "mg",
        "咪咕音乐",
        vec![sort_item("recommend", "推荐")],
        groups,
        hot_tags,
        items,
        page,
        size,
        total,
    ))
}

fn collect_migu_rows(value: &Value, rows: &mut Vec<Value>) {
    if !value.is_object() {
        if let Some(values) = value.as_array() {
            for value in values {
                collect_migu_rows(value, rows);
            }
        }
        return;
    }
    if value.get("resId").is_some() || value.get("contentId").is_some() {
        rows.push(value.clone());
        return;
    }
    for key in ["contents", "contentItemList", "itemList"] {
        if let Some(values) = value.get(key) {
            collect_migu_rows(values, rows);
        }
    }
}

fn sort_item(id: &str, name: &str) -> PlaylistSort {
    PlaylistSort {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

trait EmptyIf {
    fn if_empty(self, fallback: impl FnOnce() -> String) -> String;
}
impl EmptyIf for String {
    fn if_empty(self, fallback: impl FnOnce() -> String) -> String {
        if self.is_empty() { fallback() } else { self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_kuwo_catalog_from_live_endpoint() {
        let client = Client::builder()
            .user_agent("StrMusic/0.1")
            .build()
            .expect("client");
        let result =
            tauri::async_runtime::block_on(load(&client, SourceId::Kuwo, Some("hot"), None, 1, 6))
                .expect("kuwo catalog");
        assert!(!result.items.is_empty(), "kuwo returned no playlist items");
        assert!(!result.tag_groups.is_empty(), "kuwo returned no tag groups");
    }

    #[test]
    fn load_kuwo_zone_tag_from_live_endpoint() {
        let client = Client::builder()
            .user_agent("StrMusic/0.1")
            .build()
            .expect("client");
        let result = tauri::async_runtime::block_on(load(
            &client,
            SourceId::Kuwo,
            Some("hot"),
            Some("211-43"),
            1,
            6,
        ))
        .expect("kuwo zone catalog");
        assert!(
            !result.items.is_empty(),
            "kuwo zone returned no playlist items"
        );
    }

    #[test]
    fn load_all_catalog_sources_from_live_endpoints() {
        let client = Client::builder()
            .user_agent("StrMusic/0.1")
            .build()
            .expect("client");
        for source in [
            SourceId::Kuwo,
            SourceId::Kugou,
            SourceId::Netease,
            SourceId::Qq,
            SourceId::Migu,
        ] {
            let result = tauri::async_runtime::block_on(load(&client, source, None, None, 1, 6))
                .unwrap_or_else(|error| panic!("{source:?} catalog failed: {error}"));
            eprintln!(
                "{source:?}: items={} tags={} groups={}",
                result.items.len(),
                result.hot_tags.len(),
                result.tag_groups.len()
            );
            assert!(
                !result.items.is_empty(),
                "{source:?} returned no playlist items"
            );
        }
    }
}
