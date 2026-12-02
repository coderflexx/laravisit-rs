/// Fragments that mark a user agent as a crawler, compared in lower case.
///
/// The list covers search engines, social previews, SEO tools, monitoring services, HTTP
/// libraries and headless browsers. It is a short heuristic rather than a full database.
const CRAWLER_MARKERS: &[&str] = &[
    "bot",
    "crawl",
    "spider",
    "slurp",
    "mediapartners",
    "facebookexternalhit",
    "facebookcatalog",
    "embedly",
    "quora link preview",
    "whatsapp",
    "skypeuripreview",
    "bitlybot",
    "vkshare",
    "pinterest",
    "chrome-lighthouse",
    "pagespeed",
    "headlesschrome",
    "phantomjs",
    "puppeteer",
    "playwright",
    "selenium",
    "curl/",
    "wget/",
    "python-requests",
    "python-urllib",
    "aiohttp",
    "httpclient",
    "okhttp",
    "go-http-client",
    "java/",
    "libwww-perl",
    "axios/",
    "node-fetch",
    "postmanruntime",
    "insomnia",
    "pingdom",
    "scrapy",
    "archive.org",
    "ia_archiver",
    "feedfetcher",
    "feedburner",
    "w3c_validator",
    "statuscake",
];

/// Device and product names that contain a crawler marker but belong to people's browsers, such
/// as Cubot phones. They are removed before the markers are checked.
const BROWSER_NAMES: &[&str] = &["cubot"];

/// Whether `user_agent` looks like a crawler rather than a person's browser.
///
/// An empty user agent counts as a crawler, since browsers always send one.
#[must_use]
pub fn is_crawler(user_agent: &str) -> bool {
    let mut user_agent = user_agent.trim().to_ascii_lowercase();
    if user_agent.is_empty() {
        return true;
    }
    for name in BROWSER_NAMES {
        user_agent = user_agent.replace(name, " ");
    }

    CRAWLER_MARKERS
        .iter()
        .any(|marker| user_agent.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::is_crawler;

    #[test]
    fn search_engines_and_tools_are_crawlers() {
        for agent in [
            "Googlebot",
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
            "Mozilla/5.0 (compatible; bingbot/2.0; +http://www.bing.com/bingbot.htm)",
            "facebookexternalhit/1.1",
            "curl/8.4.0",
            "Mozilla/5.0 (compatible; UptimeRobot/2.0; http://www.uptimerobot.com/)",
            "Mozilla/5.0 (Linux; Android 10; CUBOT X30) Googlebot/2.1",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 HeadlessChrome/120.0 Safari/537.36",
            "",
        ] {
            assert!(is_crawler(agent), "{agent:?} should be a crawler");
        }
    }

    #[test]
    fn browsers_are_not_crawlers() {
        for agent in [
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36",
            "Mozilla/5.0 (X11; Linux x86_64; rv:127.0) Gecko/20100101 Firefox/127.0",
            "Mozilla/5.0 (Linux; Android 10; CUBOT X30) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Mobile Safari/537.36",
            "Mozilla/5.0 (Linux; Android 13; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Mobile Safari/537.36",
        ] {
            assert!(!is_crawler(agent), "{agent:?} should not be a crawler");
        }
    }
}
