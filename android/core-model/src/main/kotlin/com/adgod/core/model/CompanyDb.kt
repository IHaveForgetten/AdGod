package com.adgod.core.model

import kotlinx.serialization.Serializable

@Serializable
data class CompanyInfo(
    val name: String,
    val category: String
)

/**
 * Direct port of src-tauri/src/engine/company_db.rs domain-to-company mapping table.
 */
object CompanyDb {
    private val UNKNOWN = CompanyInfo(name = "Other / Direct", category = "General")

    private val DOMAIN_COMPANIES: List<Triple<String, String, String>> = listOf(
        // Google
        Triple("doubleclick.net", "Google", "Advertising"),
        Triple("googlesyndication.com", "Google", "Advertising"),
        Triple("googleadservices.com", "Google", "Advertising"),
        Triple("google-analytics.com", "Google", "Analytics"),
        Triple("googletagmanager.com", "Google", "Analytics"),
        Triple("googletagservices.com", "Google", "Advertising"),
        Triple("adservice.google.com", "Google", "Advertising"),
        Triple("adsense.google.com", "Google", "Advertising"),
        Triple("2mdn.net", "Google", "Advertising"),
        Triple("admob.com", "Google", "Advertising"),
        Triple("crashlytics.com", "Google", "Telemetry"),
        Triple("firebaseio.com", "Google", "Analytics"),
        Triple("youtube.com", "Google", "CDN"),
        Triple("googleapis.com", "Google", "CDN"),
        Triple("gstatic.com", "Google", "CDN"),
        Triple("google.com", "Google", "Search"),
        // Meta
        Triple("facebook.net", "Meta", "Social"),
        Triple("facebook.com", "Meta", "Social"),
        Triple("fbcdn.net", "Meta", "CDN"),
        Triple("instagram.com", "Meta", "Social"),
        Triple("atdmt.com", "Meta", "Advertising"),
        // Microsoft
        Triple("clarity.ms", "Microsoft", "Analytics"),
        Triple("bat.bing.com", "Microsoft", "Advertising"),
        Triple("c.bing.com", "Microsoft", "Telemetry"),
        Triple("telemetry.microsoft.com", "Microsoft", "Telemetry"),
        Triple("data.microsoft.com", "Microsoft", "Telemetry"),
        Triple("bing.com", "Microsoft", "Search"),
        Triple("ads.linkedin.com", "Microsoft", "Advertising"),
        Triple("licdn.com", "Microsoft", "Social"),
        // Amazon
        Triple("amazon-adsystem.com", "Amazon", "Advertising"),
        Triple("assoc-amazon.com", "Amazon", "Advertising"),
        Triple("amazonaws.com", "Amazon", "CDN"),
        Triple("cloudfront.net", "Amazon", "CDN"),
        // Baidu
        Triple("pos.baidu.com", "Baidu", "Advertising"),
        Triple("cpro.baidu.com", "Baidu", "Advertising"),
        Triple("cpro2.baidu.com", "Baidu", "Advertising"),
        Triple("hm.baidu.com", "Baidu", "Analytics"),
        Triple("eclick.baidu.com", "Baidu", "Advertising"),
        Triple("nsclick.baidu.com", "Baidu", "Analytics"),
        Triple("baidustatic.com", "Baidu", "CDN"),
        Triple("bdstatic.com", "Baidu", "CDN"),
        Triple("baidu.com", "Baidu", "Search"),
        // Alibaba
        Triple("tanx.com", "Alibaba", "Advertising"),
        Triple("mmstat.com", "Alibaba", "Analytics"),
        Triple("umeng.com", "Alibaba", "Analytics"),
        Triple("umengcloud.com", "Alibaba", "Analytics"),
        Triple("cnzz.com", "Alibaba", "Analytics"),
        Triple("atanx.alicdn.com", "Alibaba", "Advertising"),
        Triple("afpmm.alicdn.com", "Alibaba", "Advertising"),
        Triple("alicdn.com", "Alibaba", "CDN"),
        Triple("taobao.com", "Alibaba", "E-Commerce"),
        Triple("tmall.com", "Alibaba", "E-Commerce"),
        Triple("atm.youku.com", "Alibaba", "Advertising"),
        // Tencent
        Triple("gdt.qq.com", "Tencent", "Advertising"),
        Triple("e.qq.com", "Tencent", "Advertising"),
        Triple("l.qq.com", "Tencent", "Advertising"),
        Triple("pgdt.gtimg.cn", "Tencent", "Advertising"),
        Triple("tajs.qq.com", "Tencent", "Analytics"),
        Triple("pingjs.qq.com", "Tencent", "Analytics"),
        Triple("beacon.qq.com", "Tencent", "Telemetry"),
        Triple("bugly.qq.com", "Tencent", "Telemetry"),
        Triple("report.qq.com", "Tencent", "Telemetry"),
        Triple("qq.com", "Tencent", "Social"),
        Triple("gtimg.cn", "Tencent", "CDN"),
        // ByteDance
        Triple("pangolin-sdk-toutiao.com", "ByteDance", "Advertising"),
        Triple("pangle.cn", "ByteDance", "Advertising"),
        Triple("ad.toutiao.com", "ByteDance", "Advertising"),
        Triple("mon.snssdk.com", "ByteDance", "Telemetry"),
        Triple("log.snssdk.com", "ByteDance", "Telemetry"),
        Triple("snssdk.com", "ByteDance", "Analytics"),
        Triple("data.bytedance.com", "ByteDance", "Analytics"),
        Triple("analytics.tiktok.com", "ByteDance", "Analytics"),
        Triple("ads-api.tiktok.com", "ByteDance", "Advertising"),
        Triple("tiktok.com", "ByteDance", "Social"),
        Triple("toutiao.com", "ByteDance", "Media"),
        // JD / Sina / Bilibili / NetEase / 360 / Xiaomi / Huawei / iQIYI
        Triple("adx.jd.com", "JD.com", "Advertising"),
        Triple("dsp-x.jd.com", "JD.com", "Advertising"),
        Triple("im-x.jd.com", "JD.com", "Advertising"),
        Triple("mars.jd.com", "JD.com", "Analytics"),
        Triple("jd.com", "JD.com", "E-Commerce"),
        Triple("sax.sina.com.cn", "Sina / Weibo", "Advertising"),
        Triple("saxs.sina.com.cn", "Sina / Weibo", "Advertising"),
        Triple("biz.weibo.com", "Sina / Weibo", "Advertising"),
        Triple("weibo.com", "Sina / Weibo", "Social"),
        Triple("cm.bilibili.com", "Bilibili", "Advertising"),
        Triple("bilibili.com", "Bilibili", "Media"),
        Triple("ad.163.com", "NetEase", "Advertising"),
        Triple("nex.163.com", "NetEase", "Advertising"),
        Triple("g.163.com", "NetEase", "Advertising"),
        Triple("apm.netease.com", "NetEase", "Telemetry"),
        Triple("ad.360.cn", "Qihoo 360", "Advertising"),
        Triple("e.360.cn", "Qihoo 360", "Advertising"),
        Triple("mediav.com", "Qihoo 360", "Advertising"),
        Triple("ad.xiaomi.com", "Xiaomi", "Advertising"),
        Triple("tracking.miui.com", "Xiaomi", "Telemetry"),
        Triple("ad.hicloud.com", "Huawei", "Advertising"),
        Triple("metrics.data.hicloud.com", "Huawei", "Telemetry"),
        Triple("logservice.hicloud.com", "Huawei", "Telemetry"),
        Triple("ad.iqiyi.com", "iQIYI", "Advertising"),
        Triple("cupid.iqiyi.com", "iQIYI", "Advertising"),
        // Major AdTech & Analytics Vendors
        Triple("criteo.com", "Criteo", "Advertising"),
        Triple("criteo.net", "Criteo", "Advertising"),
        Triple("taboola.com", "Taboola", "Advertising"),
        Triple("outbrain.com", "Outbrain", "Advertising"),
        Triple("adnxs.com", "Xandr (Microsoft)", "Advertising"),
        Triple("appnexus.com", "Xandr (Microsoft)", "Advertising"),
        Triple("pubmatic.com", "PubMatic", "Advertising"),
        Triple("rubiconproject.com", "Magnite", "Advertising"),
        Triple("openx.net", "OpenX", "Advertising"),
        Triple("casalemedia.com", "Index Exchange", "Advertising"),
        Triple("demdex.net", "Adobe", "Analytics"),
        Triple("omtrdc.net", "Adobe", "Analytics"),
        Triple("adobedtm.com", "Adobe", "Analytics"),
        Triple("bluekai.com", "Oracle", "Analytics"),
        Triple("krxd.net", "Salesforce", "Analytics"),
        Triple("hotjar.com", "Hotjar", "Analytics"),
        Triple("hotjar.io", "Hotjar", "Analytics"),
        Triple("mixpanel.com", "Mixpanel", "Analytics"),
        Triple("amplitude.com", "Amplitude", "Analytics"),
        Triple("segment.io", "Twilio Segment", "Analytics"),
        Triple("segment.com", "Twilio Segment", "Analytics"),
        Triple("fullstory.com", "FullStory", "Analytics"),
        Triple("scorecardresearch.com", "Comscore", "Analytics"),
        Triple("comscore.com", "Comscore", "Analytics"),
        Triple("quantserve.com", "Quantcast", "Analytics"),
        Triple("newrelic.com", "New Relic", "Telemetry"),
        Triple("nr-data.net", "New Relic", "Telemetry"),
        Triple("sentry.io", "Sentry", "Telemetry"),
        Triple("appsflyer.com", "AppsFlyer", "Analytics"),
        Triple("adjust.com", "Adjust", "Analytics"),
        Triple("branch.io", "Branch", "Analytics"),
        Triple("cloudflare.com", "Cloudflare", "CDN"),
        Triple("twitter.com", "X (Twitter)", "Social"),
        Triple("x.com", "X (Twitter)", "Social"),
        Triple("mc.yandex.ru", "Yandex", "Analytics"),
        Triple("an.yandex.ru", "Yandex", "Advertising"),
        Triple("sensorsdata.cn", "Sensors Data", "Analytics"),
        Triple("growingio.com", "GrowingIO", "Analytics"),
        Triple("talkingdata.com", "TalkingData", "Analytics"),
        Triple("miaozhen.com", "Miaozhen", "Analytics"),
        Triple("admaster.com.cn", "AdMaster", "Analytics"),
        Triple("ipinyou.com", "iPinYou", "Advertising"),
        Triple("51.la", "51.la", "Analytics"),
        Triple("getui.com", "GeTui", "Telemetry"),
        Triple("jpush.cn", "Aurora (JPush)", "Telemetry"),
        Triple("popads.net", "PopAds", "Advertising"),
        Triple("mgid.com", "MGID", "Advertising"),
        Triple("adsrvr.org", "The Trade Desk", "Advertising"),
        Triple("smartadserver.com", "Equativ", "Advertising"),
        Triple("adsafeprotected.com", "IAS", "Analytics"),
        Triple("moatads.com", "Oracle", "Analytics"),
        Triple("unity3d.com", "Unity", "Advertising"),
        Triple("applovin.com", "AppLovin", "Advertising"),
        Triple("ironsrc.com", "Unity ironSource", "Advertising"),
        Triple("vungle.com", "Liftoff", "Advertising"),
        Triple("inmobi.com", "InMobi", "Advertising"),
        Triple("doubleverify.com", "DoubleVerify", "Analytics")
    )

    private val LOOKUP_MAP: Map<String, CompanyInfo> = DOMAIN_COMPANIES.associate { (suffix, name, category) ->
        suffix to CompanyInfo(name, category)
    }

    fun lookupCompany(domain: String): CompanyInfo {
        val clean = domain.trim().trimEnd('.').lowercase()
        if (clean.isEmpty()) return UNKNOWN
        var candidate = clean
        while (true) {
            LOOKUP_MAP[candidate]?.let { return it }
            val dot = candidate.indexOf('.')
            if (dot < 0 || dot == candidate.lastIndex) break
            candidate = candidate.substring(dot + 1)
        }
        return UNKNOWN
    }
}
