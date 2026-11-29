//! A small, hand-picked emoji table. Not the full Unicode set: this is the
//! subset people actually reach for, with the words they would search for.

pub struct Emoji {
    pub glyph: &'static str,
    pub name: &'static str,
    pub keywords: &'static str,
}

macro_rules! e {
    ($glyph:literal, $name:literal, $keywords:literal) => {
        Emoji {
            glyph: $glyph,
            name: $name,
            keywords: $keywords,
        }
    };
}

pub const EMOJI: &[Emoji] = &[
    e!("😀", "grinning", "smile happy face"),
    e!("😄", "grin", "smile happy face"),
    e!("😁", "beaming", "smile happy teeth"),
    e!("😂", "joy", "laugh tears funny lol"),
    e!("🤣", "rofl", "laugh rolling funny"),
    e!("😊", "blush", "smile shy warm"),
    e!("🙂", "slight smile", "smile ok"),
    e!("😉", "wink", "smile flirt"),
    e!("😍", "heart eyes", "love crush"),
    e!("🥰", "smiling hearts", "love adore"),
    e!("😘", "kiss", "love kiss"),
    e!("😎", "cool", "sunglasses cool"),
    e!("🤔", "thinking", "hmm think"),
    e!("😐", "neutral", "meh face"),
    e!("😴", "sleeping", "sleep tired"),
    e!("😭", "crying", "sad tears"),
    e!("😢", "sad", "cry tears"),
    e!("😡", "angry", "mad rage"),
    e!("🤯", "exploding head", "mind blown wow"),
    e!("🥳", "party", "celebrate birthday"),
    e!("🤝", "handshake", "deal agree"),
    e!("🙏", "pray", "thanks please"),
    e!("👏", "clap", "applause bravo"),
    e!("👍", "thumbs up", "yes ok like"),
    e!("👎", "thumbs down", "no dislike"),
    e!("👌", "ok hand", "perfect"),
    e!("✌️", "victory", "peace"),
    e!("🤞", "fingers crossed", "luck hope"),
    e!("💪", "muscle", "strong gym"),
    e!("🫡", "salute", "yes sir"),
    e!("👀", "eyes", "look watching"),
    e!("🧠", "brain", "smart think"),
    e!("❤️", "red heart", "love heart"),
    e!("🧡", "orange heart", "love heart"),
    e!("💛", "yellow heart", "love heart"),
    e!("💚", "green heart", "love heart"),
    e!("💙", "blue heart", "love heart"),
    e!("💜", "purple heart", "love heart"),
    e!("🖤", "black heart", "love heart"),
    e!("💔", "broken heart", "sad love"),
    e!("💯", "hundred", "perfect score"),
    e!("🔥", "fire", "hot lit"),
    e!("✨", "sparkles", "shine magic"),
    e!("⭐", "star", "favorite"),
    e!("🌟", "glowing star", "favorite shine"),
    e!("⚡", "bolt", "fast power"),
    e!("💥", "boom", "explosion"),
    e!("🎉", "party popper", "celebrate done"),
    e!("🎊", "confetti", "celebrate"),
    e!("🚀", "rocket", "launch ship fast"),
    e!("🛠️", "tools", "fix build"),
    e!("🔧", "wrench", "fix tool"),
    e!("🔨", "hammer", "build tool"),
    e!("⚙️", "gear", "settings config"),
    e!("🧪", "test tube", "test experiment"),
    e!("🐛", "bug", "issue error"),
    e!("✅", "check", "done yes ok"),
    e!("☑️", "checkbox", "done task"),
    e!("❌", "cross", "no fail error"),
    e!("⚠️", "warning", "caution alert"),
    e!("🚫", "prohibited", "no stop"),
    e!("⛔", "no entry", "stop"),
    e!("❓", "question", "help"),
    e!("❗", "exclamation", "important"),
    e!("💡", "idea", "bulb tip"),
    e!("📌", "pin", "keep"),
    e!("📍", "location", "place map"),
    e!("📎", "paperclip", "attach"),
    e!("🔗", "link", "url chain"),
    e!("📝", "memo", "note write"),
    e!("📄", "page", "document file"),
    e!("📁", "folder", "directory"),
    e!("🗂️", "dividers", "organize files"),
    e!("📊", "chart", "stats data"),
    e!("📈", "chart up", "growth stats"),
    e!("📉", "chart down", "loss stats"),
    e!("💰", "money bag", "cash rich"),
    e!("💸", "money wings", "spend"),
    e!("💳", "card", "pay credit"),
    e!("🧾", "receipt", "invoice bill"),
    e!("🛒", "cart", "shop buy"),
    e!("📦", "package", "box ship"),
    e!("📅", "calendar", "date schedule"),
    e!("⏰", "alarm", "time reminder"),
    e!("⏳", "hourglass", "wait time"),
    e!("⌛", "hourglass done", "time"),
    e!("🕒", "clock", "time"),
    e!("🔔", "bell", "notify alert"),
    e!("🔕", "bell off", "mute"),
    e!("🔒", "lock", "secure private"),
    e!("🔓", "unlock", "open"),
    e!("🔑", "key", "password access"),
    e!("🛡️", "shield", "security safe"),
    e!("👤", "user", "person account"),
    e!("👥", "users", "team people"),
    e!("💬", "speech", "chat message"),
    e!("📧", "email", "mail"),
    e!("📞", "phone", "call"),
    e!("📱", "mobile", "phone"),
    e!("💻", "laptop", "computer code"),
    e!("🖥️", "desktop", "computer monitor"),
    e!("⌨️", "keyboard", "type input"),
    e!("🖱️", "mouse", "click"),
    e!("🖨️", "printer", "print"),
    e!("💾", "floppy", "save disk"),
    e!("📀", "dvd", "disk"),
    e!("🎧", "headphones", "music listen"),
    e!("🎵", "note", "music song"),
    e!("🎬", "clapper", "movie film"),
    e!("📷", "camera", "photo"),
    e!("🖼️", "picture", "image photo"),
    e!("🎨", "palette", "design color art"),
    e!("✏️", "pencil", "write edit"),
    e!("🖊️", "pen", "write"),
    e!("🖌️", "brush", "paint"),
    e!("📚", "books", "read study"),
    e!("📖", "open book", "read"),
    e!("🎓", "graduation", "school learn"),
    e!("🏆", "trophy", "win award"),
    e!("🥇", "gold", "first win"),
    e!("🎯", "target", "goal aim"),
    e!("🧩", "puzzle", "solve piece"),
    e!("🎮", "gamepad", "game play"),
    e!("♟️", "chess", "strategy"),
    e!("🏠", "house", "home"),
    e!("🏢", "office", "work building"),
    e!("🌍", "earth", "world globe"),
    e!("🗺️", "map", "travel"),
    e!("✈️", "plane", "travel flight"),
    e!("🚗", "car", "drive"),
    e!("🚲", "bike", "cycle"),
    e!("🚶", "walk", "walking"),
    e!("🏃", "run", "running fast"),
    e!("☕", "coffee", "cafe drink"),
    e!("🍵", "tea", "drink"),
    e!("🍺", "beer", "drink pub"),
    e!("🍕", "pizza", "food"),
    e!("🍔", "burger", "food"),
    e!("🍎", "apple", "fruit food"),
    e!("🍌", "banana", "fruit"),
    e!("🌮", "taco", "food"),
    e!("🍰", "cake", "dessert birthday"),
    e!("🌞", "sun", "sunny day"),
    e!("🌙", "moon", "night"),
    e!("☁️", "cloud", "weather"),
    e!("🌧️", "rain", "weather"),
    e!("❄️", "snow", "cold winter"),
    e!("🌈", "rainbow", "color"),
    e!("🌱", "seedling", "grow plant"),
    e!("🌳", "tree", "nature"),
    e!("🌸", "blossom", "flower"),
    e!("🐶", "dog", "pet puppy"),
    e!("🐱", "cat", "pet kitten"),
    e!("🐟", "fish", "sea"),
    e!("🦄", "unicorn", "magic"),
    e!("👋", "wave", "hello bye"),
    e!("🤗", "hug", "welcome"),
    e!("🫶", "heart hands", "love"),
    e!("💤", "zzz", "sleep"),
    e!("💀", "skull", "dead"),
    e!("👻", "ghost", "halloween"),
    e!("🤖", "robot", "ai bot"),
    e!("🧑‍💻", "developer", "code programmer"),
    e!("🕵️", "detective", "search investigate"),
    e!("🧑‍🍳", "cook", "chef food"),
    e!("🧑‍🔧", "mechanic", "repair"),
];

