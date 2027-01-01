import Foundation

public struct CompanyInfo: Codable, Equatable, Sendable {
    public let name: String
    public let category: String

    public init(name: String, category: String) {
        self.name = name
        self.category = category
    }
}

public enum CompanyDb {
    private static let domainCompanies: [(suffix: String, name: String, category: String)] = [
        // Google
        ("doubleclick.net", "Google", "Advertising"),
        ("googlesyndication.com", "Google", "Advertising"),
        ("googleadservices.com", "Google", "Advertising"),
        ("google-analytics.com", "Google", "Analytics"),
        ("googletagmanager.com", "Google", "Analytics"),
        ("googletagservices.com", "Google", "Advertising"),
        ("adservice.google.com", "Google", "Advertising"),
        ("adsense.google.com", "Google", "Advertising"),
        ("2mdn.net", "Google", "Advertising"),
        ("admob.com", "Google", "Advertising"),
        ("crashlytics.com", "Google", "Telemetry"),
        ("firebaseio.com", "Google", "Analytics"),
        ("youtube.com", "Google", "CDN"),
        ("googleapis.com", "Google", "CDN"),
        ("gstatic.com", "Google", "CDN"),
        ("google.com", "Google", "Search"),
        // Meta
        ("facebook.net", "Meta", "Social"),
        ("facebook.com", "Meta", "Social"),
        ("fbcdn.net", "Meta", "CDN"),
        ("instagram.com", "Meta", "Social"),
        ("atdmt.com", "Meta", "Advertising"),
        // Microsoft
        ("clarity.ms", "Microsoft", "Analytics"),
        ("bat.bing.com", "Microsoft", "Advertising"),
        ("c.bing.com", "Microsoft", "Telemetry"),
        ("telemetry.microsoft.com", "Microsoft", "Telemetry"),
        ("data.microsoft.com", "Microsoft", "Telemetry"),
        ("bing.com", "Microsoft", "Search"),
        ("ads.linkedin.com", "Microsoft", "Advertising"),
        ("licdn.com", "Microsoft", "Social"),
        // Amazon
        ("amazon-adsystem.com", "Amazon", "Advertising"),
        ("assoc-amazon.com", "Amazon", "Advertising"),
        ("amazonaws.com", "Amazon", "CDN"),
        ("cloudfront.net", "Amazon", "CDN"),
        // Baidu
        ("pos.baidu.com", "Baidu", "Advertising"),
        ("cpro.baidu.com", "Baidu", "Advertising"),
        ("cpro2.baidu.com", "Baidu", "Advertising"),
        ("hm.baidu.com", "Baidu", "Analytics"),
        ("eclick.baidu.com", "Baidu", "Advertising"),
        ("nsclick.baidu.com", "Baidu", "Analytics"),
        ("baidustatic.com", "Baidu", "CDN"),
        ("bdstatic.com", "Baidu", "CDN"),
        ("baidu.com", "Baidu", "Search"),
        // Alibaba
        ("tanx.com", "Alibaba", "Advertising"),
        ("mmstat.com", "Alibaba", "Analytics"),
        ("umeng.com", "Alibaba", "Analytics"),
        ("umengcloud.com", "Alibaba", "Analytics"),
        ("cnzz.com", "Alibaba", "Analytics"),
        ("atanx.alicdn.com", "Alibaba", "Advertising"),
        ("afpmm.alicdn.com", "Alibaba", "Advertising"),
        ("alicdn.com", "Alibaba", "CDN"),
        ("taobao.com", "Alibaba", "E-Commerce"),
        ("tmall.com", "Alibaba", "E-Commerce"),
        ("atm.youku.com", "Alibaba", "Advertising"),
        // Tencent
        ("gdt.qq.com", "Tencent", "Advertising"),
        ("e.qq.com", "Tencent", "Advertising"),
        ("l.qq.com", "Tencent", "Advertising"),
        ("pgdt.gtimg.cn", "Tencent", "Advertising"),
        ("tajs.qq.com", "Tencent", "Analytics"),
        ("pingjs.qq.com", "Tencent", "Analytics"),
        ("beacon.qq.com", "Tencent", "Telemetry"),
        ("bugly.qq.com", "Tencent", "Telemetry"),
        ("report.qq.com", "Tencent", "Telemetry"),
        ("qq.com", "Tencent", "Social"),
        ("gtimg.cn", "Tencent", "CDN"),
        // ByteDance
        ("pangolin-sdk-toutiao.com", "ByteDance", "Advertising"),
        ("pangle.cn", "ByteDance", "Advertising"),
        ("ad.toutiao.com", "ByteDance", "Advertising"),
        ("mon.snssdk.com", "ByteDance", "Telemetry"),
        ("log.snssdk.com", "ByteDance", "Telemetry"),
        ("snssdk.com", "ByteDance", "Analytics"),
        ("data.bytedance.com", "ByteDance", "Analytics"),
        ("analytics.tiktok.com", "ByteDance", "Analytics"),
        ("ads-api.tiktok.com", "ByteDance", "Advertising"),
        ("tiktok.com", "ByteDance", "Social"),
        ("toutiao.com", "ByteDance", "Media"),
        // JD / Sina / Bilibili / NetEase / 360 / Xiaomi / Huawei / iQIYI
        ("adx.jd.com", "JD.com", "Advertising"),
        ("dsp-x.jd.com", "JD.com", "Advertising"),
        ("im-x.jd.com", "JD.com", "Advertising"),
        ("mars.jd.com", "JD.com", "Analytics"),
        ("jd.com", "JD.com", "E-Commerce"),
        ("sax.sina.com.cn", "Sina / Weibo", "Advertising"),
        ("saxs.sina.com.cn", "Sina / Weibo", "Advertising"),
        ("biz.weibo.com", "Sina / Weibo", "Advertising"),
        ("weibo.com", "Sina / Weibo", "Social"),
        ("cm.bilibili.com", "Bilibili", "Advertising"),
        ("bilibili.com", "Bilibili", "Media"),
        ("ad.163.com", "NetEase", "Advertising"),
        ("nex.163.com", "NetEase", "Advertising"),
        ("g.163.com", "NetEase", "Advertising"),
        ("apm.netease.com", "NetEase", "Telemetry"),
        ("ad.360.cn", "Qihoo 360", "Advertising"),
        ("e.360.cn", "Qihoo 360", "Advertising"),
        ("mediav.com", "Qihoo 360", "Advertising"),
        ("ad.xiaomi.com", "Xiaomi", "Advertising"),
        ("tracking.miui.com", "Xiaomi", "Telemetry"),
        ("ad.hicloud.com", "Huawei", "Advertising"),
        ("metrics.data.hicloud.com", "Huawei", "Telemetry"),
        ("logservice.hicloud.com", "Huawei", "Telemetry"),
        ("ad.iqiyi.com", "iQIYI", "Advertising"),
        ("cupid.iqiyi.com", "iQIYI", "Advertising"),
        // Major AdTech & Analytics Vendors
        ("criteo.com", "Criteo", "Advertising"),
        ("criteo.net", "Criteo", "Advertising"),
        ("taboola.com", "Taboola", "Advertising"),
        ("outbrain.com", "Outbrain", "Advertising"),
        ("adnxs.com", "Xandr (Microsoft)", "Advertising"),
        ("appnexus.com", "Xandr (Microsoft)", "Advertising"),
        ("pubmatic.com", "PubMatic", "Advertising"),
        ("rubiconproject.com", "Magnite", "Advertising"),
        ("openx.net", "OpenX", "Advertising"),
        ("casalemedia.com", "Index Exchange", "Advertising"),
        ("demdex.net", "Adobe", "Analytics"),
        ("omtrdc.net", "Adobe", "Analytics"),
        ("adobedtm.com", "Adobe", "Analytics"),
        ("bluekai.com", "Oracle", "Analytics"),
        ("krxd.net", "Salesforce", "Analytics"),
        ("hotjar.com", "Hotjar", "Analytics"),
        ("hotjar.io", "Hotjar", "Analytics"),
        ("mixpanel.com", "Mixpanel", "Analytics"),
        ("amplitude.com", "Amplitude", "Analytics"),
        ("segment.io", "Twilio Segment", "Analytics"),
        ("segment.com", "Twilio Segment", "Analytics"),
        ("fullstory.com", "FullStory", "Analytics"),
        ("scorecardresearch.com", "Comscore", "Analytics"),
        ("comscore.com", "Comscore", "Analytics"),
        ("quantserve.com", "Quantcast", "Analytics"),
        ("newrelic.com", "New Relic", "Telemetry"),
        ("nr-data.net", "New Relic", "Telemetry"),
        ("sentry.io", "Sentry", "Telemetry"),
        ("appsflyer.com", "AppsFlyer", "Analytics"),
        ("adjust.com", "Adjust", "Analytics"),
        ("branch.io", "Branch", "Analytics"),
        ("cloudflare.com", "Cloudflare", "CDN"),
        ("twitter.com", "X (Twitter)", "Social"),
        ("x.com", "X (Twitter)", "Social"),
        ("mc.yandex.ru", "Yandex", "Analytics"),
        ("an.yandex.ru", "Yandex", "Advertising"),
        ("sensorsdata.cn", "Sensors Data", "Analytics"),
        ("growingio.com", "GrowingIO", "Analytics"),
        ("talkingdata.com", "TalkingData", "Analytics"),
        ("miaozhen.com", "Miaozhen", "Analytics"),
        ("admaster.com.cn", "AdMaster", "Analytics"),
        ("ipinyou.com", "iPinYou", "Advertising"),
        ("51.la", "51.la", "Analytics"),
        ("getui.com", "GeTui", "Telemetry"),
        ("jpush.cn", "Aurora (JPush)", "Telemetry"),
        ("popads.net", "PopAds", "Advertising"),
        ("mgid.com", "MGID", "Advertising"),
        ("adsrvr.org", "The Trade Desk", "Advertising"),
        ("smartadserver.com", "Equativ", "Advertising"),
        ("adsafeprotected.com", "IAS", "Analytics"),
        ("moatads.com", "Oracle", "Analytics"),
        ("unity3d.com", "Unity", "Advertising"),
        ("applovin.com", "AppLovin", "Advertising"),
        ("ironsrc.com", "Unity ironSource", "Advertising"),
        ("vungle.com", "Liftoff", "Advertising"),
        ("inmobi.com", "InMobi", "Advertising"),
        ("doubleverify.com", "DoubleVerify", "Analytics"),
    ]

    public static func lookup(domain: String) -> CompanyInfo {
        var clean = domain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        while clean.hasSuffix(".") {
            clean.removeLast()
        }
        for entry in domainCompanies {
            if clean == entry.suffix || clean.hasSuffix(".\(entry.suffix)") {
                return CompanyInfo(name: entry.name, category: entry.category)
            }
        }
        return CompanyInfo(name: "Other / Direct", category: "General")
    }
}
