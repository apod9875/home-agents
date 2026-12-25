import org.jetbrains.kotlin.gradle.dsl.JvmTarget

// Everything the Android app does apart from its screens. It needs no Android, so it is tested on any computer.
plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
}

kotlin {
    explicitApi()
    compilerOptions {
        jvmTarget = JvmTarget.JVM_17
        freeCompilerArgs.add("-Xjdk-release=17")
        allWarningsAsErrors = true
    }
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

dependencies {
    api(libs.coroutines)
    api(libs.serialization)
    implementation(libs.okhttp)
    implementation(libs.okhttp.coroutines)
    testImplementation(libs.junit)
    testRuntimeOnly(libs.junit.launcher)
}

tasks.test {
    useJUnitPlatform()
    // The tests start the real server program. Build it first: cargo build -p ha-server
    val name = if (System.getProperty("os.name").startsWith("Windows")) "ha-server.exe" else "ha-server"
    val server = rootDir.resolve("../../target/debug/$name")
    inputs.file(server)
    systemProperty("ha.server", server.path)
    testLogging { exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL }
}
