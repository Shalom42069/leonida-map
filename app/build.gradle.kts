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
        versionCode = 2
        versionName = "0.2.0-atlas-0.8.7"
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
            applicationIdSuffix = ".debug"
        }
        release {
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
    androidResources {
        // _headers/_redirects der Web-App sind harmlos; Standard-Ignore-Muster beibehalten
        ignoreAssetsPattern = "!.svn:!.git:!.ds_store:!*.scc:.*:!CVS:!thumbs.db:!picasa.ini:!*~"
    }
}

dependencies {
    implementation("androidx.activity:activity-ktx:1.9.3")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.webkit:webkit:1.12.1")
}
