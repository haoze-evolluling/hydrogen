buildscript {
    repositories {
        maven { url = uri("https://repo1.maven.org/maven2") }
    }
    dependencies {
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.20")
    }
}

plugins {
    id("com.android.application") version "9.1.1" apply false
}
