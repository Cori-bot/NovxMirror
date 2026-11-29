/**
 * UxPlay - An open-source AirPlay mirroring server
 * Copyright (C) 2021-24 F. Duncanh
 * Modified for NOVX v3: live mid-session MP4 recording (zero video re-encode,
 * universal AAC-LC audio, thread-safe SPS/PPS/VPS caching, IDR-aligned start).
 */

#ifndef MUX_RENDERER_H
#define MUX_RENDERER_H

#ifdef __cplusplus
extern "C" {
#endif

#include <stdlib.h>
#include <stdint.h>
#include <stdbool.h>
#include "../lib/logger.h"

void mux_renderer_init(logger_t *logger, const char *filename, bool use_audio, bool use_video);
void mux_renderer_choose_audio_codec(unsigned char audio_ct);
void mux_renderer_choose_video_codec(bool is_h265);
void mux_renderer_observe_video(const unsigned char *data, int data_len, bool is_h265);
int  mux_renderer_start_live(logger_t *render_logger, const char *exact_mp4_path,
                             bool use_audio, bool use_video,
                             bool is_h265, unsigned char audio_ct);
int  mux_renderer_stop_live(void);
bool mux_renderer_is_recording(void);
void mux_renderer_push_video(unsigned char *data, int data_len, uint64_t ntp_time);
void mux_renderer_push_audio(unsigned char *data, int data_len, uint64_t ntp_time);
void mux_renderer_stop(void);
void mux_renderer_destroy(void);

#ifdef __cplusplus
}
#endif

#endif //MUX_RENDERER_H
