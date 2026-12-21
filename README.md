# shotmark (Rune)

Windows 上的截圖標註小工具：用 Snipping Tool 截圖後點通知，就能加上箭頭、手繪圈、螢光筆和文字，再複製回剪貼簿或存成 PNG / WebP。

這是 [shotmark](https://github.com/xyzith/shotmark)（Tauri 版）用 [Rune](https://github.com/anomalyco/rune) 改寫的原生版本，功能相同，主要差在啟動速度和記憶體：

| | Rune 版 | Tauri 版 |
|---|---|---|
| 開啟到畫面完成（熱啟動） | 約 150–240 ms | 約 440–690 ms |
| 從系統匣叫回視窗 | 約 30–100 ms | — |
| 記憶體 | 約 66 MB | 約 5 MB＋WebView 約 175 MB |

冷啟動（開機後或剛更新完第一次開）Rune 版約 2 秒，比 Tauri 版慢。

## 安裝

1. 取得 `shotmark-windows-x86_64.zip`（打包方式見下方「開發」）。
2. 解壓到固定位置，例如 `%LOCALAPPDATA%\Programs\shotmark-rune\`，需要的話自己建開始功能表捷徑。
3. 執行 `shotmark.exe`。第一次執行會開啟開機自動啟動（系統匣選單可關）。

移除：系統匣選單取消「開機自動啟動」、結束程式，再刪掉資料夾。

和 Tauri 版同時常駐的話，每次截圖會跳兩則通知，建議只留一個。

## 使用

- **截圖**：用 Snipping Tool（Win+Shift+S）截圖，shotmark 會跳出「已擷取螢幕畫面」通知，點一下就開啟標註。也可以按系統匣圖示，或在視窗裡按 Ctrl+V 貼上剪貼簿的圖。
- **工具**：箭頭（放開後可輸入標籤）、手繪橢圓、文字、螢光筆（自動鎖水平或垂直）。用箭頭工具點住既有的標註可以拖曳移動。
- **輸入文字**：直接在畫布上打字，Enter 確定、Esc 取消。
- **快捷鍵**：Ctrl+Z 復原、Ctrl+Y / Ctrl+Shift+Z 重做、Delete 刪除選取的標註、Ctrl+V 貼上。
- **輸出**：複製成果到剪貼簿，或存成 PNG / WebP（WebP 為無損，圖最大約 4096×4096）。輸出解析度與原圖相同。
- **系統匣**：左鍵開啟最新的截圖；右鍵選單可暫停偵測、切換開機自動啟動、結束。關閉視窗只會隱藏，程式繼續常駐。

## 開發

在 WSL 編輯，用 Windows 的 cargo 建置與執行。建置方式、`tools/` 腳本、Rune inspect MCP 和踩過的坑都寫在 [CLAUDE.md](CLAUDE.md)。

```bash
cargo test                                   # 單元測試（WSL）
tools/win-cargo build -p shotmark            # Windows debug build
tools/win-run                                # 帶 inspect pipe 啟動
tools/e2e && tools/e2e-more                  # 端對端測試
tools/win-cargo build --release -p shotmark  # release build
```

打包 zip（在 `app/` 下用 Windows 端的 `rune` 執行）：

```
rune bundle --bin-path <release 的 shotmark.exe> --name shotmark --id com.shotmark.rune --icon icons\icon.png --format win-zip
```

需要 Rust 1.99.1（`rust-toolchain.toml` 已鎖定）和 `rune-cli`（`cargo +1.99.1 install --git https://github.com/anomalyco/rune --rev <rev> rune-cli`，rev 與 `app/Cargo.toml` 相同）。
