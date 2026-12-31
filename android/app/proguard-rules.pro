# Keep kotlinx.serialization serializers
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.**
-keepclassmembers class kotlinx.serialization.json.** { *; }
-keep,includedescriptorclasses class com.adgod.**$$serializer { *; }
-keepclassmembers class com.adgod.** {
    *** Companion;
}
# BouncyCastle & Kwik
-dontwarn org.bouncycastle.**
-dontwarn tech.kwik.**
