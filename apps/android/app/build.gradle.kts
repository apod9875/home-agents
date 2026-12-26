// The Android app's screens. Everything else is in :core, which needs no Android.
// AGP 9 compiles Kotlin itself, so the kotlin-android plugin is gone; the Compose
// compiler plugin stays, and it aligns the built-in Kotlin to our version.
plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
}

android {
    namespace = "io.github.apod9875.homeagents"
    // Compose 1.13 (from the BOM) needs the 37.1 minor platform to compile against.
    compileSdk = 37
    compileSdkMinor = 1

    defaultConfig {
        applicationId = "io.github.apod9875.homeagents"
        minSdk = 28
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    // Lint findings are read from CI and fixed, but they never block the build here.
    lint {
        abortOnError = false
    }
}

dependencies {
    implementation(project(":core"))
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui.tooling.preview)
    debugImplementation(libs.compose.ui.tooling)
    implementation(libs.activity.compose)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.lifecycle.runtime.compose)

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test.junit4)
    androidTestImplementation(libs.androidx.test.ext.junit)
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.junit4)
    debugImplementation(libs.compose.ui.test.manifest)
}
