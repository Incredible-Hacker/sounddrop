#include <aaudio/AAudio.h>
#include <android/log.h>
#include <jni.h>

#include <atomic>
#include <cstdint>
#include <cstring>
#include <vector>

#define LOG_TAG "SoundDropAAudio"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGW(...) __android_log_print(ANDROID_LOG_WARN, LOG_TAG, __VA_ARGS__)

namespace {

// Lock-free single-producer / single-consumer ring buffer for PCM i16 samples.
class SpscRingBuffer {
public:
    explicit SpscRingBuffer(size_t capacity_samples)
        : buf_(capacity_samples, 0), cap_(capacity_samples) {}

    size_t write(const int16_t* data, size_t count) {
        size_t head = head_.load(std::memory_order_relaxed);
        size_t tail = tail_.load(std::memory_order_acquire);
        size_t avail = cap_ - (head - tail);
        size_t to_write = count < avail ? count : avail;
        for (size_t i = 0; i < to_write; ++i) {
            buf_[(head + i) % cap_] = data[i];
        }
        head_.store(head + to_write, std::memory_order_release);
        return to_write;
    }

    size_t read(int16_t* out, size_t count) {
        size_t tail = tail_.load(std::memory_order_relaxed);
        size_t head = head_.load(std::memory_order_acquire);
        size_t avail = head - tail;
        size_t to_read = count < avail ? count : avail;
        for (size_t i = 0; i < to_read; ++i) {
            out[i] = buf_[(tail + i) % cap_];
        }
        tail_.store(tail + to_read, std::memory_order_release);
        return to_read;
    }

    void clear() {
        tail_.store(head_.load(std::memory_order_acquire), std::memory_order_release);
    }

private:
    std::vector<int16_t> buf_;
    size_t cap_;
    std::atomic<size_t> head_{0};
    std::atomic<size_t> tail_{0};
};

struct AAudioEngine {
    AAudioStream* out_stream = nullptr;
    AAudioStream* in_stream = nullptr;
    SpscRingBuffer playback_ring{48000 * 2}; // 1 second stereo @ 48kHz
    SpscRingBuffer mic_ring{48000 * 2};
    std::atomic<bool> running{false};
};

aaudio_data_callback_result_t playback_callback(
    AAudioStream* /*stream*/,
    void* user_data,
    void* audio_data,
    int32_t num_frames) {
    auto* engine = static_cast<AAudioEngine*>(user_data);
    auto* out = static_cast<int16_t*>(audio_data);
    const size_t needed = static_cast<size_t>(num_frames) * 2;
    const size_t got = engine->playback_ring.read(out, needed);
    if (got < needed) {
        std::memset(out + got, 0, (needed - got) * sizeof(int16_t));
    }
    return AAUDIO_CALLBACK_RESULT_CONTINUE;
}

aaudio_data_callback_result_t capture_callback(
    AAudioStream* /*stream*/,
    void* user_data,
    void* audio_data,
    int32_t num_frames) {
    auto* engine = static_cast<AAudioEngine*>(user_data);
    const auto* in = static_cast<const int16_t*>(audio_data);
    engine->mic_ring.write(in, static_cast<size_t>(num_frames) * 2);
    return AAUDIO_CALLBACK_RESULT_CONTINUE;
}

AAudioStream* open_output_stream(AAudioEngine* engine, int32_t sample_rate, bool exclusive) {
    AAudioStreamBuilder* builder = nullptr;
    if (AAudio_createStreamBuilder(&builder) != AAUDIO_OK || !builder) {
        return nullptr;
    }
    AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_OUTPUT);
    AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_I16);
    AAudioStreamBuilder_setChannelCount(builder, 2);
    AAudioStreamBuilder_setSampleRate(builder, sample_rate);
    AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
    AAudioStreamBuilder_setSharingMode(
        builder, exclusive ? AAUDIO_SHARING_MODE_EXCLUSIVE : AAUDIO_SHARING_MODE_SHARED);
#if __ANDROID_API__ >= 28
    AAudioStreamBuilder_setUsage(builder, AAUDIO_USAGE_MEDIA);
#endif
    AAudioStreamBuilder_setDataCallback(builder, playback_callback, engine);

    AAudioStream* stream = nullptr;
    aaudio_result_t res = AAudioStreamBuilder_openStream(builder, &stream);
    AAudioStreamBuilder_delete(builder);
    if (res != AAUDIO_OK) {
        LOGW("Failed to open AAudio output (exclusive=%d): %d", exclusive, res);
        return nullptr;
    }
    return stream;
}

AAudioStream* open_input_stream(AAudioEngine* engine, int32_t sample_rate) {
    AAudioStreamBuilder* builder = nullptr;
    if (AAudio_createStreamBuilder(&builder) != AAUDIO_OK || !builder) {
        return nullptr;
    }
    AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_INPUT);
    AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_I16);
    AAudioStreamBuilder_setChannelCount(builder, 2);
    AAudioStreamBuilder_setSampleRate(builder, sample_rate);
    AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
