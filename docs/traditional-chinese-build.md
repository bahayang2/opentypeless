# 臺灣繁體中文與外部提示詞版本

目前原始碼整合上游 `v1.1.95`（`4e5aedb`）與本機繁體中文客製版。
下列建置指令適用於合併後的原始碼。

## 編輯提示詞

原始檔位於專案根目錄的 `prompts.zh-TW.txt`。建置會將它複製到 Cargo 執行檔所在目錄，
安裝包也會隨附這份資源。程式優先使用執行檔旁的同名檔案；只有該檔案不存在時，
才會讀取 Tauri 資源目錄中的同名檔案。Windows NSIS 會將此資源放在安裝目錄。
請編輯程式實際使用的檔案，完全結束程式後再重新啟動；不需重新編譯。

檔案是 UTF-8 純文字。每個段落以 `@@ 識別名稱` 開頭，
後面直到下一個段落之前都是該提示詞的內容。例如：

```text
@@ connection.test
你好
```

從 `v1.1.61` 升級時，請先備份舊提示詞檔，使用新版檔案作為基底，再移入自訂內容；
舊檔未包含新版需要的段落。請保留段落識別名稱及 `{{language}}`、`{{question}}` 等變數。
程式會檢查必要段落、重複識別名稱、空白內容及變數。兩處均缺檔，或選用的檔案無效時，
程式無法載入提示詞；無效的執行檔旁副本不會被資源副本掩蓋。
可在 PowerShell 執行以下指令檢查安裝目錄的提示詞檔案：

```powershell
$process = Start-Process .\opentypeless.exe -ArgumentList '--check-prompts' -Wait -PassThru
$process.ExitCode # 0 表示有效；1 表示無法載入或驗證失敗
```

搜尋路徑與啟動時的工作目錄無關。
文字以每次啟動時載入的版本為準；不提供執行期間的即時重載。
`zh-TW` 介面的潤色、BYOK 語音問答及內建場景會讀取外部檔；其他介面語系保留上游提示詞，
託管的雲端問答仍使用伺服器的提示詞。桌面版場景設定頁直接從後端取得提示詞。
使用者自訂場景、個別場景覆寫、字典及自訂潤色偏好仍保留在既有設定中。

## 繁體中文介面

新增 `zh-TW` 語系、繁體中文系統匣選單及繁體中文安裝介面，預設介面語言為繁體中文。
繁體語系以 [PR #126 的語系檔案](https://github.com/Yuri9527/opentypeless/blob/534154ae57018a743ee47eb3cbbeba4ac6c2860c/src/i18n/locales/zh-TW.json)
為基礎，再補足本次修改。保留原有語言切換功能及服務商、模型等專有名稱。
作業系統、外部 API 回傳的原始技術錯誤，以及使用者已有的歷史內容，不會被自動改寫。

## 建置

需要 Windows Node.js、Rust stable（含 rustfmt）與 Visual Studio C++ 建置工具及其 CMake 元件。
在專案根目錄執行：

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-windows.ps1
```

腳本會安裝鎖定版本的 npm 依賴，執行前後端測試，再產生 Windows NSIS 安裝包。
使用 Visual Studio 隨附的 CMake，不需另外安裝 CMake。
Node 測試程序會停用與 jsdom 衝突的 Node 內建 Web Storage，不影響應用程式內的瀏覽器儲存。
產物位於 `src-tauri\target\release\bundle\nsis\`。
腳本以 `--no-sign` 產生未簽署的安裝包，並只在該次建置關閉 `createUpdaterArtifacts`，
不需官方更新簽章私鑰。基礎組態保留上游發行設定。腳本最後會從暫存目錄執行
新建置的執行檔並檢查 `--check-prompts`，不會安裝或取代現有版本。

若日後要替換現有版本，請先結束 OpenTypeless，備份原安裝目錄與應用程式資料。
只有確實需要還原設定或資料時才還原資料備份，以免覆蓋安裝後新增的歷史紀錄。
官方更新可能覆蓋此客製版，請保留原始碼、安裝包與外部提示詞備份。
繁體輸出規則會送給語言模型；一般聽寫在未啟用潤色或潤色失敗時，仍可能直接輸出辨識原文。

安裝與備份目錄範例：`%LOCALAPPDATA%\OpenTypeless`、`%LOCALAPPDATA%\OpenTypelessBackups`。

## 本機 Fun-ASR-Nano 與 OpenTypeless

將 Nano 與 Whisper 分開部署，使用「本機／自訂 Whisper」的 OpenAI 相容協定。
填入自己的服務網址（示例：`https://asr.example.com/v1`）、模型與獨立金鑰。
用測試按鈕檢查語音辨識與靜音結果；切回時只還原原本的語音服務設定，不要覆蓋整份設定。
