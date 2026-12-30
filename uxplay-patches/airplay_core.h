/*
 * airplay_core.h — flat C ABI for embedding the UxPlay AirPlay engine
 * in-process (Plan B + NOVX v3 extensions).
 * Built into uxplay-core.dll / uxplay-core.dylib and consumed by Rust via
 * dynamic loading. Only POD + opaque pointers cross this boundary.
 */
#ifndef AIRPLAY_CORE_H
#define AIRPLAY_CORE_H

#include <stdint.h>

#ifdef _WIN32
#  ifdef AIRPLAY_CORE_BUILDING
#    define AIRPLAY_API __declspec(dllexport)
#  else
#    define AIRPLAY_API __declspec(dllimport)
#  endif
#else
#  define AIRPLAY_API __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct airplay_core airplay_core_t;
typedef void (*airplay_log_cb)(int level, const char *msg, void *user);

AIRPLAY_API airplay_core_t *airplay_core_create(void);
AIRPLAY_API int  airplay_core_set_window(airplay_core_t *c, void *hwnd);
AIRPLAY_API int  airplay_core_set_device_name(airplay_core_t *c, const char *utf8);
AIRPLAY_API int  airplay_core_set_options(airplay_core_t *c, const char *argv_tail);
AIRPLAY_API void airplay_core_set_log_callback(airplay_core_t *c, airplay_log_cb cb, void *user);
AIRPLAY_API int  airplay_core_start(airplay_core_t *c);
AIRPLAY_API void airplay_core_stop(airplay_core_t *c);
AIRPLAY_API void airplay_core_destroy(airplay_core_t *c);

/* --- NOVX v3 extensions --------------------------------------------------- */

/* Live audio/video sync offset in milliseconds (-1000 .. +1000).
 * Positive delays audio; negative advances audio relative to video.
 * Applies immediately to the running session without restarting AirPlay. */
AIRPLAY_API int  airplay_core_set_audio_offset_ms(airplay_core_t *c, int32_t offset_ms);

/* Start / stop mid-session MP4 recording (zero video re-encode + AAC-LC audio). */
AIRPLAY_API int  airplay_core_start_recording(airplay_core_t *c, const char *mp4_path_utf8);
AIRPLAY_API int  airplay_core_stop_recording(airplay_core_t *c);
AIRPLAY_API int  airplay_core_is_recording(airplay_core_t *c);

/* Capture the latest decoded frame as tightly packed RGBA8888.
 * Caller MUST free *out_rgba via airplay_core_free_buffer(). */
AIRPLAY_API int  airplay_core_grab_frame_rgba(
    airplay_core_t *c,
    uint8_t **out_rgba,
    int *out_width,
    int *out_height);
AIRPLAY_API void airplay_core_free_buffer(void *ptr);

#ifdef __cplusplus
}
#endif

#endif /* AIRPLAY_CORE_H */
