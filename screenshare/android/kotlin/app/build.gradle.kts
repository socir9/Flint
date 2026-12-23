plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}
if (file("google-services.json").exists()) {
    apply(plugin = "com.google.gms.google-services")
}
// Opt-in only: `-PflintLocalStack=true` points a debug build at the emulator-visible
// local compose stack (10.0.2.2). Release keeps the production origins.
val localStack = providers.gradleProperty("flintLocalStack").orNull == "true"
val localApi = providers.gradleProperty("flintLocalApi").orNull ?: "http://10.0.2.2:8000/api/v1/"
val localMedia = providers.gradleProperty("flintLocalMedia").orNull ?: "ws://10.0.2.2:7880"
val localStorage = providers.gradleProperty("flintLocalStorage").orNull ?: "http://10.0.2.2:9000"
val sharedUpdater by tasks.registering(Sync::class) {
    from("../../platform/app/src/main/java") { include("dev/flint/AndroidUpdater.java") }
    into(layout.buildDirectory.dir("generated/updater"))
}
android {
    namespace = "dev.flint"
    compileSdk = 35
    buildToolsVersion = "35.0.0"
    defaultConfig {
        applicationId = "dev.flint"
        minSdk = 28
        targetSdk = 35
        versionCode = providers.gradleProperty("flintVersionCode").orNull?.toInt() ?: 20250
        versionName = providers.gradleProperty("flintVersionName").orNull ?: "0.2.50"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        manifestPlaceholders["usesCleartextTraffic"] = "false"
    }
    buildTypes {
        debug {
            applicationIdSuffix = ".kotlin"
            if (localStack) {
                buildConfigField("String", "API_BASE_URL", "\"$localApi\"")
                buildConfigField("String", "MEDIA_ORIGIN", "\"$localMedia\"")
                buildConfigField("String", "STORAGE_ORIGIN", "\"$localStorage\"")
                manifestPlaceholders["usesCleartextTraffic"] = "true"
            } else {
                buildConfigField("String", "API_BASE_URL", "\"https://ghostdrive.zapto.org/api/v1/\"")
                buildConfigField("String", "MEDIA_ORIGIN", "\"wss://ghostdrive.zapto.org:9447\"")
                buildConfigField("String", "STORAGE_ORIGIN", "\"https://ghostdrive.zapto.org:9443\"")
            }
        }
        release {
            buildConfigField("String", "API_BASE_URL", "\"https://ghostdrive.zapto.org/api/v1/\"")
            buildConfigField("String", "MEDIA_ORIGIN", "\"wss://ghostdrive.zapto.org:9447\"")
            buildConfigField("String", "STORAGE_ORIGIN", "\"https://ghostdrive.zapto.org:9443\"")
        }
    }
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64")
        }
    }
    buildFeatures { compose = true; buildConfig = true }
    lint { disable += "NullSafeMutableLiveData" }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets["main"].res.srcDir("../../platform/app/src/main/res")
    sourceSets["main"].java.srcDir(layout.buildDirectory.dir("generated/updater"))
}
tasks.named("preBuild") { dependsOn(sharedUpdater) }
val sharedRtc by tasks.registering(Sync::class) {
    from("../../platform/app/src/main/java") {
        include("**/*.kt")
        exclude("**/CallSession.kt")
    }
    into(layout.buildDirectory.dir("generated/rtc"))
}
kotlin {
    jvmToolchain(17)
    sourceSets["main"].kotlin.srcDir(sharedRtc)
}
dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.08.01"))
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.fragment:fragment:1.5.4")
    implementation("androidx.core:core:1.13.1")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core")
    implementation("androidx.lifecycle:lifecycle-viewmodel-ktx:2.9.2")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.2")
    implementation("io.livekit:livekit-android:2.29.0")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("com.google.firebase:firebase-messaging:25.1.3")
    androidTestImplementation(platform("androidx.compose:compose-bom:2025.08.01"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.7.0")
    androidTestImplementation("com.squareup.okhttp3:mockwebserver:4.12.0")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20250517")
    testImplementation("com.squareup.okhttp3:mockwebserver:4.12.0")
}
