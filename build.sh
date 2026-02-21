#!/bin/bash
set -e

APP_NAME="SEO Blog Generator"
BUNDLE_DIR="src-tauri/target/release/bundle/macos"
ZIP_NAME="${APP_NAME}.zip"

echo "==> 이전 빌드 정리..."
rm -rf src-tauri/target/release/bundle

echo "==> 빌드 시작..."
cargo tauri build

echo "==> ZIP 생성 중..."
cd "$BUNDLE_DIR"
rm -f "$ZIP_NAME"
zip -r "$ZIP_NAME" "${APP_NAME}.app"

echo "==> 완료: ${BUNDLE_DIR}/${ZIP_NAME}"
open -R "${ZIP_NAME}"
