import java.util.Properties
import javax.inject.Inject
import org.gradle.process.ExecOperations
import org.gradle.work.DisableCachingByDefault

plugins {
    id("com.android.application")
}

// ---- Release signing (mirrors DITING) -------------------------------------
val keystorePropertiesFile: File = rootProject.file("Hydrogen-keystore/key.properties")
val keystoreProperties = Properties().apply {
    if (keystorePropertiesFile.exists()) {
        keystorePropertiesFile.inputStream().use { load(it) }
    }
}

val releaseStoreFilePath: String? = keystoreProperties.getProperty("storeFile")
    ?: System.getenv("HYDROGEN_KEYSTORE_FILE")
val releaseStorePassword: String? = keystoreProperties.getProperty("storePassword")
    ?: System.getenv("HYDROGEN_KEYSTORE_PASSWORD")
val releaseKeyAlias: String? = keystoreProperties.getProperty("keyAlias")
    ?: System.getenv("HYDROGEN_KEY_ALIAS")
val releaseKeyPassword: String? = keystoreProperties.getProperty("keyPassword")
    ?: System.getenv("HYDROGEN_KEY_PASSWORD")

val releaseKeystoreFile: File? = releaseStoreFilePath?.let { path ->
    val fromPropDir = File(keystorePropertiesFile.parentFile, path)
    val fromAndroidRoot = rootProject.file(path)
    val fromAppDir = file(path)
    when {
        fromPropDir.exists() -> fromPropDir
        fromAndroidRoot.exists() -> fromAndroidRoot
        fromAppDir.exists() -> fromAppDir
        else -> null
    }
}

val hasReleaseSigning: Boolean = releaseKeystoreFile != null &&
    releaseKeystoreFile.exists() &&
    !releaseStorePassword.isNullOrBlank() &&
    !releaseKeyAlias.isNullOrBlank()

val signDebugWithRelease: Boolean =
    project.findProperty("signDebugWithRelease")?.toString()?.let {
        it.isBlank() || it == "true" || it == "1"
    } ?: true

// ---- ABIs ----------------------------------------------------------------
// Release ships to TV boxes only, so it compiles ARM (64-bit and 32-bit) by
// default; debug keeps every ABI so the x86_64 emulator can run device tests.
// Override with -PabiFilters=arm64-v8a,x86_64, or -PabiFilters=all to build
// every supported ABI.
val releaseDefaultAbis: List<String> = listOf("arm64-v8a", "armeabi-v7a")
val allAbis = releaseDefaultAbis + listOf("x86", "x86_64")
val hydrogenNdkVersion = "28.2.13676358"
val requestedAbis = providers.gradleProperty("abiFilters").orNull?.let { value ->
    if (value.isBlank() || value.trim().equals("all", ignoreCase = true)) {
        allAbis
    } else {
        value.split(',', ' ', ';').map(String::trim).filter(String::isNotEmpty).distinct()
            .takeIf { it.isNotEmpty() }
    }
}
val debugAbis = requestedAbis ?: allAbis
val releaseAbis = requestedAbis ?: releaseDefaultAbis

// ---- Version (single source of truth: android/gradle.properties) ----------
// versionCode is derived from versionName as major*10000 + minor*100 + patch,
// e.g. 0.3.0 -> 300, so bumping versionName is enough to bump the code.
val hydrogenVersionName: String =
    providers.gradleProperty("hydrogen.versionName").get().trim()
val hydrogenVersionCode: Int = run {
    val parts = hydrogenVersionName.split('.')
    require(parts.size == 3 && parts.all { it.isNotEmpty() && it.all(Char::isDigit) }) {
        "hydrogen.versionName must look like MAJOR.MINOR.PATCH, got '$hydrogenVersionName'"
    }
    val (major, minor, patch) = parts.map(String::toInt)
    require(major in 0..2100 && minor in 0..99 && patch in 0..99) {
        "hydrogen.versionName out of range (major<=2100, minor<=99, patch<=99): '$hydrogenVersionName'"
    }
    major * 10000 + minor * 100 + patch
}

