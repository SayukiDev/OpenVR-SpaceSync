// SPDX-License-Identifier: AGPL-3.0-only
// 5-language localization table (EN / JA / ZH / KO / UK), ported from Localization.cpp & Localization_uk.inc.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    English = 0,
    Japanese = 1,
    Chinese = 2,
    // Ukrainian keeps index 3 so profiles saved by earlier builds of this fork stay valid;
    // upstream's Korean (3 there) is 4 here (matches include/overlay/Localization.h).
    Ukrainian = 3,
    Korean = 4,
}

impl Lang {
    pub const ALL: [Lang; 5] = [
        Lang::English,
        Lang::Japanese,
        Lang::Chinese,
        Lang::Ukrainian,
        Lang::Korean,
    ];

    pub fn from_index(i: usize) -> Self {
        match i {
            1 => Lang::Japanese,
            2 => Lang::Chinese,
            3 => Lang::Ukrainian,
            4 => Lang::Korean,
            _ => Lang::English,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::English => "English",
            Lang::Japanese => "日本語",
            Lang::Chinese => "中文",
            Lang::Korean => "한국어",
            Lang::Ukrainian => "Українська",
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Lang::English => "EN",
            Lang::Japanese => "JA",
            Lang::Chinese => "ZH",
            Lang::Korean => "KO",
            Lang::Ukrainian => "UK",
        }
    }
}

struct Entry {
    en: &'static str,
    ja: &'static str,
    zh: &'static str,
    ko: &'static str,
    uk: &'static str,
}

