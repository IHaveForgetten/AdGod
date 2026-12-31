use crate::config::models::SafeSearchConfig;
use serde::Serialize;
use std::collections::HashSet;
use std::sync::LazyLock;

pub const STARTER_THREATS: &str = include_str!("../../assets/starter_threats.txt");

static THREAT_DOMAINS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let mut set = HashSet::new();
    for line in STARTER_THREATS.lines() {
        let t = line.trim().to_ascii_lowercase();
        if t.is_empty() || t.starts_with('#') || t.starts_with('!') {
            continue;
        }
        // Strip path portion if present (e.g., "amtso.org/...")
        let host = t.split('/').next().unwrap_or("").trim_end_matches('.');
        if host.contains('.') && !host.contains(' ') {
            set.insert(host.to_string());
        }
    }
    set
});

// Built-in representative adult/explicit domain set for offline parental control
static PARENTAL_DOMAINS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    [
        "pornhub.com",
        "xvideos.com",
        "xnxx.com",
        "xhamster.com",
        "redtube.com",
        "youporn.com",
        "spankbang.com",
        "onlyfans.com",
        "chaturbate.com",
        "stripchat.com",
        "livejasmin.com",
        "bongacams.com",
        "cam4.com",
        "myfreecams.com",
        "brazzers.com",
        "naughtyamerica.com",
        "bangbros.com",
        "rule34.xxx",
        "nhentai.net",
        "e-hentai.org",
        "exhentai.org",
        "javlibrary.com",
        "missav.com",
        "adult.test.adgod.local",
    ]
    .into_iter()
    .collect()
});

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub domains: &'static [&'static str],
}

pub const BLOCKED_SERVICES_CATALOG: &[ServiceDef] = &[
    ServiceDef { id: "tiktok", name: "TikTok", category: "Video", domains: &["tiktok.com", "tiktokv.com", "tiktokcdn.com", "musical.ly"] },
    ServiceDef { id: "douyin", name: "抖音 (Douyin)", category: "Video", domains: &["douyin.com", "douyinvod.com", "douyincdn.com", "amemv.com"] },
    ServiceDef { id: "youtube", name: "YouTube", category: "Video", domains: &["youtube.com", "youtu.be", "googlevideo.com", "ytimg.com"] },
    ServiceDef { id: "bilibili", name: "哔哩哔哩 (Bilibili)", category: "Video", domains: &["bilibili.com", "bilivideo.com", "hdslb.com", "b23.tv"] },
    ServiceDef { id: "iqiyi", name: "爱奇艺 (iQIYI)", category: "Video", domains: &["iqiyi.com", "iqiyipic.com", "71.am", "qy.net"] },
    ServiceDef { id: "youku", name: "优酷 (Youku)", category: "Video", domains: &["youku.com", "ykimg.com", "tudou.com"] },
    ServiceDef { id: "netflix", name: "Netflix", category: "Video", domains: &["netflix.com", "netflix.net", "nflxvideo.net", "nflximg.net"] },
    ServiceDef { id: "twitch", name: "Twitch", category: "Video", domains: &["twitch.tv", "ttvnw.net", "jtvnw.net"] },
    ServiceDef { id: "spotify", name: "Spotify", category: "Media", domains: &["spotify.com", "scdn.co", "spotifycdn.com"] },
    ServiceDef { id: "wechat", name: "微信 (WeChat)", category: "Social", domains: &["weixin.qq.com", "wechat.com", "wx.qq.com", "wxs.qq.com"] },
    ServiceDef { id: "qq", name: "QQ", category: "Social", domains: &["im.qq.com", "qzone.qq.com", "ti.qq.com"] },
    ServiceDef { id: "weibo", name: "微博 (Weibo)", category: "Social", domains: &["weibo.com", "weibo.cn", "sinaimg.cn"] },
    ServiceDef { id: "xiaohongshu", name: "小红书 (RED)", category: "Social", domains: &["xiaohongshu.com", "xhscdn.com"] },
    ServiceDef { id: "zhihu", name: "知乎 (Zhihu)", category: "Social", domains: &["zhihu.com", "zhimg.com"] },
    ServiceDef { id: "facebook", name: "Facebook", category: "Social", domains: &["facebook.com", "fb.com", "fbcdn.net", "fbsbx.com"] },
    ServiceDef { id: "instagram", name: "Instagram", category: "Social", domains: &["instagram.com", "cdninstagram.com"] },
    ServiceDef { id: "twitter", name: "X / Twitter", category: "Social", domains: &["twitter.com", "x.com", "twimg.com", "t.co"] },
    ServiceDef { id: "reddit", name: "Reddit", category: "Social", domains: &["reddit.com", "redd.it", "redditmedia.com", "redditstatic.com"] },
    ServiceDef { id: "discord", name: "Discord", category: "Social", domains: &["discord.com", "discordapp.com", "discordapp.net", "discord.gg"] },
    ServiceDef { id: "telegram", name: "Telegram", category: "Social", domains: &["telegram.org", "t.me", "telegram.me", "telegra.ph"] },
    ServiceDef { id: "whatsapp", name: "WhatsApp", category: "Social", domains: &["whatsapp.com", "whatsapp.net"] },
    ServiceDef { id: "snapchat", name: "Snapchat", category: "Social", domains: &["snapchat.com", "sc-cdn.net"] },
    ServiceDef { id: "pinterest", name: "Pinterest", category: "Social", domains: &["pinterest.com", "pinimg.com"] },
    ServiceDef { id: "steam", name: "Steam", category: "Gaming", domains: &["steampowered.com", "steamcommunity.com", "steamstatic.com", "steamserver.net"] },
    ServiceDef { id: "epic_games", name: "Epic Games", category: "Gaming", domains: &["epicgames.com", "unrealengine.com"] },
    ServiceDef { id: "roblox", name: "Roblox", category: "Gaming", domains: &["roblox.com", "rbxcdn.com"] },
    ServiceDef { id: "minecraft", name: "Minecraft", category: "Gaming", domains: &["minecraft.net", "mojang.com"] },
    ServiceDef { id: "chatgpt", name: "ChatGPT / OpenAI", category: "AI", domains: &["chatgpt.com", "openai.com", "oaistatic.com", "oaiusercontent.com"] },
    ServiceDef { id: "amazon", name: "Amazon", category: "Shopping", domains: &["amazon.com", "amazon.cn", "ssl-images-amazon.com"] },
    ServiceDef { id: "taobao", name: "淘宝 / 天猫", category: "Shopping", domains: &["taobao.com", "tmall.com", "tbcache.com"] },
    ServiceDef { id: "jd", name: "京东 (JD.com)", category: "Shopping", domains: &["jd.com", "360buyimg.com", "jdpay.com"] },
    ServiceDef { id: "pinduoduo", name: "拼多多 (PDD)", category: "Shopping", domains: &["pinduoduo.com", "yangkeduo.com", "pddpic.com"] },
    ServiceDef { id: "apple_private_relay", name: "Apple Private Relay", category: "Privacy", domains: &["mask.icloud.com", "mask-h2.icloud.com"] },
];

