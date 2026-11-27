use tauri::{
    AppHandle, Wry,
    menu::{AboutMetadata, Menu, PredefinedMenuItem, Submenu},
};

struct MenuLabels {
    file: &'static str,
    edit: &'static str,
    view: &'static str,
    window: &'static str,
    help: &'static str,
    about: &'static str,
    services: &'static str,
    hide: &'static str,
    hide_others: &'static str,
    show_all: &'static str,
    quit: &'static str,
    close_window: &'static str,
    undo: &'static str,
    redo: &'static str,
    cut: &'static str,
    copy: &'static str,
    paste: &'static str,
    select_all: &'static str,
    fullscreen: &'static str,
    minimize: &'static str,
    zoom: &'static str,
}

pub(super) fn apply(app: &AppHandle<Wry>, locale: &str) -> tauri::Result<()> {
    app.set_menu(build(app, locale)?)?;
    Ok(())
}

fn build(app: &AppHandle<Wry>, locale: &str) -> tauri::Result<Menu<Wry>> {
    let labels = labels(locale);
    let about_metadata = AboutMetadata {
        name: Some("StrMusic".to_owned()),
        version: Some(app.package_info().version.to_string()),
        copyright: app.config().bundle.copyright.clone(),
        ..Default::default()
    };

    let app_menu = Submenu::with_items(
        app,
        "StrMusic",
        true,
        &[
            &PredefinedMenuItem::about(app, Some(labels.about), Some(about_metadata))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, Some(labels.services))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(labels.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(labels.hide_others))?,
            &PredefinedMenuItem::show_all(app, Some(labels.show_all))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some(labels.quit))?,
        ],
    )?;

    let file_menu = Submenu::with_items(
        app,
        labels.file,
        true,
        &[&PredefinedMenuItem::close_window(
            app,
            Some(labels.close_window),
        )?],
    )?;

    let edit_menu = Submenu::with_items(
        app,
        labels.edit,
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(labels.undo))?,
            &PredefinedMenuItem::redo(app, Some(labels.redo))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some(labels.cut))?,
            &PredefinedMenuItem::copy(app, Some(labels.copy))?,
            &PredefinedMenuItem::paste(app, Some(labels.paste))?,
            &PredefinedMenuItem::select_all(app, Some(labels.select_all))?,
        ],
    )?;

    let view_menu = Submenu::with_items(
        app,
        labels.view,
        true,
        &[&PredefinedMenuItem::fullscreen(
            app,
            Some(labels.fullscreen),
        )?],
    )?;

    let window_menu = Submenu::with_items(
        app,
        labels.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(labels.minimize))?,
            &PredefinedMenuItem::maximize(app, Some(labels.zoom))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, Some(labels.close_window))?,
        ],
    )?;

    let help_menu = Submenu::with_items(app, labels.help, true, &[])?;

    Menu::with_items(
        app,
        &[
            &app_menu,
            &file_menu,
            &edit_menu,
            &view_menu,
            &window_menu,
            &help_menu,
        ],
    )
}

fn labels(locale: &str) -> MenuLabels {
    match locale {
        "zh-TW" => MenuLabels {
            file: "檔案",
            edit: "編輯",
            view: "顯示",
            window: "視窗",
            help: "說明",
            about: "關於 StrMusic",
            services: "服務",
            hide: "隱藏 StrMusic",
            hide_others: "隱藏其他",
            show_all: "全部顯示",
            quit: "結束 StrMusic",
            close_window: "關閉視窗",
            undo: "還原",
            redo: "重做",
            cut: "剪下",
            copy: "拷貝",
            paste: "貼上",
            select_all: "全選",
            fullscreen: "進入全螢幕",
            minimize: "縮到最小",
            zoom: "縮放",
        },
        "ko-KR" => MenuLabels {
            file: "파일",
            edit: "편집",
            view: "보기",
            window: "윈도우",
            help: "도움말",
            about: "StrMusic 정보",
            services: "서비스",
            hide: "StrMusic 가리기",
            hide_others: "다른 항목 가리기",
            show_all: "모두 보기",
            quit: "StrMusic 종료",
            close_window: "윈도우 닫기",
            undo: "실행 취소",
            redo: "실행 복귀",
            cut: "오려두기",
            copy: "복사하기",
            paste: "붙여넣기",
            select_all: "모두 선택",
            fullscreen: "전체 화면 전환",
            minimize: "최소화",
            zoom: "확대/축소",
        },
        "ja-JP" => MenuLabels {
            file: "ファイル",
            edit: "編集",
            view: "表示",
            window: "ウインドウ",
            help: "ヘルプ",
            about: "StrMusicについて",
            services: "サービス",
            hide: "StrMusicを隠す",
            hide_others: "ほかを隠す",
            show_all: "すべてを表示",
            quit: "StrMusicを終了",
            close_window: "ウインドウを閉じる",
            undo: "取り消す",
            redo: "やり直す",
            cut: "カット",
            copy: "コピー",
            paste: "ペースト",
            select_all: "すべてを選択",
            fullscreen: "フルスクリーンに切り替え",
            minimize: "しまう",
            zoom: "拡大/縮小",
        },
        "zh-CN" => MenuLabels {
            file: "文件",
            edit: "编辑",
            view: "显示",
            window: "窗口",
            help: "帮助",
            about: "关于 StrMusic",
            services: "服务",
            hide: "隐藏 StrMusic",
            hide_others: "隐藏其他",
            show_all: "全部显示",
            quit: "退出 StrMusic",
            close_window: "关闭窗口",
            undo: "撤销",
            redo: "重做",
            cut: "剪切",
            copy: "复制",
            paste: "粘贴",
            select_all: "全选",
            fullscreen: "进入全屏",
            minimize: "最小化",
            zoom: "缩放",
        },
        _ => MenuLabels {
            file: "File",
            edit: "Edit",
            view: "View",
            window: "Window",
            help: "Help",
            about: "About StrMusic",
            services: "Services",
            hide: "Hide StrMusic",
            hide_others: "Hide Others",
            show_all: "Show All",
            quit: "Quit StrMusic",
            close_window: "Close Window",
            undo: "Undo",
            redo: "Redo",
            cut: "Cut",
            copy: "Copy",
            paste: "Paste",
            select_all: "Select All",
            fullscreen: "Toggle Full Screen",
            minimize: "Minimize",
            zoom: "Zoom",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_the_selected_locale() {
        assert_eq!(labels("zh-CN").file, "文件");
        assert_eq!(labels("zh-TW").file, "檔案");
        assert_eq!(labels("en-US").file, "File");
        assert_eq!(labels("ko-KR").file, "파일");
        assert_eq!(labels("ja-JP").file, "ファイル");
        assert_eq!(labels("unsupported").file, "File");
    }
}
