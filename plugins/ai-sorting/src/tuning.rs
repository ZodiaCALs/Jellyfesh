//! Every threshold the plugin decides with, and the sentences each mood's
//! prototype is made of, in one place, so they can be set from the
//! evaluation: `.github/workflows/text-model.yml` runs `tests/eval/moods.json`
//! and `tests/eval/neutral.json` (passages written for it) against the real
//! text model and prints each mood's accuracy (`src/eval.rs`); a run with
//! `attach` off also prints the mood matrix the mood values were chosen from.

// ---- Mood ---------------------------------------------------------------------------------------

/// The softmax's temperature over cosine scores: lower is more decisive.
/// Shared with style guesses; no other temperature did clearly better for
/// moods in the mood matrix.
pub const TEMPERATURE: f32 = 0.05;
/// How far over an even share (0.25 for four moods) the top mood must be,
/// from lyrics (the matrix's folds chose 0.09–0.11; below 0.09 the neutral
/// passages quickly stop being left unclear)…
pub const LYRICS_LEAD: f32 = 0.10;
/// …and from a title alone.
pub const TITLE_LEAD: f32 = 0.25;
/// How far the top mood must lead the runner-up (shared with style guesses,
/// like the temperature).
pub const MARGIN: f32 = 0.05;
/// What a tagged style adds to Upbeat (Metal, Electronic, Hip-Hop, Rock) or
/// Calm (Classical, Easy Listening), in cosine units.
pub const ENERGY: f32 = 0.02;

// ---- Mood prototypes ----------------------------------------------------------------------------

// Each mood's prototype is the normalised mean of its anchors' vectors: 15 ideas, each written for
// this plugin in English, Simplified and Traditional Chinese, Japanese and Korean, chosen from 18
// per mood (`tests/eval/mood-candidates.json`) with the mood matrix of text-model run
// 47236751963. The prototypes grew one idea a round, the one that most helped on the evaluation
// passages, for as many rounds as cross-validation chose.
//
// Measured by text-model run 47357712067 on those invented passages, with the thresholds above:
// moods right 81.9 % (calm 80.0, upbeat 87.5, sad 75.0, romantic 85.0; English 90.0, Simplified
// Chinese 85.0, Japanese 77.5, Traditional Chinese 75.0), a wrong mood 3.1 %, unclear 15.0 %;
// 85.0 % of the neutral passages left unclear. Balanced over the four moods, neutral and the four
// languages: 82.5 %. The ideas were chosen on the English, Simplified Chinese and Japanese
// passages, 80.8 % cross-validated there (nested, so the passages scored had no say in the ideas
// or their number; mean of five fold seeds, 79.3–82.0 %). The Traditional Chinese passages had
// no say at all; their misses are mostly unclear (22.5 %, one wrong mood in 40), above all in
// Cantonese. The anchors before scored 58.0 % on the three languages (moods right 62.5 %, wrong
// 18.3 %; neutral left unclear 40.0 %).