fn matches_domain_or_parent<'a, F>(domain: &'a str, mut pred: F) -> Option<&'a str>
where
    F: FnMut(&str) -> bool,
{
    if pred(domain) {
        return Some(domain);
    }
    let mut rem = domain;
    while let Some(pos) = rem.find('.') {
        rem = &rem[pos + 1..];
        if pred(rem) {
            return Some(rem);
        }
    }
    None
}

pub fn check_safe_browsing(domain: &str) -> Option<String> {
    let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    matches_domain_or_parent(&clean, |d| THREAT_DOMAINS.contains(d)).map(|m| m.to_string())
}

pub fn check_parental(domain: &str) -> Option<String> {
    let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    matches_domain_or_parent(&clean, |d| PARENTAL_DOMAINS.contains(d)).map(|m| m.to_string())
}

pub fn check_blocked_services(domain: &str, blocked_ids: &[String]) -> Option<(&'static str, &'static str)> {
    if blocked_ids.is_empty() {
        return None;
    }
    let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    for id in blocked_ids {
        if let Some(svc) = BLOCKED_SERVICES_CATALOG.iter().find(|s| s.id == id) {
            for &pat in svc.domains {
                if clean == pat || clean.ends_with(&format!(".{pat}")) {
                    return Some((svc.id, pat));
                }
            }
        }
    }
    None
}

/// Returns a CNAME target enforcing Safe Search when applicable.
pub fn check_safe_search(domain: &str, cfg: &SafeSearchConfig) -> Option<&'static str> {
    if !cfg.enabled {
        return None;
    }
    let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();

    if cfg.google
        && (clean == "www.google.com"
            || clean == "google.com"
            || clean == "www.google.com.hk"
            || clean == "www.google.co.jp"
            || clean == "www.google.co.uk")
    {
        return Some("forcesafesearch.google.com");
    }
    if cfg.bing && (clean == "www.bing.com" || clean == "bing.com" || clean == "cn.bing.com") {
        return Some("strict.bing.com");
    }
    if cfg.youtube
        && (clean == "www.youtube.com"
            || clean == "m.youtube.com"
            || clean == "youtubei.googleapis.com"
            || clean == "youtube.googleapis.com"
            || clean == "www.youtube-nocookie.com")
    {
        return Some("restrictmoderate.youtube.com");
    }
    if cfg.duckduckgo && (clean == "duckduckgo.com" || clean == "www.duckduckgo.com") {
        return Some("safe.duckduckgo.com");
    }
    if cfg.ecosia && (clean == "www.ecosia.org" || clean == "ecosia.org") {
        return Some("safe.ecosia.org");
    }
    if cfg.pixabay && (clean == "pixabay.com" || clean == "www.pixabay.com") {
        return Some("safesearch.pixabay.com");
    }
    if cfg.yandex && (clean == "yandex.com" || clean == "www.yandex.com" || clean == "yandex.ru") {
        return Some("familysearch.yandex.ru");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_threats_parental_services_and_safesearch() {
        assert!(check_safe_browsing("test-malware.adgod.local").is_some());
        assert!(check_safe_browsing("sub.coinhive.com").is_some());
        assert!(check_safe_browsing("example.com").is_none());

        assert!(check_parental("www.pornhub.com").is_some());
        assert!(check_parental("rust-lang.org").is_none());

        let blocked = vec!["bilibili".to_string(), "tiktok".to_string()];
        assert_eq!(
            check_blocked_services("api.bilibili.com", &blocked),
            Some(("bilibili", "bilibili.com"))
        );
        assert_eq!(check_blocked_services("github.com", &blocked), None);

        let mut ss = SafeSearchConfig::default();
        ss.enabled = true;
        assert_eq!(
            check_safe_search("www.google.com", &ss),
            Some("forcesafesearch.google.com")
        );
        assert_eq!(check_safe_search("www.bing.com", &ss), Some("strict.bing.com"));
        ss.bing = false;
        assert_eq!(check_safe_search("www.bing.com", &ss), None);
    }
}
