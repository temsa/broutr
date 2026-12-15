# Dependency checks

Standard GitHub-hosted Linux runners on this public repository run the read-only Checks workflow for pull requests, pushes to `main`, and weekly. Dependabot opens weekly Cargo, Gradle and Actions update PRs; no automatic merges. Neither job needs a signing key. Keep release signing separate from the build. Use a current, patched JDK 21 and Android SDK 35; do not reuse the original SDK builder image.

Keep `hmac` and `sha2` on the same `digest` generation. Dependabot groups their version updates. When either changes, run the fingerprint regression against the fixed HMAC-SHA256 vector: a format change would silently stop matching existing history.

Check the Android Gradle Plugin and Gradle wrapper together. After a toolchain change, verify that `android/app/build/reports/advisory-inventory.json` still lists the plugin under `build`, Robolectric under `test`, and no libraries under `runtime` for the Java-only APK. If you add runtime libraries, update the release inventory and notices too.

To reproduce with Python 3.11+, Rust, and the Android prerequisites:

```sh
cargo fmt --check && cargo test --locked
python3 scripts/check-advisories.py cargo
(cd android && ./gradlew --no-daemon :app:testDebugUnitTest :app:assembleRelease :app:advisoryInventory)
python3 scripts/check-advisories.py android
```

Only package coordinates and versions go to OSV. Matches in the lockfile, Gradle core, or Android release classpath fail the checks. Gradle plugin and test transitive matches are warnings for review: those libraries do not ship in the APK. Update the plugin or test library rather than forcing arbitrary transitive versions into the toolchain. This scan does not cover the runner OS, JDK, SDK tools or every upstream advisory. Check Gradle's [security advisories](https://github.com/gradle/gradle/security/advisories) separately when updating the wrapper. Keep the distribution checksum and generated wrapper files together.