/// Calm: 15 ideas.
pub const CALM_ANCHORS: &[&str] = &[
    "a calm, peaceful song",
    "一首平静安宁的歌",
    "一首平靜安寧的歌",
    "穏やかで平和な歌",
    "차분하고 평화로운 노래",
    "a gentle lullaby before sleep",
    "睡前一首温柔的摇篮曲",
    "睡前一首溫柔的搖籃曲",
    "眠る前の優しい子守唄",
    "잠들기 전 다정한 자장가",
    "no hurry, nowhere to be, just resting",
    "不用着急，哪儿也不去，只是休息",
    "不用著急，哪裡也不去，只是休息",
    "急がなくていい、どこへも行かずにただ休む",
    "서두를 것 없이 그냥 쉬고 있어",
    "breathe slowly and let everything settle",
    "慢慢呼吸，让一切沉静下来",
    "慢慢呼吸，讓一切沉靜下來",
    "ゆっくり息をして、すべてを落ち着かせる",
    "천천히 숨 쉬며 모든 걸 가라앉혀",
    "the world is still and silent",
    "世界安静无声",
    "世界安靜無聲",
    "世界は静かで、音ひとつない",
    "세상이 고요하고 조용해",
    "a soft breeze on a slow afternoon",
    "悠闲的午后吹来微风",
    "悠閒的午後吹來微風",
    "のんびりした午後にそよ風が吹く",
    "느긋한 오후에 산들바람이 불어",
    "waves rolling gently on the shore",
    "海浪轻轻拍打着岸边",
    "海浪輕輕拍打著岸邊",
    "波が静かに岸に寄せる",
    "파도가 잔잔하게 해변에 밀려와",
    "a quiet lake in the mountains at dawn",
    "黎明时山间宁静的湖",
    "黎明時山間寧靜的湖",
    "夜明けの山にある静かな湖",
    "새벽 산속의 고요한 호수",
    "safe and warm, content with this moment",
    "安心又温暖，满足于此刻",
    "安心又溫暖，滿足於此刻",
    "安心してあたたかく、この瞬間に満たされる",
    "포근하고 안전해, 이 순간이 만족스러워",
    "a slow, soft and soothing melody",
    "缓慢、轻柔、舒缓的旋律",
    "緩慢、輕柔、舒緩的旋律",
    "ゆっくりと柔らかく、癒やされるメロディー",
    "느리고 부드럽고 마음을 달래는 선율",
    "a mind at peace, like a quiet meditation",
    "内心平静，像一次安静的冥想",
    "內心平靜，像一次安靜的冥想",
    "静かな瞑想のような、心の平穏",
    "조용한 명상 같은 마음의 평화",
    "lying in the grass watching clouds drift by",
    "躺在草地上看云慢慢飘过",
    "躺在草地上看雲慢慢飄過",
    "草の上に寝転んで流れる雲を眺める",
    "풀밭에 누워 흘러가는 구름을 바라봐",
    "warm light and a quiet room, all is well",
    "温暖的灯光，安静的房间，一切都好",
    "溫暖的燈光，安靜的房間，一切都好",
    "あたたかな灯りと静かな部屋、すべて大丈夫",
    "따뜻한 불빛과 조용한 방, 다 괜찮아",
    "calm, quiet, gentle, slow, serene",
    "平静、安静、温柔、缓慢、安详",
    "平靜、安靜、溫柔、緩慢、安詳",
    "穏やか、静か、優しい、ゆっくり、のどか",
    "차분한, 조용한, 다정한, 느린, 평온한",
    "a peaceful night with nothing to worry about",
    "安宁的夜晚，没有任何烦恼",
    "安寧的夜晚，沒有任何煩惱",
    "何も心配のない穏やかな夜",
    "아무 걱정 없는 평온한 밤",
];

/// Upbeat: 15 ideas.
pub const UPBEAT_ANCHORS: &[&str] = &[
    "an upbeat, energetic song that makes you move",
    "让人想动起来的欢快歌曲",
    "讓人想動起來的歡快歌曲",
    "体が自然に動き出すアップテンポな曲",
    "몸이 절로 움직이는 신나는 노래",
    "everyone to the dance floor, jump with me",
    "大家都到舞池来，和我一起跳",
    "大家都到舞池來，和我一起跳",
    "みんなフロアに集まって、一緒に跳ぼう",
    "모두 플로어로 모여 나와 함께 뛰어",
    "tonight the whole town is celebrating",
    "今晚全城都在狂欢",
    "今晚全城都在狂歡",
    "今夜は街じゅうがお祭り騒ぎ",
    "오늘 밤 온 동네가 축제야",
    "let's go, turn the music up loud",
    "走吧，把音乐开到最大声",
    "走吧，把音樂開到最大聲",
    "さあ行こう、音楽をもっと大きく",
    "가자, 음악 볼륨을 높여",
    "so much energy, I can't stop smiling",
    "活力满满，笑容停不下来",
    "活力滿滿，笑容停不下來",
    "元気があふれて、笑顔が止まらない",
    "에너지가 넘쳐서 웃음이 멈추지 않아",
    "clap your hands and sing along with me",
    "拍拍手，跟我一起唱",
    "拍拍手，跟著我一起唱",
    "手をたたいて一緒に歌おう",
    "손뼉 치며 나와 함께 노래해",
    "today we celebrate, everything goes right",
    "今天来庆祝，一切都顺利",
    "今天來慶祝，一切都順利",
    "今日はお祝い、すべてうまくいく",
    "오늘은 축하하는 날, 모든 게 잘 풀려",
    "a fast beat that gets your heart racing",
    "让心跳加速的快节奏",
    "讓心跳加速的快節奏",
    "胸が高鳴る速いビート",
    "심장을 뛰게 하는 빠른 비트",
    "happy, bright, lively, fun, energetic",
    "快乐、明亮、热闹、有趣、充满活力",
    "快樂、明亮、熱鬧、有趣、充滿活力",
    "楽しい、明るい、にぎやか、元気いっぱい",
    "행복한, 밝은, 활기찬, 즐거운, 에너지 넘치는",
    "cheer up, today is going to be great",
    "打起精神，今天一定会很棒",
    "打起精神，今天一定會很棒",
    "元気出して、今日はきっといい日になる",
    "힘내, 오늘은 분명 멋진 날이 될 거야",
    "laughing with friends until the sun comes up",
    "和朋友们一起笑到天亮",
    "和朋友們一起笑到天亮",
    "朝まで仲間と笑い合う",
    "해 뜰 때까지 친구들과 웃고 떠들어",
    "jump higher, the night is young and loud",
    "跳得更高，夜还长，正热闹",
    "跳得更高，夜還長，正熱鬧",
    "もっと高く跳べ、夜はまだこれから",
    "더 높이 뛰어, 밤은 아직 길고 뜨거워",
    "nothing can slow us down, full of power",
    "什么都拖不慢我们，浑身是劲",
    "什麼都拖不慢我們，渾身是勁",
    "何にも止められない、力がみなぎる",
    "아무것도 우릴 늦출 수 없어, 힘이 넘쳐",
    "a fun, catchy song to dance to",
    "一首适合跳舞的欢乐洗脑歌",
    "一首適合跳舞的歡樂洗腦歌",
    "踊りたくなる楽しくてキャッチーな曲",
    "춤추고 싶은 즐겁고 중독성 있는 노래",
    "wake up, the sun is out, let's have fun",
    "醒醒吧，太阳出来了，一起去玩",
    "醒醒吧，太陽出來了，一起去玩",
    "起きて、太陽が昇った、楽しもう",
    "일어나, 해가 떴어, 신나게 놀자",
];