android {
    namespace = "com.hydrogen.launcher"
    compileSdk = 37
    ndkVersion = hydrogenNdkVersion

    defaultConfig {
        applicationId = "com.hydrogen.launcher"
        minSdk = 24
        targetSdk = 36
        versionCode = hydrogenVersionCode
        versionName = hydrogenVersionName
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = releaseKeystoreFile
                storePassword = releaseStorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword ?: releaseStorePassword
                enableV1Signing = false
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        debug {
            if (signDebugWithRelease) {
                signingConfigs.findByName("release")?.let { signingConfig = it }
            }
            ndk.abiFilters += debugAbis
        }
        release {
            signingConfig = if (hasReleaseSigning) {
                signingConfigs.getByName("release")
            } else {
                null
            }
            ndk.abiFilters += releaseAbis
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        buildConfig = true
    }

    packaging {
        // Store native libraries deflated in the APK to cut download size;
        // Android extracts them on install.
        jniLibs {
            useLegacyPackaging = true
        }
        resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
}

@DisableCachingByDefault(because = "Cargo maintains the incremental build artifacts")
abstract class BuildRust @Inject constructor(
    private val exec: ExecOperations,
    private val files: FileSystemOperations,
) : DefaultTask() {
    @get:Internal abstract val workspace: DirectoryProperty
    @get:Internal abstract val ndk: DirectoryProperty
    @get:LocalState abstract val cargoTarget: DirectoryProperty
    @get:OutputDirectory abstract val libraries: DirectoryProperty
    @get:Input abstract val ndkVersion: Property<String>
    @get:Input abstract val platform: Property<Int>
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val release: Property<Boolean>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @TaskAction
    fun build() {
        val output = libraries.get().asFile
        files.delete { delete(output) }
        exec.exec {
            workingDir(workspace.get().asFile)
            environment("ANDROID_NDK_HOME", ndk.get().asFile.absolutePath)
            environment("CARGO_TARGET_DIR", cargoTarget.get().asFile.absolutePath)
            commandLine("cargo", "ndk", "--platform", platform.get().toString())
            abis.get().forEach { args("-t", it) }
            args("-o", output.absolutePath, "build", "--locked")
            if (release.get()) args("--release")
        }
    }
}

val rustWorkspace = rootProject.layout.projectDirectory.dir("native")
androidComponents {
    onVariants { variant ->
        val capitalized = variant.name.replaceFirstChar { it.uppercase() }
        val isRelease = variant.buildType == "release"
        val selectedAbis = if (isRelease) releaseAbis else debugAbis
        val buildRust = tasks.register<BuildRust>("buildRust$capitalized") {
            workspace.set(rustWorkspace)
            ndk.set(sdkComponents.ndkDirectory)
            ndkVersion.set(hydrogenNdkVersion)
            platform.set(variant.minSdk.apiLevel)
            abis.set(selectedAbis)
            release.set(isRelease)
            cargoTarget.set(layout.buildDirectory.dir("rust/${variant.name}/target"))
            libraries.set(layout.buildDirectory.dir("rust/${variant.name}/jniLibs"))
            sources.from(rustWorkspace.files("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"))
            sources.from(rustWorkspace.dir("src").asFileTree)
        }
        variant.sources.jniLibs!!.addGeneratedSourceDirectory(buildRust, BuildRust::libraries)

        if (isRelease && !hasReleaseSigning) {
            tasks.matching { it.name == "pre${capitalized}Build" }.configureEach {
                doFirst {
                    throw GradleException(
                        "Release signing is not configured: create " +
                            "android/Hydrogen-keystore/key.properties with storeFile/storePassword/" +
                            "keyAlias/keyPassword, or set the HYDROGEN_KEYSTORE_FILE / " +
                            "HYDROGEN_KEYSTORE_PASSWORD / HYDROGEN_KEY_ALIAS / " +
                            "HYDROGEN_KEY_PASSWORD environment variables."
                    )
                }
            }
        }
    }
}

// Copy each assembled APK to outputs/apk/versioned/<type>/Hydrogen-<type>-v<version>.apk
listOf("debug", "release").forEach { buildType ->
    val capitalized = buildType.replaceFirstChar { it.uppercase() }
    val copyTask = tasks.register<Copy>("copy${capitalized}ApkWithVersion") {
        from(layout.buildDirectory.dir("outputs/apk/$buildType")) {
            include("app-$buildType.apk")
        }
        rename { "Hydrogen-$buildType-v$hydrogenVersionName.apk" }
        into(layout.buildDirectory.dir("outputs/apk/versioned/$buildType"))
    }
    tasks.configureEach {
        if (name == "assemble$capitalized") {
            finalizedBy(copyTask)
        }
    }
}

dependencies {
    implementation("androidx.activity:activity:1.13.0") {
        // NavigationEvent uses these annotations as binary metadata for Compose consumers.
        exclude(group = "androidx.compose.runtime", module = "runtime-annotation")
    }
    implementation("androidx.core:core-ktx:1.19.0")
    implementation("androidx.customview:customview:1.0.0")
    implementation("androidx.lifecycle:lifecycle-runtime:2.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    androidTestImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test:core:1.7.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}