/// Splits a query into words and returns the best matches.
pub fn search(query: &str, limit: usize) -> Vec<&'static Emoji> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return EMOJI.iter().take(limit).collect();
    }
    let words: Vec<&str> = needle.split_whitespace().collect();
    let mut scored: Vec<(i32, &'static Emoji)> = EMOJI
        .iter()
        .filter_map(|entry| {
            let name = entry.name.to_lowercase();
            let haystack = format!("{} {} {}", name, entry.keywords, entry.glyph);
            let mut score = 0;
            for word in &words {
                if name == *word {
                    score += 60;
                } else if name.starts_with(word) {
                    score += 40;
                } else if name.contains(word) {
                    score += 25;
                } else if haystack.split_whitespace().any(|token| token == *word) {
                    score += 18;
                } else if haystack.contains(word) {
                    score += 8;
                }
            }
            if score == 0 {
                None
            } else {
                Some((score, entry))
            }
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(b.1.name)));
    scored.into_iter().take(limit).map(|(_, entry)| entry).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_name_and_keyword() {
        assert_eq!(search("fire", 1)[0].glyph, "🔥");
        assert_eq!(search("check", 1)[0].glyph, "✅");
        assert!(!search("zzzznotanemoji", 5).iter().any(|e| e.name == "fire"));
    }
}