/// Sad: 15 ideas.
pub const SAD_ANCHORS: &[&str] = &[
    "a sorrowful song full of grief",
    "一首充满悲伤的歌",
    "一首充滿悲傷的歌",
    "悲しみに満ちた歌",
    "슬픔이 가득한 노래",
    "tears keep falling and I can't stop crying",
    "眼泪一直掉，我止不住地哭",
    "眼淚一直掉，我止不住地哭",
    "涙がこぼれて泣き止めない",
    "눈물이 계속 흘러 울음을 멈출 수 없어",
    "you said goodbye and walked away",
    "你说了再见，转身离开",
    "你說了再見，轉身離開",
    "君はさよならを言って去っていった",
    "너는 이별을 말하고 떠나갔어",
    "alone in an empty room, so lonely",
    "一个人在空荡荡的房间，好孤单",
    "一個人在空蕩蕩的房間，好孤單",
    "がらんとした部屋にひとり、とても寂しい",
    "텅 빈 방에 혼자, 너무 외로워",
    "my heart is broken into pieces",
    "我的心碎成了一片片",
    "這顆心碎成了一片片",
    "心が粉々に砕けてしまった",
    "내 마음이 산산조각 났어",
    "I miss you, but you will never come back",
    "我想你，可你再也不会回来",
    "我想你，可你再也不會回來",
    "会いたいのに、君はもう戻らない",
    "보고 싶지만 너는 다시 돌아오지 않아",
    "full of regret for what I lost",
    "为失去的一切而后悔",
    "為失去的一切而後悔",
    "失ったものへの後悔ばかり",
    "잃어버린 것들에 대한 후회뿐이야",
    "the pain will not go away",
    "这份痛怎么也消散不了",
    "這份痛怎麼也消散不了",
    "この痛みは消えてくれない",
    "이 아픔은 사라지지 않아",
    "only memories are left of us",
    "我们之间只剩下回忆",
    "我們之間只剩下回憶",
    "残ったのは二人の思い出だけ",
    "우리에겐 추억만 남았어",
    "sad, lonely, hurt, crying, hopeless",
    "悲伤、孤独、受伤、哭泣、绝望",
    "悲傷、孤獨、受傷、哭泣、絕望",
    "悲しい、寂しい、傷ついた、泣いている、絶望",
    "슬픈, 외로운, 상처 입은, 울고 있는, 절망적인",
    "mourning someone who is gone forever",
    "悼念永远离去的人",
    "悼念永遠離去的人",
    "永遠にいなくなった人を悼む",
    "영원히 떠난 사람을 애도해",
    "another sleepless night of sorrow",
    "又一个悲伤难眠的夜",
    "又一個悲傷難眠的夜",
    "悲しみで眠れない夜がまた来る",
    "슬픔에 잠 못 드는 또 한 번의 밤",
    "the words you said still hurt me",
    "你说过的话仍然刺痛着我",
    "你說過的話仍然刺痛著我",
    "君の言葉がまだ胸に刺さっている",
    "네가 한 말이 아직도 나를 아프게 해",
    "I'm falling apart and no one sees",
    "我正在崩溃，却没人看见",
    "我正在崩潰，卻沒人看見",
    "崩れていく僕に誰も気づかない",
    "무너지고 있는데 아무도 몰라",
    "the photos fade and my letters go unanswered",
    "照片褪了色，我的信也没有回音",
    "照片褪了色，我的信也沒有回音",
    "写真は色あせ、手紙に返事はない",
    "사진은 바래고 내 편지엔 답장이 없어",
];

