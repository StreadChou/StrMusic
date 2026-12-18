#!/usr/bin/env bash
set -euo pipefail
umask 077

if [[ ${1:-} == --verify-only ]]; then
  input=${2:?Expected a signed APK}
  output=''
else
  input=${1:?Expected an unsigned APK}
  output=${2:?Expected the output APK path}
fi
version=${3:?Expected the base release version}
tools=${ANDROID_BUILD_TOOLS_DIR:?Set ANDROID_BUILD_TOOLS_DIR to the SDK build-tools directory}
# Public SHA-256 of the release certificate. A different signer cannot update existing installs.
expected_cert=8b8d86889eaa5638fbf6ce6512aba21136495025b617343496da29249512a389

if [[ ! "$version" =~ ^(0|[1-9][0-9]{0,3})\.(0|[1-9][0-9]{0,2})\.(0|[1-9][0-9]{0,2})$ ]]; then
  echo 'Release version is outside the Android versionCode range.' >&2
  exit 1
fi
code=$((BASH_REMATCH[1] * 1000000 + BASH_REMATCH[2] * 1000 + BASH_REMATCH[3]))
if ((code < 1 || code > 2100000000)); then
  echo 'Invalid Android versionCode.' >&2
  exit 1
fi

badging=$("$tools/aapt2" dump badging "$input")
if [[ "$badging" != "package: name='com.stread.strmusic' versionCode='$code' versionName='$version'"* ]]; then
  echo "Expected com.stread.strmusic $version (versionCode $code)." >&2
  exit 1
fi

signed="$input"
if [[ -n "$output" ]]; then
  work=$(mktemp -d "$(dirname "$output")/.signing.XXXXXXXX")
  trap 'rm -rf "$work"' EXIT
  if [[ ${GITHUB_ACTIONS:-} == true ]]; then
    store="$work/release.p12"
    printf '%s' "${ANDROID_KEYSTORE_BASE64:?Missing keystore}" | base64 --decode > "$store"
    unset ANDROID_KEYSTORE_BASE64
    pass=env:ANDROID_KEYSTORE_PASSWORD
  else
    store="$HOME/.config/strmusic/android-signing/strmusic.p12"
    pass="file:$HOME/.config/strmusic/android-signing/password"
  fi

  signed="$work/signed.apk"
  "$tools/apksigner" sign --ks "$store" --ks-key-alias strmusic --ks-pass "$pass" \
    --v4-signing-enabled false --out "$signed" "$input"
fi

report=$("$tools/apksigner" verify --verbose --print-certs "$signed")
actual_cert=$(awk '/^Signer #[0-9]+ certificate SHA-256 digest:/ { print $NF }' <<< "$report")
if [[ "$actual_cert" != "$expected_cert" ]]; then
  echo 'APK signing certificate does not match the StrMusic release certificate.' >&2
  exit 1
fi
if [[ -n "$output" ]]; then
  mv "$signed" "$output"
fi
echo "Verified StrMusic $version (versionCode $code), certificate SHA-256 $actual_cert"
