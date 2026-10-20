#!/usr/bin/env bash
set -euo pipefail
java_bin=${JAVA_BIN:-java}
json_jar=${JSON_JAR:?Set JSON_JAR to org.json 20250517}
junit_jar=${JUNIT_JAR:?Set JUNIT_JAR to JUnit 4.13.2}
classes=${IMPORT_TEST_CLASSES:-work/stage-f/java-classes}
mkdir -p "$classes"
"$java_bin" -m jdk.compiler/com.sun.tools.javac.Main -source 17 -target 17 -Xlint:all,-options -cp "$json_jar:$junit_jar" -d "$classes" screenshare/android/platform/app/src/main/java/dev/flint/ImportStore.java screenshare/android/platform/app/src/main/java/dev/flint/ImportOwners.java screenshare/android/platform/app/src/test/java/dev/flint/ImportStoreTest.java screenshare/android/platform/app/src/test/java/dev/flint/ImportOwnersTest.java
"$java_bin" -Xmx32m -cp "$classes:$json_jar:$junit_jar" dev.flint.ImportStoreTest
"$java_bin" -Xmx32m -cp "$classes:$json_jar:$junit_jar" dev.flint.ImportOwnersTest