/// Romantic: 15 ideas.
pub const ROMANTIC_ANCHORS: &[&str] = &[
    "a sweet romantic song",
    "一首甜蜜浪漫的歌",
    "這是一首甜蜜浪漫的歌",
    "甘くてロマンチックな歌",
    "달콤하고 로맨틱한 노래",
    "my love for you grows every single day",
    "我对你的爱一天比一天深",
    "我對你的愛一天比一天深",
    "君への愛は日ごとに深まっていく",
    "너를 향한 내 사랑은 날마다 깊어져",
    "let's spend every tomorrow side by side",
    "让我们并肩度过每一个明天",
    "讓我們並肩度過每一個明天",
    "これからの毎日を、肩を並べて過ごそう",
    "앞으로의 모든 내일을 나란히 함께 보내자",
    "a soft kiss in the moonlight",
    "月光下温柔的一吻",
    "月光下溫柔的一吻",
    "月明かりの下のやさしいキス",
    "달빛 아래 부드러운 입맞춤",
    "my heart beats only for you",
    "我的心只为你跳动",
    "我的心只為你跳動",
    "この胸は君のためだけに高鳴る",
    "내 심장은 너만을 위해 뛰어",
    "holding your hand, I never want to let go",
    "牵着你的手，永远不想放开",
    "牽著你的手，永遠不想放開",
    "君の手を握って、ずっと離したくない",
    "네 손을 잡고 절대 놓고 싶지 않아",
    "my darling, every day with you is precious",
    "亲爱的，和你在一起的每一天都很珍贵",
    "親愛的，和你在一起的每一天都很珍貴",
    "愛しい人、君と過ごす毎日が宝物",
    "내 사랑, 너와 함께하는 하루하루가 소중해",
    "will you marry me and share my life",
    "你愿意嫁给我，和我共度一生吗",
    "你願意嫁給我，和我共度一生嗎",
    "結婚して、人生を一緒に歩いてほしい",
    "나와 결혼해서 평생 함께해 줄래",
    "love, romance, sweet, tender, darling",
    "爱情、浪漫、甜蜜、温柔、亲爱的",
    "愛情、浪漫、甜蜜、溫柔、親愛的",
    "愛、ロマンス、甘い、優しい、恋人",
    "사랑, 로맨스, 달콤한, 다정한, 연인",
    "wrapped in your arms, I feel your love",
    "被你拥在怀里，感受着你的爱",
    "被你擁在懷裡，感受著你的愛",
    "君の腕に包まれて、愛を感じる",
    "네 품에 안겨 너의 사랑을 느껴",
    "thinking of you day and night, my heart flutters",
    "日日夜夜想着你，心里小鹿乱撞",
    "日日夜夜想著你，心裡小鹿亂撞",
    "朝も夜も君を想って胸がときめく",
    "밤낮으로 네 생각에 가슴이 설레",
    "fate brought the two of us together",
    "命运让我们两个走到一起",
    "命運讓我們兩個走到一起",
    "運命がふたりを引き合わせた",
    "운명이 우리 둘을 이어 주었어",
    "I blush every time you smile at me",
    "你一对我笑我就脸红",
    "你一對我笑我就臉紅",
    "君が微笑むたびに顔が赤くなる",
    "네가 웃어 줄 때마다 얼굴이 빨개져",
    "a tender love song for my sweetheart",
    "唱给心上人的温柔情歌",
    "唱給心上人的溫柔情歌",
    "恋人に贈る優しいラブソング",
    "연인에게 바치는 다정한 사랑 노래",
    "I promise to love you for the rest of my life",
    "我发誓会爱你一辈子",
    "我發誓會愛你一輩子",
    "一生君を愛すると誓うよ",
    "평생 너를 사랑하겠다고 약속해",
];

// ---- Style --------------------------------------------------------------------------------------

/// How far over an even share a guessed style must lead, from lyrics (from
/// a title alone, 0.1 more).
pub const STYLE_LEAD: f32 = 0.20;

// ---- Language -----------------------------------------------------------------------------------

/// Lyrics with fewer weighted letters (a CJK character counts three) say
/// nothing about their language.
pub const MIN_LYRICS: usize = 20;
/// The share of weighted letters that are CJK, from which a text is CJK.
pub const CJK_SHARE: f32 = 0.25;
/// Kana over this share of the Han and kana make a CJK text Japanese
/// (whatlang's own rule).
pub const KANA_SHARE: f32 = 0.05;
/// Distinct written-Cantonese characters that make Chinese lyrics Cantonese.
pub const CANTONESE_MIN: usize = 3;
