plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    api(project(":core-engine"))
    api(project(":core-data"))
    api(libs.kotlinx.coroutines.core)
    api(libs.okhttp)
    api(libs.bouncycastle.prov)
    api(libs.bouncycastle.pkix)
    api(libs.kwik)
    testImplementation(libs.junit)
}
