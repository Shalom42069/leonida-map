plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "de.marlon.leonidamap"
    compileSdk = 35

    defaultConfig {
        applicationId = "de.marlon.leonidamap"
        minSdk = 26
        targetSdk = 35
        // CI: fortlaufend über die Run-Nummer, damit jede gebaute APK ein Update der vorherigen ist.
        val run = System.getenv("GITHUB_RUN_NUMBER")?.toIntOrNull()
        versionCode = if (run != null) 100 + run else 1
        versionName = if (run != null) "0.4.$run" else "0.4.0-local"
        buildConfigField(
            "String",
            "UPDATE_MANIFEST_URL",
            "\"https://raw.githubusercontent.com/Shalom42069/leonida-map/apk/version.json\"",
        )
    }

    // fester Schlüssel, damit Updates über eine bestehende Installation funktionieren
    signingConfigs {
        create("leonida") {
            storeFile = file("leonida.jks")
            storePassword = "leonida"
            keyAlias = "leonida"
            keyPassword = "leonida"
        }
    }

    buildTypes {
        debug {
            signingConfig = signingConfigs.getByName("leonida")
            // Die Debug-App hat eine andere ID; Updates zeigen auf die Release-APK.
            buildConfigField("boolean", "UPDATES_ENABLED", "false")
            applicationIdSuffix = ".debug"
        }
        release {
            buildConfigField("boolean", "UPDATES_ENABLED", "true")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName("leonida")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        buildConfig = true
    }
    androidResources {
        // Bereits komprimierte Formate unkomprimiert ablegen: direkt aus der APK lesbar, kein Entpacken pro Kachel.
        noCompress += listOf("webp", "jpg", "jpeg", "png", "woff", "woff2")
    }
}

dependencies {
    implementation("androidx.activity:activity-ktx:1.9.3")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.webkit:webkit:1.12.1")
}
