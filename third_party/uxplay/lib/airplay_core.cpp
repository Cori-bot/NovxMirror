/*
 * airplay_core.cpp — implementation of the flat C ABI declared in
 * airplay_core.h (Plan B + NOVX v3 extensions).
 */
#define AIRPLAY_CORE_BUILDING
#include "airplay_core.h"

#include <string>
#include <vector>
#include <cctype>
#include <thread>
#include <mutex>
#include <cstring>

extern "C" int  airplay_run_blocking(int argc, char *argv[]);
extern "C" void airplay_request_shutdown(void);
extern "C" void airplay_clear_shutdown_request(void);
extern "C" void airplay_set_host_window(void *hwnd);
extern "C" void airplay_set_log_forward(airplay_log_cb fn, void *user);
extern "C" void airplay_set_library_mode(int on);

extern "C" void airplay_set_audio_offset_ms(int32_t offset_ms);
extern "C" int  airplay_start_recording_live(const char *mp4_path_utf8);
extern "C" int  airplay_stop_recording_live(void);
extern "C" int  airplay_is_recording_live(void);
extern "C" int  airplay_grab_frame_rgba_live(uint8_t **out_rgba, int *out_width, int *out_height);
extern "C" void airplay_free_buffer_live(void *ptr);

struct airplay_core {
    std::string       device_name;
    std::string       options;
    void             *hwnd = nullptr;
    int32_t           initial_audio_offset_ms = 0;

    airplay_log_cb    log_cb = nullptr;
    void             *log_user = nullptr;

    std::thread       worker;
    std::mutex        lifecycle;
    bool              running = false;

    std::vector<std::string> argv_store;
    std::vector<char *>      argv_ptrs;
};

static void split_args(const std::string &s, std::vector<std::string> &out) {
    size_t i = 0, n = s.size();
    while (i < n) {
        while (i < n && std::isspace((unsigned char) s[i])) i++;
        if (i >= n) break;
        std::string tok;
        if (s[i] == '"') {
            i++;
            while (i < n && s[i] != '"') tok.push_back(s[i++]);
            if (i < n) i++;
        } else {
            while (i < n && !std::isspace((unsigned char) s[i])) tok.push_back(s[i++]);
        }
        out.push_back(tok);
    }
}

extern "C" AIRPLAY_API airplay_core_t *airplay_core_create(void) {
    airplay_set_library_mode(1);
    return new (std::nothrow) airplay_core();
}

extern "C" AIRPLAY_API int airplay_core_set_window(airplay_core_t *c, void *hwnd) {
    if (!c) return -1;
    c->hwnd = hwnd;
    return 0;
}

extern "C" AIRPLAY_API int airplay_core_set_device_name(airplay_core_t *c, const char *utf8) {
    if (!c) return -1;
    c->device_name = (utf8 ? utf8 : "");
    return 0;
}

extern "C" AIRPLAY_API int airplay_core_set_options(airplay_core_t *c, const char *argv_tail) {
    if (!c) return -1;
    c->options = (argv_tail ? argv_tail : "");
    return 0;
}

extern "C" AIRPLAY_API void airplay_core_set_log_callback(airplay_core_t *c, airplay_log_cb cb, void *user) {
    if (!c) return;
    c->log_cb = cb;
    c->log_user = user;
}

extern "C" AIRPLAY_API int airplay_core_start(airplay_core_t *c) {
    if (!c) return -1;
    std::lock_guard<std::mutex> lk(c->lifecycle);
    if (c->running) return -2;

    c->argv_store.clear();
    c->argv_ptrs.clear();
    c->argv_store.push_back("uxplay-core");
    if (!c->device_name.empty()) {
        c->argv_store.push_back("-n");
        c->argv_store.push_back(c->device_name);
    }
    split_args(c->options, c->argv_store);

    c->argv_ptrs.reserve(c->argv_store.size() + 1);
    for (auto &s : c->argv_store) {
        c->argv_ptrs.push_back(const_cast<char *>(s.c_str()));
    }
    c->argv_ptrs.push_back(nullptr);

    airplay_set_host_window(c->hwnd);
    airplay_set_log_forward(c->log_cb, c->log_user);

    int argc = static_cast<int>(c->argv_ptrs.size() - 1);
    char **argv = c->argv_ptrs.data();
    airplay_clear_shutdown_request();
    airplay_set_audio_offset_ms(c->initial_audio_offset_ms);

    c->running = true;
    c->worker = std::thread([argc, argv]() {
        airplay_run_blocking(argc, argv);
    });
    return 0;
}

extern "C" AIRPLAY_API void airplay_core_stop(airplay_core_t *c) {
    if (!c) return;
    std::lock_guard<std::mutex> lk(c->lifecycle);
    if (!c->running) return;
    airplay_stop_recording_live();
    airplay_request_shutdown();
    if (c->worker.joinable()) {
        c->worker.join();
    }
    c->running = false;
    airplay_set_host_window(nullptr);
    airplay_set_log_forward(nullptr, nullptr);
}

extern "C" AIRPLAY_API void airplay_core_destroy(airplay_core_t *c) {
    if (!c) return;
    airplay_core_stop(c);
    delete c;
}

extern "C" AIRPLAY_API int airplay_core_set_audio_offset_ms(airplay_core_t *c, int32_t offset_ms) {
    if (!c) return -1;
    c->initial_audio_offset_ms = offset_ms;
    airplay_set_audio_offset_ms(offset_ms);
    return 0;
}

extern "C" AIRPLAY_API int airplay_core_start_recording(airplay_core_t *c, const char *mp4_path_utf8) {
    if (!c || !mp4_path_utf8) return -1;
    std::lock_guard<std::mutex> lk(c->lifecycle);
    if (!c->running) return -2;
    return airplay_start_recording_live(mp4_path_utf8);
}

extern "C" AIRPLAY_API int airplay_core_stop_recording(airplay_core_t *c) {
    if (!c) return -1;
    std::lock_guard<std::mutex> lk(c->lifecycle);
    if (!c->running) return -2;
    return airplay_stop_recording_live();
}

extern "C" AIRPLAY_API int airplay_core_is_recording(airplay_core_t *c) {
    if (!c) return 0;
    return airplay_is_recording_live();
}

extern "C" AIRPLAY_API int airplay_core_grab_frame_rgba(
    airplay_core_t *c,
    uint8_t **out_rgba,
    int *out_width,
    int *out_height) {
    if (!c) return -1;
    return airplay_grab_frame_rgba_live(out_rgba, out_width, out_height);
}

extern "C" AIRPLAY_API void airplay_core_free_buffer(void *ptr) {
    airplay_free_buffer_live(ptr);
}
