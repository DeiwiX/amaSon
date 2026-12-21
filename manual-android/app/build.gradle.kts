plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "com.grupo1.manualamason"
    // Android 17 (API 37.1): la última versión estable del SDK instalado.
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "com.grupo1.manualamason"
        // Android 8.0: cubre prácticamente todos los móviles en uso.
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1"
    }

    // Solo se empaquetan los idiomas del manual.
    androidResources {
        localeFilters += listOf("es", "en")
    }

    buildTypes {
        release {
            // R8: reduce y optimiza el código y quita los recursos que no se usan.
            optimization {
                enable = true
            }
            // [PROVISIONAL] Firmado con la clave de depuración: vale para que el grupo lo pruebe,
            // no para publicarlo en Google Play (haría falta una clave propia).
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    buildFeatures {
        viewBinding = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(libs.activity)
    implementation(libs.appcompat)
    implementation(libs.material)
    implementation(libs.recyclerview)
}
