# RTX 2080 Ti 本機聽寫：台灣華語、英文與句內中英切換

2026 年 12 月 12 日。本文整理原作者的資料與實驗建議，未在本機執行推論或訓練。

**建議先以 xVITA 為台灣華語基準，讓 Fun-ASR-Nano 在同一批錄音上獨立轉寫。** 若 Nano 經常救回 xVITA 漏掉的英文，才值得讓它接手可疑片段。若兩者都把相同的英文術語聽錯，先試短詞表；跨說話者仍反覆漏掉切換處的語音，再投資混語標註與 LoRA。直接改幾個權重缺少可驗證的聲音對應關係。

**公開結果能回答什麼**

| 來源 | 作者報告的結果 | 對本案的限制 |
| :--- | :--- | :--- |
| [xCloudinfo 的 Whisper-Large-v3-xVITA-zhTW 模型卡](https://huggingface.co/xCloudinfo/Whisper-Large-v3-xVITA-zhTW) | 962 句台灣華語，統一繁簡後，原版 large-v3 與 xVITA 的字元錯誤率（CER）分別為 5.94% 與 5.57%；直接對照繁體答案則為 33.26% 與 8.60%。 | 內容差距為 0.37 個百分點。作者把阿拉伯數字轉為中文數字，只計 CJK 字元。即使英文全漏，這項分數也可能不變。訓練配方未公開。 |
| [Fun-ASR 技術報告第 2 節、表 1](https://arxiv.org/html/2509.12508v4) | Nano 約 0.8B 參數。LibriSpeech clean 的英文詞錯誤率（WER）為 Nano 1.76%、原版 Whisper large-v3 1.86%；other 則為 4.33%、3.43%，排名反轉。 | 比較對象是原版 Whisper。不能套用 7.7B Fun-ASR 或多語版的結果，也無法藉此選出台灣口音或混語的贏家。 |
| [Peng 等，Interspeech 2023，第 3 表](https://www.isca-archive.org/interspeech_2023/peng23d_interspeech.pdf) | 在新加坡、馬來西亞的 SEAME 驗證集，Whisper Large 串接中文與英文語言詞元，相對預設提示的混合錯誤率（MER）下降 19%。 | 這是相對降幅，模型與口音都不同。另一語料 ASCEND 的最佳切換門檻也不同。值得比較提示策略，不能照搬門檻。 |

**先分清楚聽錯、寫錯和切錯**

以「請把 API gateway 部署到台北」為例。若只有「部署」變成簡體，查輸出設定；若 `gateway` 被翻成「閘道」，查轉寫任務與語言提示；若整段英文消失，先聽切段前後的錄音。保存原始轉寫、正規化結果和最後貼上的文字，才能定位錯誤發生在哪一層。

1. **音訊。** 保留原檔，從同一份 16 kHz 單聲道 PCM 取樣，檢查削波、收音過小與聲道相消。讓各模型自行提取特徵，[Whisper large-v3](https://huggingface.co/openai/whisper-large-v3) 用 128 個 Mel 頻帶，[Nano 設定](https://huggingface.co/FunAudioLLM/Fun-ASR-Nano-2512/blob/357fcbc8803764e675d06b9bdd00037ff72f8420/config.yaml) 用 80 個。短句先比整段和語音活動偵測（VAD）切段；長句在停頓切開、保留前後緩衝，再對齊重疊文字。降噪獨立比較，特別聽英文尾音與短縮寫有沒有被削掉。
2. **語言與詞表。** Whisper 固定 `task=transcribe`，分別比較自動偵測、`zh`、`en`。混語先試符合實際文體的 `initial_prompt`，例如「今天要更新 API gateway 和 PostgreSQL。」雙語特殊詞元須由能控制解碼起始序列的後端實作，直接輸入文字 `zh,en` 無法重現論文。[faster-whisper](https://github.com/SYSTRAN/faster-whisper/blob/master/faster_whisper/transcribe.py) 的 `hotwords` 與 [FunASR 的 `hotwords`](https://huggingface.co/FunAudioLLM/Fun-ASR-Nano-2512) 都應和空詞表比較。Nano 另比較不指定語言與明確指定單語，固定數字格式化設定。加入沒說出熱詞的反例，計算誤插次數。
3. **詞元偏置。** xVITA 除了訓練繁體輸出，還在 `generation_config.json` 封鎖部分簡體詞元。轉到 CTranslate2（CT2）時核對實際生效的 `suppress_tokens`，不可假設兩套設定相同。硬封鎖會排除候選；若解碼器支援分數調整，可只在詞組前綴吻合時小幅提高後續詞元分數。避免全域加重常見英文碎片，也別封鎖拉丁字母。繁轉台灣用字另計成後處理，保留原始專名。
4. **解碼與幻覺。** Whisper 先固定溫度 0，對照 `beam_size=1` 和 `5`。依 [Whisper 轉寫原始碼](https://github.com/openai/whisper/blob/main/whisper/transcribe.py)，無語音機率應配合平均對數機率判讀，壓縮率可提示重複迴圈。遇到長停頓後重複前文，試關閉 `condition_on_previous_text`，檢查跨段專名是否因此不一致。兩模型都要測靜音、鍵盤聲、音樂和小聲短詞。確認無語音就輸出空白，別讓第二模型替靜音補句子。

**什麼情況值得改權重**

| 方法 | 適用情況與成本 |
| :--- | :--- |
| 直接編輯權重 | [ROME](https://arxiv.org/abs/2202.05262) 研究 GPT 的事實關聯。它未證明有單一參數可控制台灣口音或切換語言。手調輸出層可能同時改變其他同音詞的機率。只需固定拼法時，先用可撤回的詞表。 |
| [LoRA](https://arxiv.org/abs/2106.09685) | 凍結基座，只學低秩增量。xVITA 可先在解碼器注意力的 `q_proj`、`v_proj` 試小秩，再比較加入編碼器末層是否改善口音。Nano 可分開比較只訓練音訊轉接層、只調 Qwen3 解碼器。上述 Nano 設定的 `use_lora` 為 `false`，轉接層也凍結，須確認可訓練參數及存檔範圍。 |
| [QLoRA](https://arxiv.org/abs/2305.14314) | 凍結 4 位元基座並訓練 LoRA。若記憶體主要耗在權重才優先考慮。音訊中間張量仍佔空間，還要確認量化核心、可替換線性層及 FP16 計算相容性。論文驗證的是語言模型，無法保證這兩個 ASR 模型的品質或速度。 |
| 全參數微調 | 適合有足夠多樣的配對錄音、局部調整仍無效時。按每參數 16 位元組估算，含半精度權重與梯度各 2、FP32 主副本 4、Adam 兩組狀態共 8，1.55B 約 24.8 GB，0.8B 約 12.8 GB，尚未算中間張量。本機實測可見 22 GiB，前者超出容量，後者須另計中間張量和現用服務。 |
| 持續學習 | 這是資料更新方式，能搭配 LoRA 或全參數微調。分批加入經同意且人工核對的修正錄音，混入舊版台灣華語、純英文與混語樣本，追蹤遺忘。只改過文風的最後文字不適合作逐字標籤。每批保留可回復版本，避免把模型自己的錯字反覆學回去。 |

[Yang 等，Interspeech 2025](https://www.isca-archive.org/interspeech_2025/yang25p_interspeech.html) 在 SEAME、ASRU2019 評估了凍結 Whisper 並訓練連續提示向量的做法。若要比較這種方法，須把訓練與自訂推論支援算入成本。一般文字提示無法載入這些向量。

**顯示記憶體與推論成本**

[NVIDIA 標準規格](https://www.nvidia.com/content/nvidiaGDC/zz/en_ZZ/geforce/graphics-cards/rtx-2080-ti.html)列出 11 GB GDDR6；這台機器的 `nvidia-smi` 顯示 22528 MiB。[CUDA 運算能力](https://developer.nvidia.com/cuda/gpus)為 7.5。[CT2 對照表](https://opennmt.net/CTranslate2/quantization.html)列出此級別的精度支援；本機 xVITA 使用 `int8_float16`。Nano 的本機設定指定 FP32，CT2 的轉換規則不適用。

按 [Whisper Large 的 1,550M 參數](https://github.com/openai/whisper)與 Nano 約 800M 計，FP16 純權重約 3.1 GB 和 1.6 GB。兩者相加仍未計入執行環境、快取、工作區與多候選解碼。先量單模型峰值，再決定是否同時常駐。訓練從單筆小批次、梯度累積開始，若中間張量佔用過高，可用梯度檢查點換取空間，代價是重算。

若瓶頸在解碼，可先比較[現成 xVITA Turbo](https://huggingface.co/xCloudinfo/Whisper-Large-v3-Turbo-xVITA-zhTW)。[原版 Turbo](https://huggingface.co/openai/whisper-large-v3-turbo) 把解碼器從 32 層縮至 4 層後再微調，直接刪層或把零散權重設零不能推定有相同效果。自行[蒸餾](https://arxiv.org/abs/2311.00430)還要產生、篩選教師逐字稿並訓練學生，尤其需人工覆核英文漏字。部署 LoRA 時先把增量合回相符版本的浮點基座，再轉換與量化，比對合併前後的逐字稿。兩個架構與詞表不同的模型不能逐層平均權重；同基座多個增量也可能互相抵銷。

**備援與重評分的採用條件**

先在留出資料上統計「只有 Nano 正確」、「只有 xVITA 正確」和「兩者都錯」的比例。若可互補，再用低信心、異常重複或有語音卻空白等訊號觸發一次備援。若主要問題是高信心漏英，另量這些規則能攔到多少漏英案例。漏接太多就重選主模型或補混語資料。

[CT2 的 Whisper.generate](https://opennmt.net/CTranslate2/python/ctranslate2.models.Whisper.html) 可指定 `num_hypotheses`、`return_scores`，也能重用編碼結果。先看候選中最佳答案與第一名的 MER 差距。差距小就不值得重排；差距大才用驗證集校準長度、聲音條件下的序列分數、術語吻合與重複懲罰。不同模型的詞元與分數尺度不同，不能直接比較原始分數。只選現有候選，避免自由改寫補入未說的內容。

**驗收方式。** 依說話者和錄音場次隔離訓練、驗證、測試集。固定大小寫、數字、縮寫和標點規則，分報台灣華語原始繁體 CER、繁簡統一 CER、純英文 WER、混語 MER（中文按字、英文按詞，編輯距離除以參考單位數）。另列切換點附近的英文刪除率、專名召回率、靜音誤輸出率及每分鐘需手改的字詞數。每次只動一項設定，保留各組樣本數與按說話者重抽樣的信賴區間。

聽寫延遲從放開按鍵算到文字貼上，冷啟動與暖機分報中位數和第 95 百分位，另記首次可見文字、切段等待、推論時間除以音長、峰值顯存與備援比例。循序備援的平均額外時間約為「觸發率 × 觸發後平均額外耗時」，尾端延遲仍須逐筆量。只有在混語修正量下降、兩種單語與靜音表現符合事先約定的容許值、且尾端延遲在預算內時，才採用較複雜的方案。