pub fn tr(lang: Lang, english: &'static str) -> &'static str {
    if lang == Lang::English || english.is_empty() {
        return english;
    }
    for e in TABLE {
        if e.en == english {
            let out = match lang {
                Lang::English => e.en,
                Lang::Japanese => e.ja,
                Lang::Chinese => e.zh,
                Lang::Korean => e.ko,
                Lang::Ukrainian => e.uk,
            };
            return if out.is_empty() { english } else { out };
        }
    }
    english
}

pub fn tr_dyn(lang: Lang, english: &str) -> &str {
    if lang == Lang::English || english.is_empty() {
        return english;
    }
    for e in TABLE {
        if e.en == english {
            let out = match lang {
                Lang::English => e.en,
                Lang::Japanese => e.ja,
                Lang::Chinese => e.zh,
                Lang::Korean => e.ko,
                Lang::Ukrainian => e.uk,
            };
            return if out.is_empty() { english } else { out };
        }
    }
    english
}

const TABLE: &[Entry] = &[
    Entry { en: "SteamVR Running", ja: "SteamVR 起動中", zh: "SteamVR 运行中", ko: "SteamVR 실행중", uk: "SteamVR працює" },
    Entry { en: "SteamVR Not Running", ja: "SteamVR 未起動", zh: "SteamVR 未运行", ko: "SteamVR 실행되지 않음", uk: "SteamVR не запущено" },
    Entry { en: "Calibration", ja: "キャリブレーション", zh: "校准", ko: "보정", uk: "Калібрування" },
    Entry { en: "Tracking Preview", ja: "トラッキングプレビュー", zh: "追踪预览", ko: "추적 미리보기", uk: "Перегляд трекінгу" },
    Entry { en: "Smoothing", ja: "スムージング", zh: "平滑", ko: "스무딩", uk: "Згладжування" },
    Entry { en: "Basestations", ja: "ベースステーション", zh: "基站", ko: "베이스스테이션", uk: "Базові станції" },
    Entry { en: "Settings", ja: "設定", zh: "设置", ko: "설정", uk: "Налаштування" },
    Entry { en: "Calibrate", ja: "キャリブレーション", zh: "开始校准", ko: "보정", uk: "Відкалібрувати" },
    Entry { en: "Calibrated", ja: "キャリブレーション済み", zh: "已校准", ko: "보정됨", uk: "Відкалібровано" },
    Entry { en: "Click to start", ja: "クリックして開始", zh: "点击开始", ko: "눌러서 시작", uk: "Натисни, щоб почати" },
    Entry { en: "Click to calibrate again", ja: "クリックで再キャリブレーション", zh: "点击重新校准", ko: "눌러서 재보정", uk: "Натисни, щоб відкалібрувати знову" },
    Entry { en: "Start SteamVR to calibrate", ja: "キャリブレーションには SteamVR を起動してください", zh: "请先启动 SteamVR 再校准", ko: "SteamVR을 실행하여 보정", uk: "Запусти SteamVR, щоб калібрувати" },
    Entry { en: "not detected", ja: "未検出", zh: "未检测到", ko: "감지되지 않음", uk: "не знайдено" },
    Entry { en: "Edit Calibration", ja: "キャリブレーションを編集", zh: "编辑校准", ko: "보정값 수정", uk: "Змінити калібрування" },
    Entry { en: "Remove Calibration", ja: "キャリブレーションを削除", zh: "删除校准", ko: "보정값 삭제", uk: "Видалити калібрування" },
    Entry { en: "Save Profile", ja: "プロファイルを保存", zh: "保存配置", ko: "프로파일 저장", uk: "Зберегти профіль" },
    Entry { en: "Back", ja: "戻る", zh: "返回", ko: "뒤로가기", uk: "Назад" },
    Entry { en: "No calibration yet", ja: "キャリブレーション未実施", zh: "尚未校准", ko: "아직 보정되지 않음", uk: "Ще не відкалібровано" },
    Entry { en: "Click the circle to calibrate", ja: "円をクリックしてキャリブレーション", zh: "点击圆圈开始校准", ko: "원을 클릭하여 보정", uk: "Натисни на коло, щоб відкалібрувати" },
    Entry { en: "SpaceSync driver not loaded", ja: "SpaceSync ドライバー未読み込み", zh: "SpaceSync 驱动未加载", ko: "SpaceSync 드라이버가 로드되지 않음", uk: "Драйвер SpaceSync не завантажено" },
    Entry { en: "Restart SteamVR and enable the SpaceSync add-on", ja: "SteamVR を再起動し、SpaceSync アドオンを有効にしてください", zh: "请重启 SteamVR 并启用 SpaceSync 插件", ko: "SteamVR을 재시작하고 SpaceSync 플러그인을 활성화하세요", uk: "Перезапусти SteamVR і увімкни доповнення SpaceSync" },
    Entry { en: "Headset tracker not connected", ja: "ヘッドセットトラッカー未接続", zh: "头显追踪器未连接", ko: "헤드셋 트래커가 연결되지 않음", uk: "Трекер на шоломі не підключено" },
    Entry { en: "Calibrated without a head tracker", ja: "ヘッドトラッカーなしでキャリブレーション済み", zh: "在没有头部追踪器的情况下校准", ko: "머리 트래커없이 보정됨", uk: "Відкалібровано без трекера на голові" },
    Entry { en: "Calibrate again with the tracker on your head", ja: "頭にトラッカーを付けて再キャリブレーションしてください", zh: "请把追踪器戴在头上重新校准", ko: "머리에 트래커를 장착 후 재보정하세요", uk: "Відкалібруй ще раз із трекером на голові" },
    Entry { en: "Not active yet without a head tracker. Calibrate once so SpaceSync can measure the delay.", ja: "ヘッドトラッカーなしではまだ有効ではありません。遅延を測定するため、一度キャリブレーションしてください。", zh: "没有头部追踪器时尚未启用。请校准一次，让 SpaceSync 测量延迟。", ko: "머리 트래커 없이는 이 기능을 사용할 수 없습니다. SpaceSync에서 지연 시간을 측정할 수 있도록 한 번 보정하세요.", uk: "Без трекера на голові ще не працює. Відкалібруй один раз, щоб SpaceSync виміряв затримку." },
    Entry { en: "HMD Driven, one-time calibration", ja: "HMD 主導・ワンタイムキャリブレーション", zh: "头显主导・一次性校准", ko: "HMD 기준, 1회 보정", uk: "За шоломом, одноразове калібрування" },
    Entry { en: "no running alignment", ja: "連続アライメントなし", zh: "无持续对齐", ko: "실시간 정렬 없음", uk: "без постійного вирівнювання" },
    Entry { en: "Override disabled", ja: "オーバーライド無効", zh: "覆盖已禁用", ko: "오버라이드 꺼짐", uk: "Заміну вимкнено" },
    Entry { en: "HMD tracking system changed?", ja: "HMD のトラッキング方式が変わった可能性", zh: "头显追踪系统可能已更改", ko: "HMD 트래킹 방식이 바뀌었나요?", uk: "Змінилася система трекінгу шолома?" },
    Entry { en: "HMD Driven active", ja: "HMD 主導モード動作中", zh: "头显主导模式运行中", ko: "HMD 기준 모드 작동 중", uk: "Працює режим «За шоломом»" },
    Entry { en: "Lighthouse Driven active", ja: "Lighthouse 主導モード動作中", zh: "Lighthouse 主导模式运行中", ko: "Lighthouse 기준 모드 작동 중", uk: "Працює режим «За Lighthouse»" },
    Entry { en: "Look left", ja: "左を見てください", zh: "向左看", ko: "왼쪽을 보세요", uk: "Подивись ліворуч" },
    Entry { en: "Look right", ja: "右を見てください", zh: "向右看", ko: "오른쪽을 보세요", uk: "Подивись праворуч" },
    Entry { en: "Look up", ja: "上を見てください", zh: "向上看", ko: "위를 보세요", uk: "Подивись угору" },
    Entry { en: "Look down", ja: "下を見てください", zh: "向下看", ko: "아래를 보세요", uk: "Подивись униз" },
    Entry { en: "Look straight ahead", ja: "正面を見てください", zh: "目视正前方", ko: "정면을 보세요", uk: "Дивись прямо перед собою" },
    Entry { en: "Starting", ja: "開始中", zh: "正在开始", ko: "시작 중", uk: "Запуск" },
    Entry { en: "Starting calibration", ja: "キャリブレーションを開始しています", zh: "正在开始校准", ko: "보정을 시작하는 중", uk: "Починаю калібрування" },
    Entry { en: "Detecting tracker", ja: "トラッカーを検出中", zh: "正在检测追踪器", ko: "트래커 감지 중", uk: "Шукаю трекер" },
    Entry { en: "Move your head around", ja: "頭を動かしてください", zh: "请转动头部", ko: "고개를 돌려 주세요", uk: "Повертай головою в різні боки" },
    Entry { en: "Complete", ja: "完了", zh: "完成", ko: "완료", uk: "Готово" },
    Entry { en: "Done", ja: "完了", zh: "完成", ko: "완료", uk: "Готово" },
    Entry { en: "Aborted", ja: "中止", zh: "已中止", ko: "중단됨", uk: "Скасовано" },
    Entry { en: "Calibration failed", ja: "キャリブレーション失敗", zh: "校准失败", ko: "보정 실패", uk: "Калібрування не вдалося" },
    Entry { en: "Cancel", ja: "キャンセル", zh: "取消", ko: "취소", uk: "Скасувати" },
    Entry { en: "Close", ja: "閉じる", zh: "关闭", ko: "닫기", uk: "Закрити" },
    Entry { en: "Remove", ja: "削除", zh: "删除", ko: "삭제", uk: "Видалити" },
    Entry { en: "Remove Calibration?", ja: "キャリブレーションを削除しますか？", zh: "删除校准？", ko: "보정값을 삭제할까요?", uk: "Видалити калібрування?" },
    Entry { en: "All offsets will be discarded. You will need to calibrate again.", ja: "すべてのオフセットが破棄されます。再度キャリブレーションが必要です。", zh: "所有偏移将被清除，需要重新校准。", ko: "모든 오프셋이 삭제됩니다. 다시 보정해야 합니다.", uk: "Усі зсуви буде скинуто. Доведеться відкалібрувати знову." },
    Entry { en: "Waiting for SteamVR tracking...", ja: "SteamVR のトラッキングを待機中...", zh: "等待 SteamVR 追踪...", ko: "SteamVR 트래킹을 기다리는 중...", uk: "Чекаю на трекінг SteamVR..." },
    Entry { en: "HMD", ja: "HMD", zh: "头显", ko: "HMD", uk: "Шолом" },
    Entry { en: "Left controller", ja: "左コントローラー", zh: "左手柄", ko: "왼쪽 컨트롤러", uk: "Лівий контролер" },
    Entry { en: "Right controller", ja: "右コントローラー", zh: "右手柄", ko: "오른쪽 컨트롤러", uk: "Правий контролер" },
    Entry { en: "Controller", ja: "コントローラー", zh: "手柄", ko: "컨트롤러", uk: "Контролер" },
    Entry { en: "Head tracker", ja: "ヘッドトラッカー", zh: "头部追踪器", ko: "머리 트래커", uk: "Трекер на голові" },
    Entry { en: "Waist", ja: "腰", zh: "腰部", ko: "허리", uk: "Пояс" },
    Entry { en: "Chest", ja: "胸", zh: "胸部", ko: "가슴", uk: "Груди" },
    Entry { en: "Left foot", ja: "左足", zh: "左脚", ko: "왼발", uk: "Ліва стопа" },
    Entry { en: "Right foot", ja: "右足", zh: "右脚", ko: "오른발", uk: "Права стопа" },
    Entry { en: "Left knee", ja: "左ひざ", zh: "左膝", ko: "왼쪽 무릎", uk: "Ліве коліно" },
    Entry { en: "Right knee", ja: "右ひざ", zh: "右膝", ko: "오른쪽 무릎", uk: "Праве коліно" },
    Entry { en: "Left elbow", ja: "左ひじ", zh: "左肘", ko: "왼쪽 팔꿈치", uk: "Лівий лікоть" },
    Entry { en: "Right elbow", ja: "右ひじ", zh: "右肘", ko: "오른쪽 팔꿈치", uk: "Правий лікоть" },
    Entry { en: "Left shoulder", ja: "左肩", zh: "左肩", ko: "왼쪽 어깨", uk: "Ліве плече" },
    Entry { en: "Right shoulder", ja: "右肩", zh: "右肩", ko: "오른쪽 어깨", uk: "Праве плече" },
    Entry { en: "Tracker", ja: "トラッカー", zh: "追踪器", ko: "트래커", uk: "Трекер" },
    Entry { en: "Left wrist", ja: "左手首", zh: "左手腕", ko: "왼쪽 손목", uk: "Ліве зап'ястя" },
    Entry { en: "Right wrist", ja: "右手首", zh: "右手腕", ko: "오른쪽 손목", uk: "Праве зап'ястя" },
    Entry { en: "Left ankle", ja: "左足首", zh: "左脚踝", ko: "왼쪽 발목", uk: "Ліва щиколотка" },
    Entry { en: "Right ankle", ja: "右足首", zh: "右脚踝", ko: "오른쪽 발목", uk: "Права щиколотка" },
    Entry { en: "Hand tracker", ja: "ハンドトラッカー", zh: "手部追踪器", ko: "핸드 트래커", uk: "Трекер руки" },
    Entry { en: "Camera", ja: "カメラ", zh: "相机", ko: "카메라", uk: "Камера" },
    Entry { en: "Keyboard", ja: "キーボード", zh: "键盘", ko: "키보드", uk: "Клавіатура" },
    Entry { en: "Drag to orbit  ·  Scroll to zoom", ja: "ドラッグで回転  ·  スクロールでズーム", zh: "拖动旋转  ·  滚轮缩放", ko: "드래그로 회전  ·  스크롤로 확대/축소", uk: "Тягни, щоб обертати  ·  Коліщатко — масштаб" },
    Entry { en: "devices tracked", ja: "台のデバイスを追跡中", zh: "个设备已追踪", ko: "개 기기 추적 중", uk: "пристроїв відстежується" },
    Entry { en: "Turn your basestations on, into standby, or to sleep without a Lighthouse headset. Works with V2 basestations over Bluetooth LE.", ja: "Lighthouse ヘッドセットなしでベースステーションを起動・スタンバイ・スリープにできます。V2 ベースステーション（Bluetooth LE）対応。", zh: "无需 Lighthouse 头显即可唤醒基站、进入待机或休眠。支持 V2 基站（蓝牙 LE）。", ko: "Lighthouse 헤드셋 없이도 베이스스테이션을 켜거나 대기, 절전 모드로 전환할 수 있습니다. 블루투스 LE를 통해 V2 베이스스테이션을 지원합니다.", uk: "Вмикай базові станції, переводь у режим очікування або сон без шолома Lighthouse. Працює зі станціями V2 через Bluetooth LE." },
    Entry { en: "Dynamic Power", ja: "ダイナミックパワー", zh: "动态电源", ko: "다이나믹 파워", uk: "Автоживлення" },
    Entry { en: "When enabled, SpaceSync wakes up all basestations as soon as it runs. When SpaceSync gets closed, it puts all basestations into standby or sleep (see Dynamic Power Mode).", ja: "有効にすると、SpaceSync の起動時にすべてのベースステーションを起動し、終了時にスタンバイまたはスリープへ切り替えます（ダイナミックパワーモードを参照）。", zh: "启用后，SpaceSync 启动时会唤醒所有基站，关闭时会将所有基站切换为待机或休眠（见动态电源模式）。", ko: "활성화하면 SpaceSync 실행 시 모든 베이스스테이션을 깨우고, SpaceSync를 종료할 때 모든 베이스스테이션을 대기 또는 절전 모드로 전환합니다(다이나믹 파워 모드 참조).", uk: "Коли увімкнено, SpaceSync будить усі базові станції одразу після запуску. Коли SpaceSync закривається, він переводить їх у режим очікування або сон (див. «Режим автоживлення»)." },
    Entry { en: "Basestation Management", ja: "ベースステーション管理", zh: "基站管理", ko: "베이스스테이션 관리", uk: "Керування базовими станціями" },
    Entry { en: "SpaceSync connects to your basestations over Bluetooth to show and switch their power state. Turn this off if you manage your basestations with another tool.", ja: "SpaceSync は Bluetooth でベースステーションに接続し、電源状態の表示と切り替えを行います。別のツールでベースステーションを管理している場合はオフにしてください。", zh: "SpaceSync 通过蓝牙连接基站，用于显示和切换其电源状态。如果你使用其他工具管理基站，请关闭此项。", ko: "SpaceSync가 블루투스로 베이스스테이션에 연결해 전원 상태를 표시하고 전환합니다. 다른 도구로 베이스스테이션을 관리한다면 이 기능을 끄세요.", uk: "SpaceSync підключається до базових станцій через Bluetooth, щоб показувати й перемикати їхнє живлення. Вимкни це, якщо керуєш станціями іншою програмою." },
    Entry { en: "Dynamic Power Mode", ja: "ダイナミックパワーモード", zh: "动态电源模式", ko: "다이나믹 파워 모드", uk: "Режим автоживлення" },
    Entry { en: "What the basestations do when SpaceSync closes. Standby wakes up faster, sleep uses less power.", ja: "SpaceSync 終了時のベースステーションの状態です。スタンバイは復帰が速く、スリープは消費電力が少なくなります。", zh: "SpaceSync 关闭时基站的状态。待机唤醒更快，休眠更省电。", ko: "SpaceSync가 종료될 때 베이스스테이션이 취할 동작입니다. 대기 모드는 더 빨리 깨어나고, 절전 모드는 전력을 더 적게 사용합니다.", uk: "Що роблять базові станції, коли SpaceSync закривається. З очікування вони прокидаються швидше, у сні споживають менше енергії." },
    Entry { en: "Standby", ja: "スタンバイ", zh: "待机", ko: "대기", uk: "Очікування" },
    Entry { en: "Sleep", ja: "スリープ", zh: "休眠", ko: "절전", uk: "Приспати" },
    Entry { en: "NOTE: Changes here take effect instantly, no need to re-calibrate.", ja: "注：ここの変更は即時反映されます。再キャリブレーションは不要です。", zh: "注意：此处的更改立即生效，无需重新校准。", ko: "참고: 여기서 변경한 내용은 즉시 적용되며 다시 보정할 필요가 없습니다.", uk: "ПРИМІТКА: зміни тут діють одразу, перекалібровувати не треба." },
    Entry { en: "Lighthouse Trackers & Controllers", ja: "Lighthouse トラッカー＆コントローラー", zh: "Lighthouse 追踪器和手柄", ko: "Lighthouse 트래커 및 컨트롤러", uk: "Трекери й контролери Lighthouse" },
    Entry { en: "Smooths all lighthouse devices (Vive/Tundra trackers, Index controllers) so they show less jittery movement, for example for dancing or full body recordings. Recommended: 25% - smooth movement while keeping latency minimal. The higher the percentage, the more latency you get on fast movement. 0% turns it off.", ja: "すべての Lighthouse デバイス（Vive/Tundra トラッカー、Index コントローラー）の動きを滑らかにします。ダンスやフルボディ収録に最適。推奨は 25%：低遅延のまま滑らかに。数値が高いほど速い動きの遅延が増えます。0% でオフ。", zh: "平滑所有 Lighthouse 设备（Vive/Tundra 追踪器、Index 手柄）的运动，适合跳舞或全身动捕录制。推荐 25%：在保持低延迟的同时平滑运动。百分比越高，快速运动的延迟越大。0% 为关闭。", ko: "모든 Lighthouse 기기(Vive/Tundra 트래커, Index 컨트롤러)의 움직임을 부드럽게 만들어 떨림을 줄입니다. 춤이나 풀바디 녹화에 적합합니다. 권장값은 25%로, 지연을 최소로 유지하면서 움직임을 부드럽게 해 줍니다. 수치가 높을수록 빠른 움직임에서 지연이 커집니다. 0%는 꺼짐입니다.", uk: "Згладжує всі пристрої Lighthouse (трекери Vive/Tundra, контролери Index), щоб вони менше тремтіли — наприклад, для танців чи записів повного тіла. Рекомендовано 25%: плавний рух і мінімальна затримка. Що більший відсоток, то більша затримка на швидких рухах. 0% вимикає згладжування." },
    Entry { en: "Latency Compensation", ja: "遅延補正", zh: "延迟补偿", ko: "지연 보상", uk: "Компенсація затримки" },
    Entry { en: "Lighthouse devices reach the headset about 40-60 ms late. SpaceSync predicts where they are right now and learns your movement while you play. 100% removes the delay, 0% turns the prediction off. Lower it if devices overshoot when you stop quickly.", ja: "Lighthouse デバイスの位置はヘッドセットに約 40〜60 ms 遅れて届きます。SpaceSync は今この瞬間の位置を予測し、プレイ中にあなたの動きを学習します。100% で遅延を解消、0% で予測オフ。素早く止めたときにデバイスが行き過ぎる場合は下げてください。", zh: "Lighthouse 设备的位置到达头显时大约延迟 40-60 毫秒。SpaceSync 会预测它们此刻的位置，并在游戏过程中学习你的动作。100% 消除延迟，0% 关闭预测。如果快速停下时设备会冲过头，请调低。", ko: "Lighthouse 기기의 위치는 헤드셋에 약 40~60ms 늦게 도착합니다. SpaceSync는 기기의 현재 위치를 예측하고, 플레이하는 동안 사용자의 움직임을 학습합니다. 100%는 지연을 완전히 없애고, 0%는 예측을 끕니다. 갑자기 멈출 때 기기가 지나치게 튀어나가면 값을 낮추세요.", uk: "Пристрої Lighthouse доходять до шолома приблизно на 40–60 мс пізніше. SpaceSync передбачає, де вони зараз, і вчиться на твоїх рухах під час гри. 100% прибирає затримку, 0% вимикає передбачення. Зменш, якщо пристрої «проскакують» далі, коли ти різко зупиняєшся." },
    Entry { en: "Strength", ja: "強さ", zh: "强度", ko: "강도", uk: "Сила" },
    Entry { en: "Headset Tracker", ja: "ヘッドセットトラッカー", zh: "头显追踪器", ko: "헤드셋 트래커", uk: "Трекер на шоломі" },
    Entry { en: "Smooth headset tracker", ja: "ヘッドセットトラッカーを平滑化", zh: "平滑头显追踪器", ko: "헤드셋 트래커 스무딩", uk: "Згладжувати трекер на шоломі" },
    Entry { en: "Steadies what you see through the headset to reduce shaking (HMD Driven mode only). Adds a tiny bit of delay - if the view feels laggy when you move quickly, adjust the sliders below.", ja: "ヘッドセットの映像の揺れを抑えます（HMD 主導モードのみ）。わずかな遅延が生じます。速く動いたときに遅く感じる場合は下のスライダーを調整してください。", zh: "稳定头显画面、减少抖动（仅头显主导模式）。会带来轻微延迟——若快速移动时感觉拖影，请调整下方滑块。", ko: "헤드셋으로 보이는 화면을 안정시켜 흔들림을 줄입니다(HMD 기준 모드 전용). 약간의 지연이 생기므로, 빠르게 움직일 때 화면이 끌리는 느낌이면 아래 슬라이더를 조정하세요.", uk: "Робить картинку в шоломі стабільнішою, щоб менше трусилася (лише в режимі «За шоломом»). Додає зовсім трохи затримки — якщо картинка запізнюється на швидких рухах, підкрути повзунки нижче." },
    Entry { en: "How steady things look when you are not moving. Lower = calmer image, higher = more responsive (drag right if things feel laggy or floaty).", ja: "静止時の映像の安定度。低いほど滑らか、高いほど反応が速い（遅延やふわつきを感じたら右へ）。", zh: "静止时画面的稳定程度。越低越平稳，越高越灵敏（若感觉延迟或漂浮，请向右拖）。", ko: "움직이지 않을 때 화면이 얼마나 안정적으로 보일지 정합니다. 낮을수록 차분하고, 높을수록 반응이 빠릅니다(지연되거나 둥둥 뜨는 느낌이 들면 오른쪽으로 올리세요).", uk: "Наскільки стабільно все виглядає, коли ти не рухаєшся. Менше — спокійніша картинка, більше — швидша реакція (тягни праворуч, якщо все запізнюється чи «пливе»)." },
    Entry { en: "How quickly the smoothing keeps up when you move fast. Drag right if fast movements feel delayed; drag left if they look shaky.", ja: "速い動きへの追従の速さ。速い動きが遅れて感じるなら右へ、揺れて見えるなら左へ。", zh: "快速移动时平滑的跟随速度。若快速移动感觉延迟请向右拖；若显得抖动请向左拖。", ko: "빠르게 움직일 때 스무딩이 얼마나 빨리 따라오는지 정합니다. 빠른 움직임이 늦게 느껴지면 오른쪽으로, 떨려 보이면 왼쪽으로 옮기세요.", uk: "Як швидко згладжування встигає за швидкими рухами. Тягни праворуч, якщо швидкі рухи запізнюються; ліворуч — якщо вони тремтять." },
    Entry { en: "Fine-tunes how the smoothing reacts as your movement speed changes. Most people can leave this alone.", ja: "移動速度の変化に対する反応の微調整。通常は変更不要です。", zh: "微调平滑对移动速度变化的响应。通常无需修改。", ko: "움직임 속도가 바뀔 때 스무딩이 반응하는 방식을 미세 조정합니다. 대부분은 그대로 두셔도 됩니다.", uk: "Тонко налаштовує, як згладжування реагує на зміну швидкості рухів. Зазвичай це можна не чіпати." },
    Entry { en: "NOTE: Most settings below require re-calibration to be applied", ja: "注：以下のほとんどの設定は再キャリブレーション後に反映されます", zh: "注意：以下大多数设置需重新校准后生效", ko: "참고: 아래 설정 대부분은 다시 보정해야 적용됩니다", uk: "ПРИМІТКА: більшість налаштувань нижче діють лише після перекалібрування" },
    Entry { en: "Tracking Method", ja: "トラッキング方式", zh: "追踪方式", ko: "트래킹 방식", uk: "Спосіб трекінгу" },
    Entry { en: "HMD Driven", ja: "HMD 主導", zh: "头显主导", ko: "HMD 기준", uk: "За шоломом" },
    Entry { en: "Lighthouse Driven", ja: "Lighthouse 主導", zh: "Lighthouse 主导", ko: "Lighthouse 기준", uk: "За Lighthouse" },
    Entry { en: "HMD Driven + No Tracker", ja: "HMD 主導＋トラッカーなし", zh: "头显主导＋无追踪器", ko: "HMD 기준 + 트래커 없음", uk: "За шоломом, без трекера" },
    Entry { en: "Highly Recommended", ja: "特におすすめ", zh: "强烈推荐", ko: "강력 추천", uk: "Дуже рекомендовано" },
    Entry { en: "Recommended", ja: "おすすめ", zh: "推荐", ko: "추천", uk: "Рекомендовано" },
    Entry { en: "Not Recommended", ja: "非推奨", zh: "不推荐", ko: "비추천", uk: "Не рекомендовано" },
    Entry { en: "Requires a tracker on top of your head.", ja: "頭の上にトラッカーが必要です。", zh: "需要在头顶安装追踪器。", ko: "머리 위에 트래커가 필요합니다.", uk: "Потрібен трекер на маківці." },
    Entry { en: "No permanent tracker needed. Drifts over time.", ja: "常設トラッカー不要。時間とともにドリフトします。", zh: "无需常驻追踪器，但会随时间漂移。", ko: "상시 트래커는 필요 없지만 시간이 지나면 드리프트가 생깁니다.", uk: "Постійний трекер не потрібен. З часом зсувається." },
    Entry { en: "The headset owns the tracking space and your lighthouse devices follow it. A tracker on your head keeps them lined up continuously, even when the headset silently re-centres.", ja: "ヘッドセットが空間の基準になり、Lighthouse デバイスがそれに追従します。頭のトラッカーが常時位置合わせを行うため、ヘッドセットが自動リセンターしてもずれません。", zh: "头显作为空间基准，Lighthouse 设备跟随它。头顶追踪器持续对齐，即使头显静默重置中心也不会错位。", ko: "헤드셋이 트래킹 공간의 기준이 되고 Lighthouse 기기가 그것을 따라갑니다. 머리의 트래커가 계속 위치를 맞춰 주므로, 헤드셋이 조용히 중심을 다시 잡아도 어긋나지 않습니다.", uk: "Головний — простір шолома, а пристрої Lighthouse ідуть за ним. Трекер на голові постійно тримає їх на місці, навіть коли шолом непомітно сам себе центрує." },
    Entry { en: "The tracker on your head owns the tracking space and the headset follows it. Not recommended on Galaxy XR, Vive Pro or Pico 4, where it can cause jitter.", ja: "頭のトラッカーが空間の基準になり、ヘッドセットが追従します。Galaxy XR / Vive Pro / Pico 4 ではジッターの原因になるため非推奨。", zh: "头顶追踪器作为空间基准，头显跟随它。在 Galaxy XR / Vive Pro / Pico 4 上可能产生抖动，不推荐。", ko: "머리의 트래커가 트래킹 공간의 기준이 되고 헤드셋이 그것을 따라갑니다. Galaxy XR, Vive Pro, Pico 4에서는 떨림이 생길 수 있어 권장하지 않습니다.", uk: "Головний — трекер на голові, а шолом іде за ним. Не рекомендовано для Galaxy XR, Vive Pro і Pico 4: там можливе тремтіння." },
    Entry { en: "The headset owns the tracking space and your lighthouse devices follow it, but there is no running alignment. You calibrate once by holding a controller or a tracker against your head, then put it back.", ja: "ヘッドセットが空間の基準になりますが、連続アライメントはありません。コントローラーまたはトラッカーを頭に当てて一度だけキャリブレーションし、その後元に戻します。", zh: "头显作为空间基准，但没有持续对齐。将手柄或追踪器贴在头上校准一次，然后放回原处即可。", ko: "헤드셋이 트래킹 공간의 기준이 되지만 실시간 정렬은 없습니다. 컨트롤러나 트래커를 머리에 대고 한 번만 보정한 뒤 원래 자리에 돌려놓으세요.", uk: "Головний — простір шолома, а пристрої Lighthouse ідуть за ним, але постійного вирівнювання немає. Калібруєш один раз, притиснувши контролер чи трекер до голови, а потім кладеш його назад." },
    Entry { en: "Fallback to SLAM", ja: "SLAM へフォールバック", zh: "回退到 SLAM", ko: "SLAM으로 대체", uk: "Перемикатися на SLAM" },
    Entry { en: "Temporarily uses the headset's own (SLAM) tracking if the head tracker loses line of sight.", ja: "ヘッドトラッカーが見えなくなった間、ヘッドセット自身の SLAM トラッキングを一時使用します。", zh: "当头部追踪器失去视线时，暂时使用头显自身的 SLAM 追踪。", ko: "머리 트래커가 시야에서 사라지면 헤드셋 자체의 SLAM 트래킹을 임시로 사용합니다.", uk: "Тимчасово бере власний трекінг шолома (SLAM), якщо трекер на голові втрачає станції з поля зору." },
    Entry { en: "Enable Angular Velocity", ja: "角速度を有効化", zh: "启用角速度", ko: "각속도 활성화", uk: "Передавати кутову швидкість" },
    Entry { en: "Passes the tracker's angular velocity through to SteamVR. Off by default, it can cause issues with some devices.", ja: "トラッカーの角速度を SteamVR に渡します。既定はオフ。一部デバイスで問題が出る場合があります。", zh: "将追踪器的角速度传递给 SteamVR。默认关闭，某些设备可能出现问题。", ko: "트래커의 각속도를 SteamVR로 전달합니다. 기본값은 꺼짐이며, 일부 기기에서 문제가 생길 수 있습니다.", uk: "Передає в SteamVR кутову швидкість трекера. Типово вимкнено: з деякими пристроями можуть бути проблеми." },
    Entry { en: "Relative Calibration", ja: "相対キャリブレーション", zh: "相对校准", ko: "상대 보정", uk: "Відносне калібрування" },
    Entry { en: "Continuously re-aligns SLAM-tracked devices (controllers etc.) to the calibrated space by comparing the headset's SLAM pose with the tracker-driven pose.", ja: "ヘッドセットの SLAM 姿勢とトラッカー由来の姿勢を比較し、SLAM デバイスを常時再アライメントします。", zh: "通过比较头显 SLAM 姿态与追踪器姿态，持续重新对齐 SLAM 设备（手柄等）。", ko: "헤드셋의 SLAM 자세와 트래커 기반 자세를 비교해, SLAM으로 추적되는 기기(컨트롤러 등)를 보정된 공간에 계속 다시 맞춥니다.", uk: "Постійно вирівнює пристрої з SLAM-трекінгом (контролери тощо) з відкаліброваним простором, порівнюючи SLAM-положення шолома з положенням за трекером." },
    Entry { en: "Hide Head Tracker", ja: "ヘッドトラッカーを非表示", zh: "隐藏头部追踪器", ko: "머리 트래커 숨기기", uk: "Сховати трекер на голові" },
    Entry { en: "Parks the tracker mounted on your headset far out of the way so games and SteamVR stop treating it as a device in your play space. Alignment is unaffected. Needs HMD Driven with a tracker, and pauses itself while you calibrate.", ja: "頭のトラッカーを遠くへ退避させ、ゲームや SteamVR から見えなくします。アライメントには影響しません。HMD 主導＋トラッカー時のみ。キャリブレーション中は自動的に解除されます。", zh: "将头顶追踪器移到远处，使游戏和 SteamVR 不再把它当作游玩区内的设备。不影响对齐。仅限头显主导＋追踪器模式，校准期间自动暂停。", ko: "헤드셋에 장착한 트래커를 멀리 치워 두어 게임과 SteamVR이 플레이 공간의 기기로 인식하지 않게 합니다. 정렬에는 영향이 없습니다. 트래커를 쓰는 HMD 기준 모드에서만 동작하며, 보정 중에는 자동으로 일시 정지됩니다.", uk: "Відсуває трекер на шоломі далеко вбік, щоб ігри й SteamVR не вважали його пристроєм у твоїй зоні. На вирівнювання це не впливає. Потрібен режим «За шоломом» із трекером; на час калібрування вимикається сам." },
    Entry { en: "Stay Aligned", ja: "アライメント維持", zh: "保持对齐", ko: "정렬 유지", uk: "Тримати вирівнювання" },
    Entry { en: "Only for HMD Driven + No Tracker, and it still requires at least one Vive/Tundra hip tracker (SteamVR role \"Waist\"). It reduces drift over time when hiccups occur. It will not completely eliminate drift, but it reduces it drastically.", ja: "HMD 主導＋トラッカーなし専用です。Vive/Tundra の腰トラッカー（SteamVR の役割「Waist」）が少なくとも 1 つ必要です。トラッキングの乱れが起きたときのずれを時間とともに減らします。ずれを完全には無くせませんが、大幅に減らします。", zh: "仅适用于头显主导＋无追踪器模式，并且仍需要至少一个 Vive/Tundra 腰部追踪器（SteamVR 角色“Waist”）。在出现追踪抖动时会随时间减少漂移。它无法完全消除漂移，但能大幅减少。", ko: "HMD 기준 + 트래커 없음 모드 전용이며, Vive/Tundra 허리 트래커(SteamVR 역할 \"Waist\")가 최소 하나 필요합니다. 트래킹이 순간적으로 튈 때 시간이 지나며 생기는 드리프트를 줄여 줍니다. 드리프트를 완전히 없애지는 못하지만 크게 줄여 줍니다.", uk: "Лише для режиму «За шоломом, без трекера», і все одно потрібен хоча б один трекер Vive/Tundra на поясі (роль SteamVR «Waist»). Зменшує зсув із часом, коли трапляються збої. Повністю зсув не прибирає, але значно зменшує." },
    Entry { en: "Lock Base Stations", ja: "ベースステーションを固定", zh: "锁定基站", ko: "베이스스테이션 고정", uk: "Закріпити базові станції" },
    Entry { en: "Keeps your base stations where they were when you calibrated. SteamVR sometimes moves base stations by mistake (for example after a tracker loses tracking or the headset wakes from standby), which makes your hands, feet or the whole view jump. Works in all modes. If you really move a base station, just calibrate again.", ja: "キャリブレーション時のベースステーションの位置を保持します。SteamVR は誤ってベースステーションを動かすことがあり（例：トラッカーがトラッキングを失った後や、ヘッドセットがスタンバイから復帰した時）、手や足、または視界全体が飛びます。すべてのモードで動作します。本当にベースステーションを動かした場合は、もう一度キャリブレーションしてください。", zh: "保持基站在校准时的位置。SteamVR 有时会误移基站（例如追踪器丢失追踪后或头显从待机唤醒时），导致手、脚或整个视野跳动。适用于所有模式。如果你确实移动了基站，请重新校准。", ko: "보정했을 때의 베이스스테이션 위치를 그대로 유지합니다. SteamVR은 가끔 베이스스테이션을 잘못 옮기는데(예: 트래커가 트래킹을 잃은 뒤나 헤드셋이 대기 모드에서 깨어날 때), 그러면 손과 발, 또는 시야 전체가 튑니다. 모든 모드에서 동작합니다. 베이스스테이션을 실제로 옮겼다면 다시 보정하세요.", uk: "Тримає базові станції там, де вони були під час калібрування. SteamVR інколи помилково зсуває станції (наприклад, коли трекер губить трекінг або шолом прокидається з очікування), і тоді руки, ноги чи вся картинка стрибають. Працює в усіх режимах. Якщо ти справді пересунула станцію, просто відкалібруй знову." },
    Entry { en: "Disable Voice Help", ja: "音声ガイドを無効化", zh: "关闭语音提示", ko: "음성 안내 끄기", uk: "Вимкнути голосові підказки" },
    Entry { en: "Disables the voice that tells you how to calibrate during the calibration.", ja: "キャリブレーション中の音声ガイドを無効にします。", zh: "关闭校准过程中的语音提示。", ko: "보정하는 동안 방법을 알려 주는 음성 안내를 끕니다.", uk: "Вимикає голос, який під час калібрування підказує, що робити." },
    Entry { en: "UI Scale", ja: "UI スケール", zh: "界面缩放", ko: "UI 크기", uk: "Масштаб інтерфейсу" },
    Entry { en: "Size of text and controls in this window and in the SteamVR dashboard overlay.", ja: "このウィンドウと SteamVR ダッシュボードでの文字とコントロールの大きさ。", zh: "此窗口及 SteamVR 仪表盘中文字和控件的大小。", ko: "이 창과 SteamVR 대시보드 오버레이에 표시되는 글자와 컨트롤의 크기입니다.", uk: "Розмір тексту й кнопок у цьому вікні та в панелі SteamVR." },
    Entry { en: "Calibration Speed", ja: "キャリブレーション速度", zh: "校准速度", ko: "보정 속도", uk: "Швидкість калібрування" },
    Entry { en: "Fast", ja: "速い", zh: "快速", ko: "빠름", uk: "Швидко" },
    Entry { en: "Slow", ja: "遅い", zh: "慢速", ko: "느림", uk: "Повільно" },
    Entry { en: "Very Slow", ja: "とても遅い", zh: "极慢", ko: "매우 느림", uk: "Дуже повільно" },
    Entry { en: "One pass through the look-around sequence. Quickest option, but small mistakes during calibration show up as inaccuracy.", ja: "見回しシーケンスを 1 周。最速ですが、小さなミスが精度低下につながります。", zh: "环视流程一遍。最快，但校准中的小失误会带来误差。", ko: "둘러보기 동작을 한 번 진행합니다. 가장 빠르지만 보정 중의 작은 실수가 정확도 저하로 이어집니다.", uk: "Один прохід «озирання». Найшвидше, але дрібні помилки під час калібрування дадуть неточність." },
    Entry { en: "Recommended. Two passes through the look-around sequence, so the same samples cover more directions.", ja: "推奨。見回しシーケンスを 2 周し、より多くの方向をカバーします。", zh: "推荐。环视流程两遍，样本覆盖更多方向。", ko: "권장. 둘러보기 동작을 두 번 진행해 같은 샘플로 더 많은 방향을 다룹니다.", uk: "Рекомендовано. Два проходи «озирання», тож ті самі виміри охоплюють більше напрямків." },
    Entry { en: "Three passes and the most samples. Use this when you want the most precise result.", ja: "3 周・最多サンプル。最高精度が欲しいときに。", zh: "三遍、样本最多。追求最高精度时使用。", ko: "세 번 진행하며 샘플이 가장 많습니다. 가장 정밀한 결과가 필요할 때 사용하세요.", uk: "Три проходи й найбільше вимірів. Обирай, коли потрібен найточніший результат." },
    Entry { en: "Greyed out fields do nothing in HMD Driven mode: the runtime alignment measures yaw and position against your head every frame and undoes those edits within a few seconds. Switch to Lighthouse Driven to use them.", ja: "グレーの項目は HMD 主導モードでは無効です。ランタイムアライメントが毎フレーム補正するため、編集は数秒で打ち消されます。使うには Lighthouse 主導に切り替えてください。", zh: "灰色项在头显主导模式下无效：运行时对齐每帧都会校正，这些修改几秒内就会被抵消。如需使用，请切换到 Lighthouse 主导模式。", ko: "회색으로 표시된 항목은 HMD 기준 모드에서는 효과가 없습니다. 런타임 정렬이 매 프레임 머리를 기준으로 요와 위치를 측정해 몇 초 안에 수정 내용을 되돌리기 때문입니다. 사용하려면 Lighthouse 기준 모드로 전환하세요.", uk: "Сірі поля нічого не роблять у режимі «За шоломом»: вирівнювання під час гри щокадру звіряє поворот і положення з твоєю головою й за кілька секунд скасовує ці зміни. Щоб ними користуватися, перемкнися на «За Lighthouse»." },
    Entry { en: "Prediction Time", ja: "予測時間", zh: "预测时间", ko: "예측 시간", uk: "Час передбачення" },
    Entry { en: "How many frames of prediction SteamVR applies to the tracker. Some wireless solutions may need more prediction to feel smooth.", ja: "SteamVR がトラッカーに適用する予測フレーム数。一部のワイヤレス環境では多めの予測が滑らかに感じられます。", zh: "SteamVR 对追踪器应用的预测帧数。部分无线方案需要更多预测才够流畅。", ko: "SteamVR이 트래커에 적용하는 예측 프레임 수입니다. 일부 무선 환경에서는 예측이 더 많아야 부드럽게 느껴질 수 있습니다.", uk: "Скільки кадрів передбачення SteamVR застосовує до трекера. Деяким бездротовим рішенням потрібно більше, щоб рух був плавним." },
    Entry { en: "Yaw", ja: "ヨー", zh: "偏航", ko: "요", uk: "Поворот" },
    Entry { en: "Pitch", ja: "ピッチ", zh: "俯仰", ko: "피치", uk: "Нахил" },
    Entry { en: "Roll", ja: "ロール", zh: "翻滚", ko: "롤", uk: "Крен" },
    Entry { en: "Scale", ja: "スケール", zh: "缩放", ko: "스케일", uk: "Масштаб" },
    Entry { en: "HMD Scale", ja: "HMD スケール", zh: "头显缩放", ko: "HMD 스케일", uk: "Масштаб шолома" },
    Entry { en: "OpenHouse is installed and takes care of your base stations itself, so Lock Base Stations is not needed and stays off.", ja: "OpenHouse がインストールされており、ベースステーションを自ら管理しているため、「ベースステーションを固定」は不要でオフのままです。", zh: "已安装 OpenHouse，它会自行管理你的基站，因此无需“锁定基站”，该选项保持关闭。", ko: "OpenHouse가 설치되어 있어 베이스스테이션을 직접 관리하므로 '베이스스테이션 고정'이 필요 없으며 꺼진 상태로 유지됩니다.", uk: "OpenHouse встановлено, і він сам керує базовими станціями, тому «Закріпити базові станції» не потрібне й лишається вимкненим." },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_indices_match_cpp_fork_profiles() {
        assert_eq!(Lang::from_index(0), Lang::English);
        assert_eq!(Lang::from_index(1), Lang::Japanese);
        assert_eq!(Lang::from_index(2), Lang::Chinese);
        assert_eq!(Lang::from_index(3), Lang::Ukrainian);
        assert_eq!(Lang::from_index(4), Lang::Korean);
    }
}