#if __ANDROID_API__ >= 28
    AAudioStreamBuilder_setInputPreset(builder, AAUDIO_INPUT_PRESET_VOICE_COMMUNICATION);
#endif
    AAudioStreamBuilder_setDataCallback(builder, capture_callback, engine);

    AAudioStream* stream = nullptr;
    aaudio_result_t res = AAudioStreamBuilder_openStream(builder, &stream);
    AAudioStreamBuilder_delete(builder);
    if (res != AAUDIO_OK) {
        LOGW("Failed to open AAudio input: %d", res);
        return nullptr;
    }
    return stream;
}

} // namespace

extern "C" {

JNIEXPORT jlong JNICALL
Java_com_sounddrop_app_nativebridge_NativeAudio_nativeCreate(JNIEnv*, jclass) {
    return reinterpret_cast<jlong>(new AAudioEngine());
}

JNIEXPORT jint JNICALL
Java_com_sounddrop_app_nativebridge_NativeAudio_nativeStartPlayback(
    JNIEnv*, jclass, jlong handle, jint sample_rate, jboolean prefer_exclusive) {
    if (!handle) return -1;
    auto* engine = reinterpret_cast<AAudioEngine*>(handle);
    if (engine->out_stream) {
        AAudioStream_requestStop(engine->out_stream);
        AAudioStream_close(engine->out_stream);
        engine->out_stream = nullptr;
    }
    engine->playback_ring.clear();
    if (prefer_exclusive) {
        engine->out_stream = open_output_stream(engine, sample_rate, true);
    }
    if (!engine->out_stream) {
        engine->out_stream = open_output_stream(engine, sample_rate, false);
    }
    if (!engine->out_stream) return -1;
    aaudio_result_t res = AAudioStream_requestStart(engine->out_stream);
    if (res == AAUDIO_OK) {
        engine->running.store(true);
        LOGI("AAudio playback started at %d Hz", sample_rate);
        return 0;
    }
    return res;
}

JNIEXPORT jint JNICALL
Java_com_sounddrop_app_nativebridge_NativeAudio_nativeStartMic(
    JNIEnv*, jclass, jlong handle, jint sample_rate) {
    if (!handle) return -1;
    auto* engine = reinterpret_cast<AAudioEngine*>(handle);
    if (engine->in_stream) {
        AAudioStream_requestStop(engine->in_stream);
        AAudioStream_close(engine->in_stream);
        engine->in_stream = nullptr;
    }
    engine->mic_ring.clear();
    engine->in_stream = open_input_stream(engine, sample_rate);
    if (!engine->in_stream) return -1;
    return AAudioStream_requestStart(engine->in_stream);
}

JNIEXPORT jint JNICALL
Java_com_sounddrop_app_nativebridge_NativeAudio_nativeWritePlayback(
    JNIEnv* env, jclass, jlong handle, jobject buffer, jint num_bytes) {
    if (!handle || !buffer || num_bytes <= 0) return 0;
    auto* engine = reinterpret_cast<AAudioEngine*>(handle);
    auto* ptr = static_cast<const int16_t*>(env->GetDirectBufferAddress(buffer));
    if (!ptr) return 0;
    size_t written = engine->playback_ring.write(ptr, static_cast<size_t>(num_bytes) / 2);
    return static_cast<jint>(written * 2);
}

JNIEXPORT jint JNICALL
Java_com_sounddrop_app_nativebridge_NativeAudio_nativeReadMic(
    JNIEnv* env, jclass, jlong handle, jobject buffer, jint max_bytes) {
    if (!handle || !buffer || max_bytes <= 0) return 0;
    auto* engine = reinterpret_cast<AAudioEngine*>(handle);
    auto* ptr = static_cast<int16_t*>(env->GetDirectBufferAddress(buffer));
    if (!ptr) return 0;
    size_t read = engine->mic_ring.read(ptr, static_cast<size_t>(max_bytes) / 2);
    return static_cast<jint>(read * 2);
}

JNIEXPORT void JNICALL
Java_com_sounddrop_app_nativebridge_NativeAudio_nativeStop(JNIEnv*, jclass, jlong handle) {
    if (!handle) return;
    auto* engine = reinterpret_cast<AAudioEngine*>(handle);
    engine->running.store(false);
    if (engine->out_stream) {
        AAudioStream_requestStop(engine->out_stream);
        AAudioStream_close(engine->out_stream);
        engine->out_stream = nullptr;
    }
    if (engine->in_stream) {
        AAudioStream_requestStop(engine->in_stream);
        AAudioStream_close(engine->in_stream);
        engine->in_stream = nullptr;
    }
}

JNIEXPORT void JNICALL
Java_com_sounddrop_app_nativebridge_NativeAudio_nativeDestroy(JNIEnv*, jclass, jlong handle) {
    if (!handle) return;
    Java_com_sounddrop_app_nativebridge_NativeAudio_nativeStop(nullptr, nullptr, handle);
    delete reinterpret_cast<AAudioEngine*>(handle);
}

} // extern "C"
