plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Erle has one version, and Cargo.toml has it. Android wants a number that grows as well: 0.1.2 is 102.
val (major, minor, patch) = Regex("""(?m)^version = "(\d+)\.(\d+)\.(\d+)"""").find(file("../../../Cargo.toml").readText())!!.destructured

android {
    namespace = "no.michelli.erle"
    compileSdk = 35

    defaultConfig {
        applicationId = "no.michelli.erle"
        minSdk = 29          // recording Ogg/Opus
        targetSdk = 35
        versionCode = major.toInt() * 10000 + minor.toInt() * 100 + patch.toInt()
        versionName = "$major.$minor.$patch"
        // Whether it is the app that stands beside the real one: there a note opens on the page in Blood.
        buildConfigField("boolean", "BESIDE", "${project.hasProperty("beside")}")
    }
    // The key is not in the repository. Without it a release is built and not signed.
    val key = System.getenv("ERLE_KEYSTORE")
    if (key != null) signingConfigs.create("release") {
        storeFile = file(key)
        storePassword = System.getenv("ERLE_KEYSTORE_PASSWORD")
        keyAlias = "erle"
        keyPassword = System.getenv("ERLE_KEYSTORE_PASSWORD")
    }
    buildTypes {
        // With -Pbeside it is an app of its own, which stands beside the real one and shares nothing with it: to try on a phone in use.
        if (project.hasProperty("beside")) debug {
            applicationIdSuffix = ".beside"
            resValue("string", "app_name", "Erle Try")
            resValue("color", "app_ground", "#B4235A")
            // No number that the real one's releases are newer than: it is not replaced by one.
            versionNameSuffix = "-try${project.property("beside")}"
            ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        }
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release")
            // Every phone there is. The other kind is for the emulator.
            ndk { abiFilters += "arm64-v8a" }
        }
    }
    // Whether it is a debug build: only those take updates signed with the test key.
    buildFeatures { buildConfig = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }

    // Unpacked on the phone, so that the helper in it can be started. See native.sh.
    packaging { jniLibs { useLegacyPackaging = true } }

    testOptions {
        unitTests.isReturnDefaultValues = true
        // A test that is skipped is said to be.
        unitTests.all { it.testLogging { events("failed", "skipped") } }
    }
    // The cases that the other apps are tried on as well.
    sourceSets["test"].resources.srcDir("../../../crates/core/tests/cases")
    // The page in Blood, if it was built: see the task below.
    sourceSets["main"].assets.srcDir(layout.buildDirectory.dir("page"))
}

// The page written in Blood is built by apps/blood/web/build.sh, which Gradle does not run: it needs Blood.
// What it made is copied into the app. Without it the app is built all the same, and opens the page in Kotlin.
val page = tasks.register<Copy>("page") {
    from("../../blood/web/out") { include("index.html") }
    into(layout.buildDirectory.dir("page/page"))
}
tasks.named("preBuild") { dependsOn(page) }

// No networking library. A POST of some bytes with one header is what
// HttpURLConnection has always done, and a dependency here would be a
// dependency in a thing that records your voice.
dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.appcompat:appcompat:1.7.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
