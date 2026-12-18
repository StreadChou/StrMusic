use super::stream::{MediaStream, RequestedRange};
use jni::{
    JNIEnv,
    objects::{JByteArray, JObject},
    sys::{jint, jlong},
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicI64, Ordering},
};

// Only the app's current decoder can read. Stale callbacks never see a new track.
static ACTIVE: Mutex<Option<(i64, Arc<MediaStream>)>> = Mutex::new(None);
static NEXT_ID: AtomicI64 = AtomicI64::new(1);

pub(super) fn attach(stream: Arc<MediaStream>) -> i64 {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let mut active = ACTIVE.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some((_, previous)) = active.replace((id, stream)) {
        previous.close();
    }
    id
}

pub(super) fn close(id: i64) {
    if let Ok(mut active) = ACTIVE.lock()
        && active.as_ref().is_some_and(|(current, _)| *current == id)
        && let Some((_, stream)) = active.take()
    {
        stream.close();
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_stread_strmusic_AudioStream_nativeClose(
    _env: JNIEnv,
    _this: JObject,
    id: jlong,
) {
    close(id);
}

// MediaDataSource.readAt runs on Android's media thread. The JNI call blocks
// only that reader, and close() cancels any pending network read before release.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_stread_strmusic_AudioStream_nativeRead(
    env: JNIEnv,
    _this: JObject,
    id: jlong,
    position: jlong,
    buffer: JByteArray,
    offset: jint,
    count: jint,
) -> jint {
    let Ok(len) = env.get_array_length(&buffer) else {
        return -2;
    };
    if position < 0 || offset < 0 || count <= 0 || offset > len || count > len - offset {
        return -2;
    }
    let stream = ACTIVE.lock().ok().and_then(|active| {
        active
            .as_ref()
            .filter(|(current, _)| *current == id)
            .map(|(_, stream)| stream.clone())
    });
    let Some(stream) = stream else {
        return -2;
    };
    let result = tauri::async_runtime::block_on(
        stream.read(RequestedRange::at(position as u64), count as usize),
    );
    let Ok(part) = result else {
        return -2;
    };
    if part.bytes.is_empty() {
        return -1;
    }
    let bytes: Vec<i8> = part.bytes.into_iter().map(|byte| byte as i8).collect();
    if env.set_byte_array_region(&buffer, offset, &bytes).is_err() {
        return -2;
    }
    bytes.len() as jint
}
