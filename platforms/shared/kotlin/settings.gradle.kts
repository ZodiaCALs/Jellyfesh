// The Kotlin reference ports and the JVM contract tests (docs/ffi.md).
// Run: gradle -p platforms/shared/kotlin test   (after `cargo xtask bindings --lang kotlin`)

pluginManagement {
    repositories {
        gradlePluginPortal()
        // Google's mirror of Maven Central first: Maven Central answers GitHub's runners with HTTP
        // 429 (Too Many Requests) at times, failing CI and release builds; the mirror serves the
        // same files (same checksums). Maven Central stays as the fallback for anything newer.
        maven("https://maven-central.storage-download.googleapis.com/maven2/") { name = "MavenCentralMirror" }
        mavenCentral()
    }
}

dependencyResolutionManagement {
    repositories {
        // Google's mirror of Maven Central first: Maven Central answers GitHub's runners with HTTP
        // 429 (Too Many Requests) at times, failing CI and release builds; the mirror serves the
        // same files (same checksums). Maven Central stays as the fallback for anything newer.
        maven("https://maven-central.storage-download.googleapis.com/maven2/") { name = "MavenCentralMirror" }
        mavenCentral()
    }
}

rootProject.name = "jellyfesh-shared-kotlin"
